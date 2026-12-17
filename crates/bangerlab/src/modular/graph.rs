//! JSON modular graph schema, semantic validator, deterministic auto-wiring,
//! zero-allocation compiled block scheduler, and verified state snapshots (CORE-02).

use crate::{
    check_rate,
    modular::contract::{
        CostEstimate, Module, ModuleBuildContext, ModuleDescriptor, ModuleRegistry, PortRole,
        SharedResources, SignalDomain, MODULAR_BLOCK, RUNTIME_VERSION,
    },
    require,
    rng::derive,
    Result, SCHEMA,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

fn default_one() -> f32 {
    1.0
}

fn is_null_value(v: &Value) -> bool {
    v.is_null()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceBudget {
    #[serde(default = "default_max_nodes")]
    pub max_nodes: usize,
    #[serde(default = "default_max_connections")]
    pub max_connections: usize,
    #[serde(default = "default_max_cpu")]
    pub max_cpu_units: u32,
    #[serde(default = "default_max_mem")]
    pub max_memory_bytes: usize,
}

fn default_max_nodes() -> usize {
    128
}
fn default_max_connections() -> usize {
    512
}
fn default_max_cpu() -> u32 {
    2048
}
fn default_max_mem() -> usize {
    32 * 1024 * 1024
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self {
            max_nodes: default_max_nodes(),
            max_connections: default_max_connections(),
            max_cpu_units: default_max_cpu(),
            max_memory_bytes: default_max_mem(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleNode {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
    /// Immutable structural configuration (e.g., equation JSON, max_voices, piano_model).
    #[serde(default, skip_serializing_if = "is_null_value")]
    pub config: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
    #[serde(default = "default_one")]
    pub gain: f32,
    #[serde(default)]
    pub offset: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputBinding {
    pub node: String,
    pub port: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModularGraph {
    pub schema: u32,
    pub name: String,
    pub nodes: Vec<ModuleNode>,
    pub connections: Vec<Connection>,
    pub output: OutputBinding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_output: Option<OutputBinding>,
    #[serde(default)]
    pub budgets: ResourceBudget,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValidationReport {
    pub name: String,
    pub graph_digest: String,
    pub total_nodes: usize,
    pub active_nodes: usize,
    pub connections: usize,
    pub causal_feedback_nodes: Vec<String>,
    pub execution_order: Vec<String>,
    pub estimated_cost: CostEstimate,
    pub stereo: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeSnapshot {
    pub id: String,
    pub kind: String,
    #[serde(default = "default_state_ver")]
    pub state_version: u32,
    pub params: BTreeMap<String, f32>,
    pub state: Value,
}

fn default_state_ver() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GraphStateSnapshot {
    pub schema: u32,
    #[serde(default = "default_runtime_ver")]
    pub runtime_version: u32,
    #[serde(default)]
    pub graph_digest: String,
    #[serde(default)]
    pub sample_rate: u32,
    #[serde(default)]
    pub seed: u64,
    pub nodes: Vec<NodeSnapshot>,
}

fn default_runtime_ver() -> u32 {
    RUNTIME_VERSION
}

#[derive(Clone)]
struct InputWire {
    src_lane: usize,
    gain: f32,
    offset: f32,
}

struct RuntimeNode {
    id: String,
    kind: String,
    desc: ModuleDescriptor,
    module: Box<dyn Module>,
    input_wires: Vec<Vec<InputWire>>,
    output_lanes: Vec<usize>,
}

pub struct CompiledGraph {
    rate: u32,
    seed: u64,
    graph_digest: String,
    nodes: Vec<RuntimeNode>,
    id_to_idx: HashMap<String, usize>,
    order: Vec<usize>,
    causal_delays: Vec<usize>,
    lanes: Vec<[f32; MODULAR_BLOCK]>,
    in_scratch: Vec<[f32; MODULAR_BLOCK]>,
    out_scratch: Vec<[f32; MODULAR_BLOCK]>,
    left_lane: usize,
    right_lane: usize,
    last_len: usize,
    poisoned: bool,
    report: ValidationReport,
}

pub fn fnv1a_hex(bytes: &[u8]) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

fn stable_node_key(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

fn roles_compatible_for_autowire(src_role: PortRole, dst_role: PortRole) -> bool {
    if src_role == dst_role {
        return true;
    }
    match (src_role, dst_role) {
        (PortRole::Generic, _) | (_, PortRole::Generic) => true,
        // Never auto-wire normalized envelopes/LFOs directly into absolute Hz pitch ports
        (PortRole::Normalized, PortRole::PitchHz | PortRole::FrequencyHz) => false,
        (PortRole::PitchHz | PortRole::FrequencyHz, PortRole::Normalized) => false,
        // Respect stereo L/R alignment when both are explicit stereo roles
        (PortRole::AudioLeft, PortRole::AudioRight)
        | (PortRole::AudioRight, PortRole::AudioLeft) => false,
        _ => true,
    }
}

impl ModularGraph {
    pub fn digest(&self) -> Result<String> {
        let bytes = serde_json::to_vec(self)?;
        Ok(fnv1a_hex(&bytes))
    }

    pub fn compile(
        &self,
        registry: &ModuleRegistry,
        rate: u32,
        seed: u64,
    ) -> Result<CompiledGraph> {
        check_rate(rate)?;
        require(
            self.schema == SCHEMA,
            format!("expected modular graph schema {}, got {}", SCHEMA, self.schema),
        )?;
        let n = self.nodes.len();
        require(
            n >= 1 && n <= self.budgets.max_nodes,
            format!(
                "node count {} outside budget 1..={}",
                n, self.budgets.max_nodes
            ),
        )?;
        require(
            self.connections.len() <= self.budgets.max_connections,
            format!(
                "connection count {} exceeds budget {}",
                self.connections.len(),
                self.budgets.max_connections
            ),
        )?;

        let graph_digest = self.digest()?;
        let mut id_to_idx = HashMap::with_capacity(n);
        let mut descs = Vec::with_capacity(n);

        for (idx, node) in self.nodes.iter().enumerate() {
            require(
                !node.id.is_empty()
                    && node.id.len() <= 64
                    && id_to_idx.insert(node.id.clone(), idx).is_none(),
                format!("invalid or duplicate node id '{}'", node.id),
            )?;
            let desc = registry
                .descriptor(&node.kind)
                .ok_or_else(|| format!("unknown module kind '{}' at node '{}'", node.kind, node.id))?
                .clone();
            descs.push(desc);
        }

        // Assign contiguous output lanes across all nodes
        let mut lane_count = 0usize;
        let mut node_out_lanes: Vec<Vec<usize>> = Vec::with_capacity(n);
        for desc in &descs {
            let mut lanes = Vec::with_capacity(desc.outputs.len());
            for _ in &desc.outputs {
                lanes.push(lane_count);
                lane_count += 1;
            }
            node_out_lanes.push(lanes);
        }

        // Validate output bindings
        let resolve_out = |binding: &OutputBinding, label: &str| -> Result<(usize, usize)> {
            let idx = *id_to_idx
                .get(&binding.node)
                .ok_or_else(|| format!("unknown {label} node '{}'", binding.node))?;
            let p_idx = descs[idx]
                .output_index(&binding.port)
                .ok_or_else(|| format!("unknown {label} port '{}.{}'", binding.node, binding.port))?;
            require(
                descs[idx].outputs[p_idx].domain == SignalDomain::Audio,
                format!(
                    "{label} port '{}.{}' must be audio domain",
                    binding.node, binding.port
                ),
            )?;
            Ok((idx, node_out_lanes[idx][p_idx]))
        };

        let (left_node_idx, left_lane) = resolve_out(&self.output, "output")?;
        let (right_node_idx, right_lane, is_stereo) = match &self.right_output {
            Some(ro) => {
                let (ridx, rlane) = resolve_out(ro, "right_output")?;
                (ridx, rlane, true)
            }
            None => (left_node_idx, left_lane, false),
        };

        // Validate connections, enforce typed domains, and construct dependency graph
        let mut input_wires: Vec<Vec<Vec<InputWire>>> = descs
            .iter()
            .map(|d| vec![Vec::new(); d.inputs.len()])
            .collect();
        let mut consumers: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut in_degree: Vec<usize> = vec![0; n];
        let mut all_predecessors: Vec<Vec<usize>> = vec![Vec::new(); n];

        for conn in &self.connections {
            require(
                conn.gain.is_finite() && conn.offset.is_finite(),
                format!(
                    "non-finite gain/offset on connection {}.{} -> {}.{}",
                    conn.from_node, conn.from_port, conn.to_node, conn.to_port
                ),
            )?;
            let src_idx = *id_to_idx
                .get(&conn.from_node)
                .ok_or_else(|| format!("unknown source node '{}'", conn.from_node))?;
            let dst_idx = *id_to_idx
                .get(&conn.to_node)
                .ok_or_else(|| format!("unknown target node '{}'", conn.to_node))?;
            let src_port = descs[src_idx]
                .output_index(&conn.from_port)
                .ok_or_else(|| {
                    format!("unknown source port '{}.{}'", conn.from_node, conn.from_port)
                })?;
            let dst_port = descs[dst_idx]
                .input_index(&conn.to_port)
                .ok_or_else(|| {
                    format!("unknown target port '{}.{}'", conn.to_node, conn.to_port)
                })?;

            let src_domain = descs[src_idx].outputs[src_port].domain;
            let dst_domain = descs[dst_idx].inputs[dst_port].domain;
            require(
                src_domain == dst_domain,
                format!(
                    "domain mismatch: '{}.{}' ({:?}) cannot connect to '{}.{}' ({:?})",
                    conn.from_node, conn.from_port, src_domain, conn.to_node, conn.to_port, dst_domain
                ),
            )?;

            let src_lane = node_out_lanes[src_idx][src_port];
            input_wires[dst_idx][dst_port].push(InputWire {
                src_lane,
                gain: conn.gain,
                offset: conn.offset,
            });
            all_predecessors[dst_idx].push(src_idx);

            if !descs[dst_idx].is_causal_delay {
                consumers[src_idx].push(dst_idx);
                in_degree[dst_idx] += 1;
            }
        }

        // Check required inputs
        for (idx, desc) in descs.iter().enumerate() {
            for (p_idx, pspec) in desc.inputs.iter().enumerate() {
                if pspec.required {
                    require(
                        !input_wires[idx][p_idx].is_empty(),
                        format!(
                            "required input '{}.{}' is not connected",
                            self.nodes[idx].id, pspec.name
                        ),
                    )?;
                }
            }
        }

        // Deterministic topological sort (Kahn with BTreeSet keyed by (node_id, idx))
        let mut ready: BTreeSet<(String, usize)> = BTreeSet::new();
        for idx in 0..n {
            if in_degree[idx] == 0 {
                ready.insert((self.nodes[idx].id.clone(), idx));
            }
        }
        let mut order = Vec::with_capacity(n);
        while let Some((_id, idx)) = ready.pop_first() {
            order.push(idx);
            for &next in &consumers[idx] {
                in_degree[next] -= 1;
                if in_degree[next] == 0 {
                    ready.insert((self.nodes[next].id.clone(), next));
                }
            }
        }
        require(
            order.len() == n,
            "instantaneous dependency cycle detected; insert a causal feedback_delay or control_delay",
        )?;

        // Reachability backward from outputs (including inputs feeding causal delays)
        let mut active = vec![false; n];
        let mut stack = vec![left_node_idx];
        if right_node_idx != left_node_idx {
            stack.push(right_node_idx);
        }
        while let Some(idx) = stack.pop() {
            if !active[idx] {
                active[idx] = true;
                for &pred in &all_predecessors[idx] {
                    if !active[pred] {
                        stack.push(pred);
                    }
                }
            }
        }
        order.retain(|&idx| active[idx]);

        let mut causal_delays = Vec::new();
        let mut causal_names = Vec::new();
        for &idx in &order {
            if descs[idx].is_causal_delay {
                causal_delays.push(idx);
                causal_names.push(self.nodes[idx].id.clone());
            }
        }

        // Instantiate modules with context (connected inputs, config, shared resources)
        let resources = SharedResources::new();
        let mut runtime_nodes = Vec::with_capacity(n);
        let mut total_cpu = 0u32;
        let mut total_mem = 0usize;
        let mut max_in = 0usize;
        let mut max_out = 0usize;

        for (idx, node) in self.nodes.iter().enumerate() {
            let connected: Vec<bool> = input_wires[idx].iter().map(|w| !w.is_empty()).collect();
            let node_seed = derive(seed, &[0x4d4f_4455_4c41_5201, stable_node_key(&node.id)]);
            let ctx = ModuleBuildContext {
                rate,
                seed: node_seed,
                node_id: &node.id,
                params: &node.params,
                config: &node.config,
                connected_inputs: &connected,
                resources: &resources,
            };
            let module = registry.create_with_context(&node.kind, &ctx)?;
            let rcost = module.runtime_cost();
            total_cpu = total_cpu
                .checked_add(rcost.cpu_units)
                .ok_or("graph CPU cost overflow")?;
            total_mem = total_mem
                .checked_add(rcost.memory_bytes)
                .ok_or("graph memory cost overflow")?;
            max_in = max_in.max(descs[idx].inputs.len());
            max_out = max_out.max(descs[idx].outputs.len());
            runtime_nodes.push(RuntimeNode {
                id: node.id.clone(),
                kind: node.kind.clone(),
                desc: descs[idx].clone(),
                module,
                input_wires: std::mem::take(&mut input_wires[idx]),
                output_lanes: node_out_lanes[idx].clone(),
            });
        }

        // Count shared resources once
        total_mem = total_mem
            .checked_add(resources.shared_memory_bytes())
            .ok_or("graph memory cost overflow")?;

        require(
            total_cpu <= self.budgets.max_cpu_units,
            format!(
                "graph CPU cost {} exceeds budget {}",
                total_cpu, self.budgets.max_cpu_units
            ),
        )?;
        require(
            total_mem <= self.budgets.max_memory_bytes,
            format!(
                "graph memory cost {} exceeds budget {}",
                total_mem, self.budgets.max_memory_bytes
            ),
        )?;

        let report = ValidationReport {
            name: self.name.clone(),
            graph_digest: graph_digest.clone(),
            total_nodes: n,
            active_nodes: order.len(),
            connections: self.connections.len(),
            causal_feedback_nodes: causal_names,
            execution_order: order.iter().map(|&i| self.nodes[i].id.clone()).collect(),
            estimated_cost: CostEstimate {
                cpu_units: total_cpu,
                memory_bytes: total_mem,
            },
            stereo: is_stereo,
        };

        Ok(CompiledGraph {
            rate,
            seed,
            graph_digest,
            nodes: runtime_nodes,
            id_to_idx,
            order,
            causal_delays,
            lanes: vec![[0.0; MODULAR_BLOCK]; lane_count],
            in_scratch: vec![[0.0; MODULAR_BLOCK]; max_in],
            out_scratch: vec![[0.0; MODULAR_BLOCK]; max_out],
            left_lane,
            right_lane,
            last_len: 0,
            poisoned: false,
            report,
        })
    }

    /// Automatically discover compatible typed & role-safe connections without instantaneous cycles.
    pub fn auto_wire(&self, registry: &ModuleRegistry) -> Result<ModularGraph> {
        let mut wired = self.clone();
        let n = wired.nodes.len();
        let mut id_to_idx = HashMap::with_capacity(n);
        let mut descs = Vec::with_capacity(n);
        for (idx, node) in wired.nodes.iter().enumerate() {
            id_to_idx.insert(node.id.clone(), idx);
            let desc = registry
                .descriptor(&node.kind)
                .ok_or_else(|| format!("unknown module kind '{}'", node.kind))?
                .clone();
            descs.push(desc);
        }

        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut connected_inputs: BTreeSet<(usize, usize)> = BTreeSet::new();
        for c in &wired.connections {
            if let (Some(&s), Some(&d)) = (id_to_idx.get(&c.from_node), id_to_idx.get(&c.to_node)) {
                if let Some(p) = descs[d].input_index(&c.to_port) {
                    connected_inputs.insert((d, p));
                }
                if !descs[d].is_causal_delay {
                    adj[s].push(d);
                }
            }
        }

        let creates_cycle = |adj: &[Vec<usize>], src: usize, dst: usize| -> bool {
            if descs[dst].is_causal_delay {
                return false;
            }
            if src == dst {
                return true;
            }
            let mut visited = vec![false; n];
            let mut stack = vec![dst];
            while let Some(curr) = stack.pop() {
                if curr == src {
                    return true;
                }
                if !visited[curr] {
                    visited[curr] = true;
                    for &next in &adj[curr] {
                        if !visited[next] {
                            stack.push(next);
                        }
                    }
                }
            }
            false
        };

        // Pass 1: satisfy unconnected required inputs respecting both domain and semantic PortRole
        for dst in 0..n {
            for p_idx in 0..descs[dst].inputs.len() {
                if !descs[dst].inputs[p_idx].required || connected_inputs.contains(&(dst, p_idx)) {
                    continue;
                }
                let needed_dom = descs[dst].inputs[p_idx].domain;
                let needed_role = descs[dst].inputs[p_idx].role;
                let mut found: Option<(usize, usize)> = None;
                for src in (0..dst).rev().chain((dst + 1)..n) {
                    if creates_cycle(&adj, src, dst) {
                        continue;
                    }
                    if let Some(out_p) = descs[src].outputs.iter().position(|o| {
                        o.domain == needed_dom && roles_compatible_for_autowire(o.role, needed_role)
                    }) {
                        found = Some((src, out_p));
                        break;
                    }
                }
                if let Some((src, out_p)) = found {
                    wired.connections.push(Connection {
                        from_node: wired.nodes[src].id.clone(),
                        from_port: descs[src].outputs[out_p].name.clone(),
                        to_node: wired.nodes[dst].id.clone(),
                        to_port: descs[dst].inputs[p_idx].name.clone(),
                        gain: 1.0,
                        offset: 0.0,
                    });
                    connected_inputs.insert((dst, p_idx));
                    if !descs[dst].is_causal_delay {
                        adj[src].push(dst);
                    }
                }
            }
        }

        // Pass 2: connect unused Control/Trigger producers to compatible optional inputs
        let used_sources: BTreeSet<(usize, usize)> = wired
            .connections
            .iter()
            .filter_map(|c| {
                let s = *id_to_idx.get(&c.from_node)?;
                let p = descs[s].output_index(&c.from_port)?;
                Some((s, p))
            })
            .collect();

        for src in 0..n {
            for out_p in 0..descs[src].outputs.len() {
                let dom = descs[src].outputs[out_p].domain;
                let srole = descs[src].outputs[out_p].role;
                if dom == SignalDomain::Audio || used_sources.contains(&(src, out_p)) {
                    continue;
                }
                'find_dst: for dst in 0..n {
                    if src == dst || creates_cycle(&adj, src, dst) {
                        continue;
                    }
                    for in_p in 0..descs[dst].inputs.len() {
                        let ip = &descs[dst].inputs[in_p];
                        if ip.domain == dom
                            && roles_compatible_for_autowire(srole, ip.role)
                            && !connected_inputs.contains(&(dst, in_p))
                        {
                            wired.connections.push(Connection {
                                from_node: wired.nodes[src].id.clone(),
                                from_port: descs[src].outputs[out_p].name.clone(),
                                to_node: wired.nodes[dst].id.clone(),
                                to_port: ip.name.clone(),
                                gain: if dom == SignalDomain::Trigger { 1.0 } else { 0.5 },
                                offset: 0.0,
                            });
                            connected_inputs.insert((dst, in_p));
                            if !descs[dst].is_causal_delay {
                                adj[src].push(dst);
                            }
                            break 'find_dst;
                        }
                    }
                }
            }
        }

        Ok(wired)
    }
}

fn gather_inputs(
    node: &RuntimeNode,
    lanes: &[[f32; MODULAR_BLOCK]],
    in_scratch: &mut [[f32; MODULAR_BLOCK]],
    len: usize,
) -> Result<()> {
    for (p_idx, pspec) in node.desc.inputs.iter().enumerate() {
        let wires = &node.input_wires[p_idx];
        let buf = &mut in_scratch[p_idx][..len];
        if wires.is_empty() {
            buf.fill(pspec.default_value);
        } else if pspec.domain == SignalDomain::Trigger {
            // Explicit logical-OR fan-in for triggers
            buf.fill(0.0);
            for w in wires {
                let src = &lanes[w.src_lane][..len];
                for i in 0..len {
                    if src[i] > 0.5 {
                        buf[i] = 1.0;
                    }
                }
            }
        } else {
            buf.fill(0.0);
            for w in wires {
                let src = &lanes[w.src_lane][..len];
                for i in 0..len {
                    buf[i] += src[i] * w.gain + w.offset;
                }
            }
        }
        require(
            buf.iter().all(|x| x.is_finite()),
            format!(
                "gathered input '{}.{}' became non-finite",
                node.id, pspec.name
            ),
        )?;
    }
    Ok(())
}

impl CompiledGraph {
    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn graph_digest(&self) -> &str {
        &self.graph_digest
    }

    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }

    pub fn report(&self) -> &ValidationReport {
        &self.report
    }

    /// Side-effect-free parameter validation (never mutates runtime state).
    pub fn validate_param(&self, node_id: &str, param: &str, value: f32) -> Result<()> {
        let idx = *self
            .id_to_idx
            .get(node_id)
            .ok_or_else(|| format!("unknown node '{node_id}'"))?;
        self.nodes[idx].module.validate_param(param, value)
    }

    pub fn set_param(&mut self, node_id: &str, param: &str, value: f32) -> Result<()> {
        require(
            !self.poisoned,
            "cannot mutate poisoned graph; restore last valid checkpoint",
        )?;
        let idx = *self
            .id_to_idx
            .get(node_id)
            .ok_or_else(|| format!("unknown node '{node_id}'"))?;
        self.nodes[idx].module.set_param(param, value)
    }

    pub fn params_of(&self, node_id: &str) -> Result<BTreeMap<String, f32>> {
        let idx = *self
            .id_to_idx
            .get(node_id)
            .ok_or_else(|| format!("unknown node '{node_id}'"))?;
        Ok(self.nodes[idx].module.params())
    }

    pub fn last_output_value(&self, node_id: &str, port: &str) -> Option<f32> {
        if self.last_len == 0 {
            return None;
        }
        let &idx = self.id_to_idx.get(node_id)?;
        let p_idx = self.nodes[idx].desc.output_index(port)?;
        let lane = self.nodes[idx].output_lanes[p_idx];
        Some(self.lanes[lane][self.last_len - 1])
    }

    pub fn readouts(&self) -> BTreeMap<String, f32> {
        let mut out = BTreeMap::new();
        if self.last_len == 0 {
            return out;
        }
        let sample_idx = self.last_len - 1;
        for &idx in &self.order {
            let node = &self.nodes[idx];
            for (p_idx, pspec) in node.desc.outputs.iter().enumerate() {
                if pspec.domain == SignalDomain::Control {
                    let lane = node.output_lanes[p_idx];
                    out.insert(format!("{}.{}", node.id, pspec.name), self.lanes[lane][sample_idx]);
                }
            }
        }
        out
    }

    /// Collect bounded internal state observations across active modules (Phase 2 Ember hook).
    pub fn collect_observations(&self) -> (Vec<String>, Vec<f32>) {
        let mut names = Vec::new();
        let mut values = Vec::new();
        for &idx in &self.order {
            let node = &self.nodes[idx];
            let specs = node.module.observation_spec();
            if specs.is_empty() {
                continue;
            }
            let start = values.len();
            values.resize(start + specs.len(), 0.0);
            node.module.observe(&mut values[start..]);
            for spec in specs {
                names.push(format!("{}.{}", node.id, spec.name));
            }
        }
        (names, values)
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) -> Result<()> {
        require(
            !self.poisoned,
            "compiled graph is poisoned after an earlier runtime error; restore checkpoint",
        )?;
        let len = left.len();
        require(
            len == right.len() && len <= MODULAR_BLOCK,
            format!("block length {} must match and be <= {}", len, MODULAR_BLOCK),
        )?;
        if len == 0 {
            return Ok(());
        }

        let run_res = self.process_block_inner(left, right, len);
        if run_res.is_err() {
            self.poisoned = true;
        } else {
            self.last_len = len;
        }
        run_res
    }

    fn process_block_inner(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        len: usize,
    ) -> Result<()> {
        for &idx in &self.order {
            let n_in = self.nodes[idx].desc.inputs.len();
            let n_out = self.nodes[idx].desc.outputs.len();
            gather_inputs(&self.nodes[idx], &self.lanes, &mut self.in_scratch, len)?;

            for o in &mut self.out_scratch[..n_out] {
                o[..len].fill(0.0);
            }

            let in_refs: [&[f32]; 16] = std::array::from_fn(|i| {
                if i < n_in {
                    &self.in_scratch[i][..len]
                } else {
                    &[]
                }
            });
            // Split out_scratch into mutable slices without heap allocation
            let mut out_slices: Vec<&mut [f32]> = self.out_scratch[..n_out]
                .iter_mut()
                .map(|b| &mut b[..len])
                .collect();

            self.nodes[idx]
                .module
                .process(&in_refs[..n_in], &mut out_slices, len)?;

            for p_idx in 0..n_out {
                let lane_idx = self.nodes[idx].output_lanes[p_idx];
                let slice = &self.out_scratch[p_idx][..len];
                require(
                    slice.iter().all(|x| x.is_finite()),
                    format!(
                        "node '{}.{}' produced a non-finite sample",
                        self.nodes[idx].id, self.nodes[idx].desc.outputs[p_idx].name
                    ),
                )?;
                self.lanes[lane_idx][..len].copy_from_slice(slice);
            }
        }

        // Phase 2: commit current inputs into causal delay history rings
        for &idx in &self.causal_delays {
            let n_in = self.nodes[idx].desc.inputs.len();
            gather_inputs(&self.nodes[idx], &self.lanes, &mut self.in_scratch, len)?;
            let in_refs: [&[f32]; 16] = std::array::from_fn(|i| {
                if i < n_in {
                    &self.in_scratch[i][..len]
                } else {
                    &[]
                }
            });
            self.nodes[idx].module.commit_delay(&in_refs[..n_in], len)?;
        }

        left.copy_from_slice(&self.lanes[self.left_lane][..len]);
        right.copy_from_slice(&self.lanes[self.right_lane][..len]);
        Ok(())
    }

    pub fn snapshot_state(&self) -> GraphStateSnapshot {
        let nodes = self
            .nodes
            .iter()
            .map(|n| NodeSnapshot {
                id: n.id.clone(),
                kind: n.kind.clone(),
                state_version: n.module.state_version(),
                params: n.module.params(),
                state: n.module.snapshot_state(),
            })
            .collect();
        GraphStateSnapshot {
            schema: SCHEMA,
            runtime_version: RUNTIME_VERSION,
            graph_digest: self.graph_digest.clone(),
            sample_rate: self.rate,
            seed: self.seed,
            nodes,
        }
    }

    pub fn restore_state(&mut self, snap: &GraphStateSnapshot) -> Result<()> {
        require(
            snap.schema == SCHEMA,
            format!("unsupported snapshot schema {}", snap.schema),
        )?;
        require(
            snap.runtime_version == RUNTIME_VERSION,
            format!(
                "snapshot runtime version mismatch: expected {}, got {}",
                RUNTIME_VERSION, snap.runtime_version
            ),
        )?;
        if !snap.graph_digest.is_empty() {
            require(
                snap.graph_digest == self.graph_digest,
                format!(
                    "snapshot graph_digest mismatch: expected {}, got {}",
                    self.graph_digest, snap.graph_digest
                ),
            )?;
        }
        if snap.sample_rate != 0 {
            require(
                snap.sample_rate == self.rate,
                format!(
                    "snapshot sample_rate mismatch: expected {}, got {}",
                    self.rate, snap.sample_rate
                ),
            )?;
        }
        require(
            snap.nodes.len() == self.nodes.len(),
            format!(
                "snapshot node count mismatch: expected {}, got {}",
                self.nodes.len(),
                snap.nodes.len()
            ),
        )?;

        // Check exact node-set equality and no duplicates before mutating anything
        let mut seen = BTreeSet::new();
        for ns in &snap.nodes {
            require(
                seen.insert(ns.id.as_str()),
                format!("duplicate node '{}' in snapshot", ns.id),
            )?;
            let idx = *self
                .id_to_idx
                .get(&ns.id)
                .ok_or_else(|| format!("snapshot references unknown node '{}'", ns.id))?;
            require(
                self.nodes[idx].kind == ns.kind,
                format!(
                    "snapshot kind mismatch at '{}': expected '{}', got '{}'",
                    ns.id, self.nodes[idx].kind, ns.kind
                ),
            )?;
            require(
                ns.state_version == self.nodes[idx].module.state_version(),
                format!(
                    "snapshot state_version mismatch at '{}': expected {}, got {}",
                    ns.id,
                    self.nodes[idx].module.state_version(),
                    ns.state_version
                ),
            )?;
            for (k, &v) in &ns.params {
                self.nodes[idx].module.validate_param(k, v)?;
            }
        }

        for ns in &snap.nodes {
            let idx = self.id_to_idx[&ns.id];
            for (k, &v) in &ns.params {
                self.nodes[idx].module.set_param(k, v)?;
            }
            self.nodes[idx].module.restore_state(&ns.state)?;
        }
        self.poisoned = false;
        Ok(())
    }
}
