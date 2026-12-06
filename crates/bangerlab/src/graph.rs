//! Typed patch descriptions and a prepared mutable mono signal runner.
use crate::{
    check_rate, require,
    rng::{derive, Rng},
    Result, SCHEMA,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    f32::consts::TAU,
};

pub const BLOCK: usize = 128;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    pub schema: u32,
    pub nodes: Vec<Node>,
    pub output: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub inputs: Vec<String>,
    pub op: Op,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Domain {
    Audio,
    Control,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Op {
    Sine {
        hz: f32,
        phase: f32,
    },
    Noise,
    Lfo {
        hz: f32,
        period: usize,
        center: f32,
        depth: f32,
    },
    Hold,
    Gain {
        gain: f32,
    },
    Multiply,
    Sum,
    SoftClip,
    Delay {
        samples: usize,
        gain: f32,
    },
}

use Domain::{Audio, Control};
impl Op {
    pub fn signature(self) -> (&'static [Domain], Domain) {
        match self {
            Self::Sine { .. } | Self::Noise => (&[], Audio),
            Self::Lfo { .. } => (&[], Control),
            Self::Hold => (&[Control], Audio),
            Self::Gain { .. } | Self::SoftClip | Self::Delay { .. } => (&[Audio], Audio),
            Self::Multiply | Self::Sum => (&[Audio, Audio], Audio),
        }
    }

    fn validate(self, rate: u32) -> bool {
        match self {
            Self::Sine { hz, phase } => {
                (0.0..rate as f32 * 0.5).contains(&hz) && (0.0..1.0).contains(&phase)
            }
            Self::Lfo {
                hz,
                period,
                center,
                depth,
            } => {
                (1..=48_000).contains(&period)
                    && (0.0..rate as f32 / (2.0 * period as f32)).contains(&hz)
                    && center.abs() <= 4.0
                    && depth.abs() <= 4.0
            }
            Self::Gain { gain } => gain.abs() <= 8.0,
            Self::Delay { samples, gain } => {
                (1..=rate as usize * 4).contains(&samples) && gain.abs() <= 1.0
            }
            _ => true,
        }
    }
}

struct Instruction {
    op: Op,
    inputs: [usize; 2],
    phase: f64,
    rng: Rng,
    ring: Vec<f32>,
    cursor: usize,
    held: f32,
}

pub struct Runner {
    rate: u32,
    output: usize,
    quantum: usize,
    order: Vec<usize>,
    delays: Vec<usize>,
    inst: Vec<Instruction>,
    lanes: Vec<[f32; BLOCK]>,
}

impl Patch {
    pub fn compile(&self, rate: u32, seed: u64) -> Result<Runner> {
        check_rate(rate)?;
        let n = self.nodes.len();
        require(
            self.schema == SCHEMA && (1..=256).contains(&n),
            "expected patch schema 1 and 1..=256 nodes",
        )?;
        let mut ids = HashMap::with_capacity(n);
        for (idx, node) in self.nodes.iter().enumerate() {
            require(
                !node.id.is_empty()
                    && node.id.len() <= 64
                    && ids.insert(node.id.as_str(), idx).is_none(),
                format!("invalid or duplicate node id {}", node.id),
            )?;
            require(
                node.op.validate(rate),
                format!("invalid parameters for node {}", node.id),
            )?;
        }
        let find = |id: &str| {
            ids.get(id)
                .copied()
                .ok_or_else(|| format!("unknown node {id}"))
        };
        let output = find(&self.output)?;
        require(
            self.nodes[output].op.signature().1 == Audio,
            "patch output must be audio",
        )?;
        let mut inputs = vec![[0; 2]; n];
        let mut consumers = vec![Vec::new(); n];
        let mut degrees = vec![0; n];
        for (idx, node) in self.nodes.iter().enumerate() {
            let ports = node.op.signature().0;
            require(
                node.inputs.len() == ports.len(),
                format!("wrong input count for {}", node.id),
            )?;
            for (port, name) in node.inputs.iter().enumerate() {
                let source = find(name)?;
                require(
                    self.nodes[source].op.signature().1 == ports[port],
                    format!("port type mismatch at {}[{port}]", node.id),
                )?;
                inputs[idx][port] = source;
                if !matches!(node.op, Op::Delay { .. }) {
                    consumers[source].push(idx);
                    degrees[idx] += 1;
                }
            }
        }
        let mut ready: VecDeque<_> = (0..n).filter(|&i| degrees[i] == 0).collect();
        let mut order = Vec::with_capacity(n);
        while let Some(idx) = ready.pop_front() {
            order.push(idx);
            for &next in &consumers[idx] {
                degrees[next] -= 1;
                if degrees[next] == 0 {
                    ready.push_back(next);
                }
            }
        }
        require(order.len() == n, "instantaneous dependency cycle")?;

        // Reachability includes the history-writing side of every delay.
        let mut active = vec![false; n];
        let mut pending = vec![output];
        while let Some(idx) = pending.pop() {
            if !active[idx] {
                active[idx] = true;
                pending.extend(&inputs[idx][..self.nodes[idx].inputs.len()]);
            }
        }
        order.retain(|&idx| active[idx]);
        let mut delays = Vec::new();
        let mut quantum = BLOCK;
        let mut delay_samples = 0usize;
        for &idx in &order {
            if let Op::Delay { samples, .. } = self.nodes[idx].op {
                delays.push(idx);
                quantum = quantum.min(samples);
                delay_samples += samples;
            }
        }
        require(
            delay_samples <= 4_194_304,
            "active graph delay budget exceeds 16 MiB",
        )?;
        let inst = self
            .nodes
            .iter()
            .enumerate()
            .map(|(idx, node)| {
                let phase = match node.op {
                    Op::Sine { phase, .. } => phase as f64,
                    _ => 0.0,
                };
                let size = match node.op {
                    Op::Delay { samples, .. } if active[idx] => samples,
                    _ => 0,
                };
                // Key noise by stable ID so inserting an unrelated node does not change it.
                let key = node.id.bytes().fold(0xcbf2_9ce4_8422_2325u64, |key, b| {
                    (key ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
                });
                Instruction {
                    op: node.op,
                    inputs: inputs[idx],
                    phase,
                    rng: Rng::new(derive(seed, &[key])),
                    ring: vec![0.0; size],
                    cursor: 0,
                    held: 0.0,
                }
            })
            .collect();
        Ok(Runner {
            rate,
            output,
            quantum,
            order,
            delays,
            inst,
            lanes: vec![[0.0; BLOCK]; n],
        })
    }
}

impl Runner {
    pub fn quantum(&self) -> usize {
        self.quantum
    }
    pub fn active_nodes(&self) -> usize {
        self.order.len()
    }

    pub fn process(&mut self, output: &mut [f32]) -> Result<()> {
        for segment in output.chunks_mut(self.quantum) {
            let len = segment.len();
            for &idx in &self.order {
                let inst = &mut self.inst[idx];
                let [a, b] = inst.inputs;
                // Array lanes keep buffer access contiguous. Scratch is stack-local and reused.
                let mut scratch = [0.0; BLOCK];
                let dst = &mut scratch[..len];
                match inst.op {
                    Op::Sine { hz, .. } => {
                        let step = f64::from(hz) / f64::from(self.rate);
                        for x in dst {
                            *x = (inst.phase as f32 * TAU).sin();
                            inst.phase = (inst.phase + step) % 1.0;
                        }
                    }
                    Op::Noise => dst.fill_with(|| inst.rng.signed()),
                    Op::Lfo {
                        hz,
                        period,
                        center,
                        depth,
                    } => {
                        let step = f64::from(hz) * period as f64 / f64::from(self.rate);
                        for x in dst {
                            if inst.cursor == 0 {
                                inst.held = center + depth * (inst.phase as f32 * TAU).sin();
                                inst.phase = (inst.phase + step) % 1.0;
                            }
                            *x = inst.held;
                            inst.cursor += 1;
                            if inst.cursor == period {
                                inst.cursor = 0;
                            }
                        }
                    }
                    Op::Hold => dst.copy_from_slice(&self.lanes[a][..len]),
                    Op::Gain { gain } => {
                        for (i, x) in dst.iter_mut().enumerate() {
                            *x = self.lanes[a][i] * gain;
                        }
                    }
                    Op::Multiply => {
                        for (i, x) in dst.iter_mut().enumerate() {
                            *x = self.lanes[a][i] * self.lanes[b][i];
                        }
                    }
                    Op::Sum => {
                        for (i, x) in dst.iter_mut().enumerate() {
                            *x = self.lanes[a][i] + self.lanes[b][i];
                        }
                    }
                    Op::SoftClip => {
                        for (i, x) in dst.iter_mut().enumerate() {
                            let input = self.lanes[a][i];
                            *x = input / (1.0 + input.abs());
                        }
                    }
                    Op::Delay { samples, gain } => {
                        for (i, x) in dst.iter_mut().enumerate() {
                            *x = gain * inst.ring[(inst.cursor + i) % samples];
                        }
                    }
                }
                require(
                    scratch[..len].iter().all(|x| x.is_finite()),
                    "graph produced a nonfinite intermediate",
                )?;
                self.lanes[idx][..len].copy_from_slice(&scratch[..len]);
            }
            for &idx in &self.delays {
                let inst = &mut self.inst[idx];
                let input = &self.lanes[inst.inputs[0]][..len];
                for &sample in input {
                    inst.ring[inst.cursor] = sample;
                    inst.cursor += 1;
                    if inst.cursor == inst.ring.len() {
                        inst.cursor = 0;
                    }
                }
            }
            segment.copy_from_slice(&self.lanes[self.output][..len]);
        }
        Ok(())
    }
}
