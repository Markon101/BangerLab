//! JSON modular graph schema, validator, deterministic auto-wiring, and compiled block scheduler.

use crate::{
    check_rate,
    modular::contract::{
        CostEstimate, Module, ModuleDescriptor, ModuleRegistry, SignalDomain, MODULAR_BLOCK,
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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceBudget {
    #[serde(default = "default_max_nodes")]
    pub max_nodes: usize,
    #[serde(default = "default_max_cpu")]
    pub max_cpu_units: u32,
    #[serde(default = "default_max_mem")]
    pub max_memory_bytes: usize,
}

fn default_max_nodes() -> usize {
    128
}
fn default_max_cpu() -> u32 {
    1024
}
fn default_max_mem() -> usize {
    16 * 1024 * 1024
}

impl Default for ResourceBudget {
    fn default() -> Self {
        Self {
            max_nodes: default_max_nodes(),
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
    pub params: BTreeMap<String, f32>,
    pub state: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GraphStateSnapshot {
    pub schema: u32,
    pub nodes: Vec<NodeSnapshot>,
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
    nodes: Vec<RuntimeNode>,
    id_to_idx: HashMap<String, usize>,
    order: Vec<usize>,
    causal_delays: Vec<usize>,
    lanes: Vec<[f32; MODULAR_BLOCK]>,
    left_lane: usize,
    right_lane: usize,
    report: ValidationReport,
}

fn stable_node_key(id: &str) -> u64 {
    id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

impl ModularGraph {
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

        let mut id_to_idx = HashMap::with_capacity(n);
        let mut descs = Vec::with_capacity(n);
        let mut total_cpu = 0u32;
        let mut total_mem = 0usize;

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
            total_cpu = total_cpu.saturating_add(desc.cost.cpu_units);
            total_mem = total_mem.saturating_add(desc.cost.memory_bytes);
            descs.push(desc);
        }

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
                .ok_or_else(|| {
                    format!(
                        "unknown {label} port '{}.{}'",
                        binding.node, binding.port
                    )
                })?;
            require(
                descs[idx].outputs[p_idx].domain == SignalDomain::Audio,
                format!("{label} port '{}.{}' must be audio domain", binding.node, binding.port),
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

            // Causal delay nodes read from previous block state and break instantaneous cycles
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

        // Instantiate modules with deterministic per-node named seed streams
        let mut runtime_nodes = Vec::with_capacity(n);
        for (idx, node) in self.nodes.iter().enumerate() {
            let node_seed = derive(seed, &[0x4d4f_4455_4c41_5201, stable_node_key(&node.id)]);
            let module = registry.create(&node.kind, rate, node_seed, &node.params)?;
            runtime_nodes.push(RuntimeNode {
                id: node.id.clone(),
                kind: node.kind.clone(),
                desc: descs[idx].clone(),
                module,
                input_wires: std::mem::take(&mut input_wires[idx]),
                output_lanes: node_out_lanes[idx].clone(),
            });
        }

        let report = ValidationReport {
            name: self.name.clone(),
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
            nodes: runtime_nodes,
            id_to_idx,
            order,
            causal_delays,
            lanes: vec![[0.0; MODULAR_BLOCK]; lane_count],
            left_lane,
            right_lane,
            report,
        })
    }

    /// Automatically discover and add compatible typed connections between unconnected ports
    /// while preserving strict domain typing and preventing instantaneous cycles.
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

        // Track existing non-delay adjacency to avoid creating instantaneous cycles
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

        // Pass 1: satisfy all unconnected required inputs from nearest prior compatible output
        for dst in 0..n {
            for p_idx in 0..descs[dst].inputs.len() {
                if !descs[dst].inputs[p_idx].required || connected_inputs.contains(&(dst, p_idx)) {
                    continue;
                }
                let needed = descs[dst].inputs[p_idx].domain;
                let mut found: Option<(usize, usize)> = None;
                // Prefer closest preceding node first, then scan forward
                for src in (0..dst).rev().chain((dst + 1)..n) {
                    if creates_cycle(&adj, src, dst) {
                        continue;
                    }
                    if let Some(out_p) = descs[src].outputs.iter().position(|o| o.domain == needed) {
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

        // Pass 2: connect unused Control/Trigger producers to first available optional compatible input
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
                if dom == SignalDomain::Audio || used_sources.contains(&(src, out_p)) {
                    continue;
                }
                'find_dst: for dst in 0..n {
                    if src == dst || creates_cycle(&adj, src, dst) {
                        continue;
                    }
                    for in_p in 0..descs[dst].inputs.len() {
                        if descs[dst].inputs[in_p].domain == dom
                            && !connected_inputs.contains(&(dst, in_p))
                        {
                            wired.connections.push(Connection {
                                from_node: wired.nodes[src].id.clone(),
                                from_port: descs[src].outputs[out_p].name.clone(),
                                to_node: wired.nodes[dst].id.clone(),
                                to_port: descs[dst].inputs[in_p].name.clone(),
                                gain: 0.5,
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

impl CompiledGraph {
    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn report(&self) -> &ValidationReport {
        &self.report
    }

    pub fn set_param(&mut self, node_id: &str, param: &str, value: f32) -> Result<()> {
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
        let &idx = self.id_to_idx.get(node_id)?;
        let p_idx = self.nodes[idx].desc.output_index(port)?;
        let lane = self.nodes[idx].output_lanes[p_idx];
        Some(self.lanes[lane][0])
    }

    pub fn readouts(&self) -> BTreeMap<String, f32> {
        let mut out = BTreeMap::new();
        for &idx in &self.order {
            let node = &self.nodes[idx];
            for (p_idx, pspec) in node.desc.outputs.iter().enumerate() {
                if pspec.domain == SignalDomain::Control {
                    let lane = node.output_lanes[p_idx];
                    out.insert(format!("{}.{}", node.id, pspec.name), self.lanes[lane][0]);
                }
            }
        }
        out
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) -> Result<()> {
        let len = left.len();
        require(
            len == right.len() && len <= MODULAR_BLOCK,
            format!("block length {} must match and be <= {}", len, MODULAR_BLOCK),
        )?;
        if len == 0 {
            return Ok(());
        }

        let mut in_bufs: Vec<[f32; MODULAR_BLOCK]> = Vec::new();
        let mut out_bufs: Vec<[f32; MODULAR_BLOCK]> = Vec::new();

        for &idx in &self.order {
            let n_in = self.nodes[idx].desc.inputs.len();
            let n_out = self.nodes[idx].desc.outputs.len();
            if in_bufs.len() < n_in {
                in_bufs.resize(n_in, [0.0; MODULAR_BLOCK]);
            }
            if out_bufs.len() < n_out {
                out_bufs.resize(n_out, [0.0; MODULAR_BLOCK]);
            }

            // Gather summed inputs for each port
            for p_idx in 0..n_in {
                let wires = &self.nodes[idx].input_wires[p_idx];
                if wires.is_empty() {
                    let def = self.nodes[idx].desc.inputs[p_idx].default_value;
                    in_bufs[p_idx][..len].fill(def);
                } else {
                    in_bufs[p_idx][..len].fill(0.0);
                    for w in wires {
                        let src = &self.lanes[w.src_lane][..len];
                        for i in 0..len {
                            in_bufs[p_idx][i] += src[i] * w.gain + w.offset;
                        }
                    }
                }
            }

            for o in &mut out_bufs[..n_out] {
                o[..len].fill(0.0);
            }

            let in_refs: Vec<&[f32]> = in_bufs[..n_in].iter().map(|b| &b[..len]).collect();
            let mut out_refs: Vec<&mut [f32]> =
                out_bufs[..n_out].iter_mut().map(|b| &mut b[..len]).collect();

            self.nodes[idx].module.process(&in_refs, &mut out_refs, len)?;

            // Enforce strict finiteness on every output lane
            for p_idx in 0..n_out {
                let lane_idx = self.nodes[idx].output_lanes[p_idx];
                let slice = &out_bufs[p_idx][..len];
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
            if in_bufs.len() < n_in {
                in_bufs.resize(n_in, [0.0; MODULAR_BLOCK]);
            }
            for p_idx in 0..n_in {
                let wires = &self.nodes[idx].input_wires[p_idx];
                if wires.is_empty() {
                    let def = self.nodes[idx].desc.inputs[p_idx].default_value;
                    in_bufs[p_idx][..len].fill(def);
                } else {
                    in_bufs[p_idx][..len].fill(0.0);
                    for w in wires {
                        let src = &self.lanes[w.src_lane][..len];
                        for i in 0..len {
                            in_bufs[p_idx][i] += src[i] * w.gain + w.offset;
                        }
                    }
                }
            }
            let in_refs: Vec<&[f32]> = in_bufs[..n_in].iter().map(|b| &b[..len]).collect();
            self.nodes[idx].module.commit_delay(&in_refs, len)?;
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
                params: n.module.params(),
                state: n.module.snapshot_state(),
            })
            .collect();
        GraphStateSnapshot {
            schema: SCHEMA,
            nodes,
        }
    }

    pub fn restore_state(&mut self, snap: &GraphStateSnapshot) -> Result<()> {
        require(
            snap.schema == SCHEMA,
            format!("unsupported snapshot schema {}", snap.schema),
        )?;
        for ns in &snap.nodes {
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
            for (k, &v) in &ns.params {
                self.nodes[idx].module.set_param(k, v)?;
            }
            self.nodes[idx].module.restore_state(&ns.state)?;
        }
        Ok(())
    }
}
