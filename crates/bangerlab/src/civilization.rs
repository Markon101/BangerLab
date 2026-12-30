#![forbid(unsafe_code)]

//! Frontier 1 — Persistent Musical Civilizations (`civilization.rs`).
//!
//! Connects Crosstalk's competing five-musician ensemble (`band.rs`, `crosstalk.rs`) to
//! BangerLab's persistent `EmberEcology` acoustic resonance architecture (`modular/ember/ecology.rs`)
//! so musical ensembles accumulate bounded, deterministic, founder-anchored identities across
//! performances, diverge cleanly when branched across distinct acoustic environments, and exchange
//! salient motifs and bounded relational norms with explicit provenance.
//!
//! Strictly separates three memory timescales (each independently inspectable and checkpointable):
//! 1. **Fast performance state** (`FastPerformanceState`, governed by `CarryPolicy`) — ephemeral
//!    inter-performance tension/energy carryover, cleanly resettable under `CarryPolicy::Reset`.
//! 2. **Meso performance memory** (`MesoMemoryState`) — persistent `MusicianIdentity` records for
//!    all 5 live musicians (`Vox`, `Glass`, `Spark`, `Floor`, `Pulse`), strictly bounded personal
//!    `MotifLexicon`s (`<= 16` entries with salience decay, consolidation, selective forgetting,
//!    and lineage provenance), a learned 5x5x3 signed `AffinityMatrix` (`handoff_fluency`,
//!    `theft_reciprocity`, `spotlight_deference`), and a `TraditionFingerprint`, all projected
//!    strictly within a founder-anchored L2 ball (`max_founder_l2_rel = 0.25`).
//! 3. **Long-term lineage & acoustic resonance memory** (`LineageIdentity`, `EnvironmentProfile`,
//!    and linked `EmberEcology` with 64-partial graph-Laplacian plasticity and 16 energy
//!    reservoirs).

use crate::{
    analysis::{self, AudioStats},
    band::{
        BandConfig, BandTrack, EnsembleStyle, GrooveRegime, MotifTransform, MusicianId,
        ACTIVE_MUSICIANS,
    },
    check_rate,
    crosstalk::{self, CrosstalkOptions, CrosstalkTrace},
    load_json,
    modular::{
        contract::{
            f64_bits, f64_from_bits_field, f64_vec_bits, f64_vec_from_bits_field, u64_field,
        },
        ember::{
            ecology::{
                CarryPolicy, EmberEcology, PerformanceReport, PlasticityConfig, PlasticityMode,
            },
            network::PartialNetworkCore,
            study::ExcitationBus,
            EmberGenome,
        },
    },
    music::Score,
    require,
    rng::{derive, Rng},
    Result,
};
use hound::{SampleFormat, WavReader};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};

pub const CIVILIZATION_SCHEMA_VERSION: u32 = 1;
pub const MAX_LEXICON_ENTRIES: usize = 16;
pub const MAX_MOTIF_INTERVALS: usize = 8;
pub const MAX_SIGNATURE_MOTIFS: usize = 8;
pub const MAX_RECENT_PERFORMANCE_IDS: usize = 256;
pub const DEFAULT_MAX_FOUNDER_L2_REL: f64 = 0.25;
pub const DEFAULT_ECOLOGY_WINDOW_SECONDS: f64 = 3.5;

const NUM_REGIMES: usize = 6;
const NUM_TRANSFORMS: usize = 6;
const TRAITS_PER_MUSICIAN: usize = 6;
const TOTAL_TRAIT_DIM: usize = ACTIVE_MUSICIANS * TRAITS_PER_MUSICIAN;
const AFFINITY_CELLS_PER_CHANNEL: usize = ACTIVE_MUSICIANS * ACTIVE_MUSICIANS;

const ALL_TRANSFORMS: [MotifTransform; NUM_TRANSFORMS] = [
    MotifTransform::Echo,
    MotifTransform::Invert,
    MotifTransform::Diminish,
    MotifTransform::Augment,
    MotifTransform::OctaveLift,
    MotifTransform::ChamberBend,
];

// ============================================================================
// Deterministic Pure-Rust SHA-256 Digest (RFC 6234, Zero Unsafe, Zero Deps)
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Compute a deterministic 64-character lowercase hexadecimal SHA-256 digest.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

fn fnv_f32_pair(a: &[f32], b: &[f32]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for (&x, &y) in a.iter().zip(b.iter()) {
        for byte in x.to_bits().to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x100000001b3);
        }
        for byte in y.to_bits().to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

fn write_json_atomic(path: &Path, value: &impl Serialize) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

fn sanitize_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(48));
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "civ".to_string()
    } else {
        trimmed.to_string()
    }
}

#[inline]
fn clean_zero(x: f64) -> f64 {
    if x == 0.0 {
        0.0
    } else {
        x
    }
}

#[inline]
fn regime_index(r: GrooveRegime) -> usize {
    match r {
        GrooveRegime::Stillness => 0,
        GrooveRegime::MicroPulse => 1,
        GrooveRegime::HalftimeCavern => 2,
        GrooveRegime::SyncopatedBounce => 3,
        GrooveRegime::PolyrhythmicDrive => 4,
        GrooveRegime::Vacuum => 5,
    }
}

#[inline]
fn transform_index(t: MotifTransform) -> usize {
    match t {
        MotifTransform::Echo => 0,
        MotifTransform::Invert => 1,
        MotifTransform::Diminish => 2,
        MotifTransform::Augment => 3,
        MotifTransform::OctaveLift => 4,
        MotifTransform::ChamberBend => 5,
    }
}

#[inline]
fn transform_from_index(idx: usize) -> MotifTransform {
    ALL_TRANSFORMS[idx.min(NUM_TRANSFORMS - 1)]
}

fn normalize_simplex<const N: usize>(weights: &mut [f64; N]) {
    let mut sum = 0.0_f64;
    for v in weights.iter_mut() {
        if !v.is_finite() || *v < 0.0 {
            *v = 0.0;
        }
        sum += *v;
    }
    if sum <= 1e-15 {
        let u = 1.0 / (N as f64);
        weights.fill(u);
    } else {
        for v in weights.iter_mut() {
            *v = clean_zero(*v / sum);
        }
    }
}

fn jensen_shannon_divergence<const N: usize>(p: &[f64; N], q: &[f64; N]) -> f64 {
    let mut pn = *p;
    let mut qn = *q;
    normalize_simplex(&mut pn);
    normalize_simplex(&mut qn);
    let mut kl_pm = 0.0_f64;
    let mut kl_qm = 0.0_f64;
    for i in 0..N {
        let m = 0.5 * (pn[i] + qn[i]);
        if m <= 1e-18 {
            continue;
        }
        if pn[i] > 1e-18 {
            kl_pm += pn[i] * (pn[i] / m).log2();
        }
        if qn[i] > 1e-18 {
            kl_qm += qn[i] * (qn[i] / m).log2();
        }
    }
    (0.5 * (kl_pm + kl_qm)).clamp(0.0, 1.0)
}

// ============================================================================
// Environment Profiles (Long-Term Acoustic Ecological Niches)
// ============================================================================

/// Acoustic environment niche shaping Crosstalk performance priors and Ember resonance character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum EnvironmentProfile {
    Cathedral,
    NeonClub,
    GlassChamber,
    Wilderness,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvironmentAcoustics {
    pub space_bias: f64,
    pub chamber_bias: f64,
    pub weirdness_bias: f64,
    pub competition_bias: f64,
    pub density_bias: f64,
    pub scatter_bias: f64,
    pub desk_bias: f64,
    pub root_shift_semitones: i32,
    pub ember_damping_scale: f32,
    pub ember_coupling_scale: f32,
    pub ember_feedback_bias: f32,
    pub default_carry_policy: CarryPolicy,
}

impl EnvironmentProfile {
    pub const fn acoustics(self) -> EnvironmentAcoustics {
        match self {
            Self::Cathedral => EnvironmentAcoustics {
                space_bias: 0.92,
                chamber_bias: 0.84,
                weirdness_bias: 0.34,
                competition_bias: 0.42,
                density_bias: 0.42,
                scatter_bias: 0.56,
                desk_bias: 0.78,
                root_shift_semitones: -3,
                ember_damping_scale: 0.76,
                ember_coupling_scale: 1.18,
                ember_feedback_bias: 0.10,
                default_carry_policy: CarryPolicy::ReservoirOnly,
            },
            Self::NeonClub => EnvironmentAcoustics {
                space_bias: 0.34,
                chamber_bias: 0.20,
                weirdness_bias: 0.64,
                competition_bias: 0.90,
                density_bias: 0.86,
                scatter_bias: 0.34,
                desk_bias: 0.86,
                root_shift_semitones: 3,
                ember_damping_scale: 1.34,
                ember_coupling_scale: 0.86,
                ember_feedback_bias: -0.08,
                default_carry_policy: CarryPolicy::Reset,
            },
            Self::GlassChamber => EnvironmentAcoustics {
                space_bias: 0.68,
                chamber_bias: 0.78,
                weirdness_bias: 0.68,
                competition_bias: 0.64,
                density_bias: 0.54,
                scatter_bias: 0.66,
                desk_bias: 0.74,
                root_shift_semitones: 2,
                ember_damping_scale: 0.92,
                ember_coupling_scale: 1.12,
                ember_feedback_bias: 0.06,
                default_carry_policy: CarryPolicy::ReservoirOnly,
            },
            Self::Wilderness => EnvironmentAcoustics {
                space_bias: 0.80,
                chamber_bias: 0.58,
                weirdness_bias: 0.86,
                competition_bias: 0.76,
                density_bias: 0.58,
                scatter_bias: 0.84,
                desk_bias: 0.66,
                root_shift_semitones: -2,
                ember_damping_scale: 0.88,
                ember_coupling_scale: 1.06,
                ember_feedback_bias: 0.08,
                default_carry_policy: CarryPolicy::Continuous,
            },
        }
    }

    pub fn build_founder_genome(self, style: EnsembleStyle) -> Result<EmberGenome> {
        let mut g = EmberGenome::reference_coupled_l0();
        let ac = self.acoustics();
        let style_couple = match style {
            EnsembleStyle::VelvetBand => 1.00,
            EnsembleStyle::NeonBounce => 0.92,
            EnsembleStyle::IronChoir => 1.12,
            EnsembleStyle::GlassQuartet => 1.08,
        };
        g.id = format!("civ-{self:?}-{style:?}").to_ascii_lowercase();
        g.family = format!("civilization_{self:?}").to_ascii_lowercase();
        g.damping_base = (g.damping_base * ac.ember_damping_scale).clamp(0.25, 12.0);
        g.coupling = (g.coupling * ac.ember_coupling_scale * style_couple).clamp(0.10, 0.92);
        g.feedback_gain = (g.feedback_gain + ac.ember_feedback_bias).clamp(0.15, 0.90);
        g.canonicalized()
    }
}

fn style_base_root(style: EnsembleStyle) -> u8 {
    match style {
        EnsembleStyle::VelvetBand => 50,   // D3
        EnsembleStyle::NeonBounce => 53,   // F3
        EnsembleStyle::IronChoir => 45,    // A2
        EnsembleStyle::GlassQuartet => 52, // E3
    }
}

// ============================================================================
// Bounded Personal Motif Lexicon (<= 16 Entries, Consolidation & Forgetting)
// ============================================================================

/// Single consolidated motif entry with provenance, salience, and age tracking.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotifEntry {
    pub intervals: Vec<i16>,
    pub transform: MotifTransform,
    pub salience: f64,
    pub age: u64,
    pub reinforcements: u64,
    pub lineage_birth_id: String,
    pub origin_musician: MusicianId,
    pub transmitted_from: Option<String>,
    pub chamber_hz: Option<f64>,
}

impl MotifEntry {
    pub fn validate(&self) -> Result<()> {
        require(
            !self.intervals.is_empty() && self.intervals.len() <= MAX_MOTIF_INTERVALS,
            format!(
                "motif intervals length {} must be in 1..={MAX_MOTIF_INTERVALS}",
                self.intervals.len()
            ),
        )?;
        require(
            self.salience.is_finite() && (0.0..=1.0).contains(&self.salience),
            format!("motif salience {} must be finite in [0, 1]", self.salience),
        )?;
        require(
            !self.lineage_birth_id.is_empty(),
            "motif lineage_birth_id must not be empty",
        )?;
        if let Some(hz) = self.chamber_hz {
            require(
                hz.is_finite() && hz > 0.0 && hz <= 24_000.0,
                format!("motif chamber_hz {hz} out of finite positive bounds"),
            )?;
        }
        Ok(())
    }

    pub fn utility(&self) -> f64 {
        let reinf_bonus = 1.0 + 0.12 * ((self.reinforcements.min(32) as f64).ln_1p());
        let age_factor = 1.0 / (1.0 + 0.08 * (self.age as f64));
        let fresh_transfer_bonus = if self.transmitted_from.is_some() && self.age <= 1 {
            0.05
        } else {
            0.0
        };
        (self.salience * reinf_bonus * age_factor + fresh_transfer_bonus).clamp(0.0, 4.0)
    }

    pub fn snapshot_bits(&self) -> Value {
        json!({
            "intervals": self.intervals,
            "transform": self.transform,
            "salience_bits": f64_bits(self.salience),
            "age": self.age,
            "reinforcements": self.reinforcements,
            "lineage_birth_id": self.lineage_birth_id,
            "origin_musician": self.origin_musician,
            "transmitted_from": self.transmitted_from,
            "chamber_hz_bits": self.chamber_hz.map(f64_bits),
        })
    }

    pub fn restore_bits(v: &Value) -> Result<Self> {
        let intervals: Vec<i16> = serde_json::from_value(
            v.get("intervals")
                .cloned()
                .ok_or("missing motif.intervals")?,
        )?;
        let transform: MotifTransform = serde_json::from_value(
            v.get("transform")
                .cloned()
                .ok_or("missing motif.transform")?,
        )?;
        let salience = f64_from_bits_field(v, "salience_bits")?;
        let age = u64_field(v, "age")?;
        let reinforcements = u64_field(v, "reinforcements")?;
        let lineage_birth_id = v
            .get("lineage_birth_id")
            .and_then(|x| x.as_str())
            .ok_or("missing motif.lineage_birth_id")?
            .to_string();
        let origin_musician: MusicianId = serde_json::from_value(
            v.get("origin_musician")
                .cloned()
                .ok_or("missing motif.origin_musician")?,
        )?;
        let transmitted_from: Option<String> = match v.get("transmitted_from") {
            Some(Value::String(s)) => Some(s.clone()),
            Some(Value::Null) | None => None,
            _ => return Err("invalid motif.transmitted_from".into()),
        };
        let chamber_hz = match v.get("chamber_hz_bits") {
            Some(Value::Null) | None => None,
            Some(val) => {
                let bits = val.as_u64().ok_or("invalid motif.chamber_hz_bits")?;
                let hz = f64::from_bits(bits);
                require(hz.is_finite() && hz > 0.0, "non-finite motif chamber_hz")?;
                Some(hz)
            }
        };
        let entry = Self {
            intervals,
            transform,
            salience,
            age,
            reinforcements,
            lineage_birth_id,
            origin_musician,
            transmitted_from,
            chamber_hz,
        };
        entry.validate()?;
        Ok(entry)
    }
}

/// Strictly bounded personal motif memory with selective forgetting and consolidation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotifLexicon {
    pub capacity: usize,
    pub entries: Vec<MotifEntry>,
}

impl MotifLexicon {
    pub fn new(capacity: usize) -> Result<Self> {
        require(
            (1..=MAX_LEXICON_ENTRIES).contains(&capacity),
            format!("lexicon capacity {capacity} must be in 1..={MAX_LEXICON_ENTRIES}"),
        )?;
        Ok(Self {
            capacity,
            entries: Vec::new(),
        })
    }

    pub fn validate(&self) -> Result<()> {
        require(
            (1..=MAX_LEXICON_ENTRIES).contains(&self.capacity),
            format!(
                "lexicon capacity {} out of 1..={MAX_LEXICON_ENTRIES}",
                self.capacity
            ),
        )?;
        require(
            self.entries.len() <= self.capacity,
            format!(
                "lexicon len {} exceeds capacity {}",
                self.entries.len(),
                self.capacity
            ),
        )?;
        for entry in &self.entries {
            entry.validate()?;
        }
        Ok(())
    }

    pub fn canonicalize_intervals(raw: &[i16]) -> Vec<i16> {
        raw.iter()
            .take(MAX_MOTIF_INTERVALS)
            .map(|&iv| iv.clamp(-24, 24))
            .collect()
    }

    /// Age all motifs by one performance cycle and decay salience; drop extinguished entries
    /// while preserving at least the highest-utility core motif if non-empty.
    pub fn age_and_decay(&mut self, decay: f64) {
        let d = if decay.is_finite() {
            decay.clamp(0.50, 0.99)
        } else {
            0.90
        };
        for entry in &mut self.entries {
            entry.age = entry.age.saturating_add(1);
            entry.salience = clean_zero((entry.salience * d).clamp(0.0, 1.0));
        }
        if self.entries.len() > 1 {
            self.sort_by_utility();
            let keep_floor = self.entries[0].clone();
            self.entries.retain(|e| e.salience >= 0.02);
            if self.entries.is_empty() {
                self.entries.push(keep_floor);
            }
        }
    }

    /// Consolidate a motif matching an existing interval signature, or insert & selectively forget
    /// lowest-utility entries so `entries.len() <= capacity <= 16` ALWAYS holds.
    pub fn observe_or_consolidate(&mut self, mut incoming: MotifEntry) {
        incoming.intervals = Self::canonicalize_intervals(&incoming.intervals);
        if incoming.intervals.is_empty() {
            return;
        }
        incoming.salience = if incoming.salience.is_finite() {
            clean_zero(incoming.salience.clamp(0.02, 1.0))
        } else {
            0.25
        };
        if let Some(hz) = incoming.chamber_hz {
            if !hz.is_finite() || hz <= 0.0 || hz > 24_000.0 {
                incoming.chamber_hz = None;
            }
        }

        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.intervals == incoming.intervals)
        {
            existing.salience =
                clean_zero((0.62 * existing.salience + 0.52 * incoming.salience).clamp(0.02, 1.0));
            existing.reinforcements = existing.reinforcements.saturating_add(1);
            existing.age /= 2;
            if incoming.salience >= existing.salience * 0.85 {
                existing.transform = incoming.transform;
            }
            if let Some(new_hz) = incoming.chamber_hz {
                existing.chamber_hz = Some(match existing.chamber_hz {
                    Some(old_hz) => 0.65 * old_hz + 0.35 * new_hz,
                    None => new_hz,
                });
            }
            if incoming.transmitted_from.is_some() && existing.transmitted_from.is_none() {
                existing.transmitted_from = incoming.transmitted_from;
            }
        } else {
            self.entries.push(incoming);
        }
        self.prune_to_capacity();
    }

    fn sort_by_utility(&mut self) {
        self.entries.sort_by(|a, b| {
            b.utility()
                .total_cmp(&a.utility())
                .then_with(|| b.salience.total_cmp(&a.salience))
                .then_with(|| b.reinforcements.cmp(&a.reinforcements))
                .then_with(|| a.age.cmp(&b.age))
                .then_with(|| a.intervals.cmp(&b.intervals))
                .then_with(|| a.lineage_birth_id.cmp(&b.lineage_birth_id))
        });
    }

    fn prune_to_capacity(&mut self) {
        self.sort_by_utility();
        let cap = self.capacity.clamp(1, MAX_LEXICON_ENTRIES);
        if self.entries.len() > cap {
            self.entries.truncate(cap);
        }
    }

    pub fn chromaticity(&self) -> f64 {
        if self.entries.is_empty() {
            return 0.0;
        }
        let mut weighted_chroma = 0.0_f64;
        let mut total_w = 0.0_f64;
        for entry in &self.entries {
            let mut chromatic_steps = 0usize;
            for &iv in &entry.intervals {
                let pc = iv.rem_euclid(12);
                if matches!(pc, 1 | 6 | 8 | 11) {
                    chromatic_steps += 1;
                }
            }
            let frac = chromatic_steps as f64 / entry.intervals.len().max(1) as f64;
            let w = entry.salience.max(0.05);
            weighted_chroma += frac * w;
            total_w += w;
        }
        (weighted_chroma / total_w.max(1e-12)).clamp(0.0, 1.0)
    }

    pub fn chamber_linked_fraction(&self) -> f64 {
        if self.entries.is_empty() {
            return 0.0;
        }
        let linked = self
            .entries
            .iter()
            .filter(|e| e.chamber_hz.is_some())
            .count();
        linked as f64 / self.entries.len() as f64
    }

    pub fn snapshot_bits(&self) -> Value {
        let items: Vec<Value> = self.entries.iter().map(MotifEntry::snapshot_bits).collect();
        json!({
            "capacity": self.capacity,
            "entries": items,
        })
    }

    pub fn restore_bits(v: &Value) -> Result<Self> {
        let capacity = u64_field(v, "capacity")? as usize;
        let arr = v
            .get("entries")
            .and_then(|x| x.as_array())
            .ok_or("missing lexicon.entries")?;
        let mut entries = Vec::with_capacity(arr.len());
        for item in arr {
            entries.push(MotifEntry::restore_bits(item)?);
        }
        let lex = Self { capacity, entries };
        lex.validate()?;
        Ok(lex)
    }
}

// ============================================================================
// Persistent Musician Identity (All 5 Live Musicians)
// ============================================================================

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MusicianIdentity {
    pub musician: MusicianId,
    pub register_pref: f64,
    pub density_pref: f64,
    pub listening_pref: f64,
    pub adventure_pref: f64,
    pub specialization_score: f64,
    pub novelty_setpoint: f64,
    pub preferred_transform: MotifTransform,
    pub transform_weights: [f64; NUM_TRANSFORMS],
    pub performances_seen: u64,
    pub lexicon: MotifLexicon,
}

impl MusicianIdentity {
    pub fn founder(
        musician: MusicianId,
        style: EnsembleStyle,
        environment: EnvironmentProfile,
        seed: u64,
    ) -> Result<Self> {
        let mut rng = Rng::new(derive(
            seed,
            &[0x4349_564d_5553_4943, musician.index() as u64],
        ));
        let ac = environment.acoustics();
        let (reg, dens, list, adv, spec, nov, init_tx) = match musician {
            MusicianId::Vox => (0.62, 0.52, 0.72, 0.48, 0.58, 0.50, MotifTransform::Echo),
            MusicianId::Glass => (0.50, 0.46, 0.78, 0.56, 0.62, 0.48, MotifTransform::Invert),
            MusicianId::Spark => (0.74, 0.62, 0.66, 0.60, 0.56, 0.58, MotifTransform::Diminish),
            MusicianId::Floor => (0.24, 0.56, 0.60, 0.36, 0.68, 0.42, MotifTransform::Augment),
            MusicianId::Pulse | MusicianId::Ghost => {
                (0.34, 0.66, 0.62, 0.42, 0.66, 0.52, MotifTransform::Diminish)
            }
        };

        let style_adv = match style {
            EnsembleStyle::VelvetBand => 0.0,
            EnsembleStyle::NeonBounce => 0.04,
            EnsembleStyle::IronChoir => 0.02,
            EnsembleStyle::GlassQuartet => 0.06,
        };
        let style_dens = match style {
            EnsembleStyle::VelvetBand => 0.0,
            EnsembleStyle::NeonBounce => 0.08,
            EnsembleStyle::IronChoir => -0.04,
            EnsembleStyle::GlassQuartet => -0.02,
        };
        let jitter = |r: &mut Rng| f64::from(r.signed()) * 0.025;

        let register_pref = (reg + jitter(&mut rng)).clamp(0.18, 0.82);
        let density_pref = (0.75 * dens + 0.25 * ac.density_bias + style_dens + jitter(&mut rng))
            .clamp(0.18, 0.82);
        let listening_pref = (list + jitter(&mut rng)).clamp(0.18, 0.82);
        let adventure_pref = (0.70 * adv + 0.30 * ac.weirdness_bias + style_adv + jitter(&mut rng))
            .clamp(0.18, 0.82);
        let specialization_score = (spec + jitter(&mut rng)).clamp(0.18, 0.82);
        let novelty_setpoint =
            (0.75 * nov + 0.25 * ac.weirdness_bias + jitter(&mut rng)).clamp(0.18, 0.82);

        let mut transform_weights = [0.12_f64; NUM_TRANSFORMS];
        transform_weights[transform_index(init_tx)] = 0.40;
        normalize_simplex(&mut transform_weights);

        Ok(Self {
            musician,
            register_pref,
            density_pref,
            listening_pref,
            adventure_pref,
            specialization_score,
            novelty_setpoint,
            preferred_transform: init_tx,
            transform_weights,
            performances_seen: 0,
            lexicon: MotifLexicon::new(MAX_LEXICON_ENTRIES)?,
        })
    }

    pub fn trait_array(&self) -> [f64; TRAITS_PER_MUSICIAN] {
        [
            self.register_pref,
            self.density_pref,
            self.listening_pref,
            self.adventure_pref,
            self.specialization_score,
            self.novelty_setpoint,
        ]
    }

    pub fn set_trait_array(&mut self, t: [f64; TRAITS_PER_MUSICIAN]) {
        self.register_pref = clean_zero(t[0]);
        self.density_pref = clean_zero(t[1]);
        self.listening_pref = clean_zero(t[2]);
        self.adventure_pref = clean_zero(t[3]);
        self.specialization_score = clean_zero(t[4]);
        self.novelty_setpoint = clean_zero(t[5]);
    }

    pub fn refresh_preferred_transform(&mut self) {
        normalize_simplex(&mut self.transform_weights);
        let mut best_i = 0usize;
        let mut best_v = self.transform_weights[0];
        for (i, &v) in self.transform_weights.iter().enumerate().skip(1) {
            if v > best_v + 1e-12 {
                best_v = v;
                best_i = i;
            }
        }
        self.preferred_transform = transform_from_index(best_i);
    }

    pub fn validate(&self) -> Result<()> {
        for (name, val) in [
            ("register_pref", self.register_pref),
            ("density_pref", self.density_pref),
            ("listening_pref", self.listening_pref),
            ("adventure_pref", self.adventure_pref),
            ("specialization_score", self.specialization_score),
            ("novelty_setpoint", self.novelty_setpoint),
        ] {
            require(
                val.is_finite() && (0.05..=0.95).contains(&val),
                format!(
                    "musician {:?} {name}={val} out of [0.05, 0.95]",
                    self.musician
                ),
            )?;
        }
        for &w in &self.transform_weights {
            require(
                w.is_finite() && (0.0..=1.0).contains(&w),
                "musician transform_weight must be finite in [0, 1]",
            )?;
        }
        self.lexicon.validate()?;
        Ok(())
    }

    pub fn snapshot_bits(&self) -> Value {
        json!({
            "musician": self.musician,
            "register_pref_bits": f64_bits(self.register_pref),
            "density_pref_bits": f64_bits(self.density_pref),
            "listening_pref_bits": f64_bits(self.listening_pref),
            "adventure_pref_bits": f64_bits(self.adventure_pref),
            "specialization_score_bits": f64_bits(self.specialization_score),
            "novelty_setpoint_bits": f64_bits(self.novelty_setpoint),
            "preferred_transform": self.preferred_transform,
            "transform_weights_bits": f64_vec_bits(&self.transform_weights),
            "performances_seen": self.performances_seen,
            "lexicon": self.lexicon.snapshot_bits(),
        })
    }

    pub fn restore_bits(v: &Value) -> Result<Self> {
        let musician: MusicianId = serde_json::from_value(
            v.get("musician")
                .cloned()
                .ok_or("missing musician_identity.musician")?,
        )?;
        let preferred_transform: MotifTransform = serde_json::from_value(
            v.get("preferred_transform")
                .cloned()
                .ok_or("missing musician_identity.preferred_transform")?,
        )?;
        let tw_vec = f64_vec_from_bits_field(v, "transform_weights_bits")?;
        require(
            tw_vec.len() == NUM_TRANSFORMS,
            "invalid musician transform_weights length",
        )?;
        let mut transform_weights = [0.0_f64; NUM_TRANSFORMS];
        transform_weights.copy_from_slice(&tw_vec);
        let lexicon = MotifLexicon::restore_bits(
            v.get("lexicon")
                .ok_or("missing musician_identity.lexicon")?,
        )?;
        let id = Self {
            musician,
            register_pref: f64_from_bits_field(v, "register_pref_bits")?,
            density_pref: f64_from_bits_field(v, "density_pref_bits")?,
            listening_pref: f64_from_bits_field(v, "listening_pref_bits")?,
            adventure_pref: f64_from_bits_field(v, "adventure_pref_bits")?,
            specialization_score: f64_from_bits_field(v, "specialization_score_bits")?,
            novelty_setpoint: f64_from_bits_field(v, "novelty_setpoint_bits")?,
            preferred_transform,
            transform_weights,
            performances_seen: u64_field(v, "performances_seen")?,
            lexicon,
        };
        id.validate()?;
        Ok(id)
    }
}

fn flatten_musician_traits(
    musicians: &[MusicianIdentity; ACTIVE_MUSICIANS],
) -> [f64; TOTAL_TRAIT_DIM] {
    let mut out = [0.0_f64; TOTAL_TRAIT_DIM];
    for (m, id) in musicians.iter().enumerate() {
        let arr = id.trait_array();
        for k in 0..TRAITS_PER_MUSICIAN {
            out[m * TRAITS_PER_MUSICIAN + k] = arr[k];
        }
    }
    out
}

fn musician_trait_l2_distance(
    a: &[MusicianIdentity; ACTIVE_MUSICIANS],
    b: &[MusicianIdentity; ACTIVE_MUSICIANS],
) -> f64 {
    let fa = flatten_musician_traits(a);
    let fb = flatten_musician_traits(b);
    fa.iter()
        .zip(fb.iter())
        .map(|(&x, &y)| (x - y).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn musician_trait_norm(a: &[MusicianIdentity; ACTIVE_MUSICIANS]) -> f64 {
    flatten_musician_traits(a)
        .iter()
        .map(|&x| x * x)
        .sum::<f64>()
        .sqrt()
}

fn project_musicians_into_founder_ball(
    active: &mut [MusicianIdentity; ACTIVE_MUSICIANS],
    founder: &[MusicianIdentity; ACTIVE_MUSICIANS],
    max_founder_l2_rel: f64,
) {
    let f = flatten_musician_traits(founder);
    let mut x = flatten_musician_traits(active);
    for (k, val) in x.iter_mut().enumerate() {
        *val = if val.is_finite() {
            val.clamp(0.05, 0.95)
        } else {
            f[k]
        };
    }

    let f_norm = f.iter().map(|&v| v * v).sum::<f64>().sqrt();
    let max_disp = max_founder_l2_rel.max(0.0) * f_norm;
    let disp = x
        .iter()
        .zip(f.iter())
        .map(|(&a, &b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt();
    if disp > max_disp && disp > 1e-15 {
        let scale = ((max_disp / disp).min(1.0)) * (1.0 - 1e-12);
        for k in 0..TOTAL_TRAIT_DIM {
            x[k] = (f[k] + (x[k] - f[k]) * scale).clamp(0.05, 0.95);
        }
    }

    for (m, id) in active.iter_mut().enumerate() {
        let mut arr = [0.0_f64; TRAITS_PER_MUSICIAN];
        for k in 0..TRAITS_PER_MUSICIAN {
            arr[k] = x[m * TRAITS_PER_MUSICIAN + k];
        }
        id.set_trait_array(arr);
    }
}

// ============================================================================
// Learned 5x5x3 Signed Affinity Matrix (Founder-Anchored L2 Ball <= 0.25)
// ============================================================================

/// Learned 5x5 signed relational norms across the five live musicians
/// (`Vox=0, Glass=1, Spark=2, Floor=3, Pulse=4`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AffinityMatrix {
    pub handoff_fluency: [[f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS],
    pub theft_reciprocity: [[f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS],
    pub spotlight_deference: [[f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS],
}

impl AffinityMatrix {
    pub fn zeros() -> Self {
        Self {
            handoff_fluency: [[0.0; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS],
            theft_reciprocity: [[0.0; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS],
            spotlight_deference: [[0.0; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS],
        }
    }

    /// Style-authentic, environment-nuanced deterministic founder relational prior with strictly
    /// positive Frobenius norm (`~1.5..2.0`) and entries strictly inside `[-0.45, 0.45]`.
    pub fn founder_prior(style: EnsembleStyle, environment: EnvironmentProfile, seed: u64) -> Self {
        let mut rng = Rng::new(derive(seed, &[0x4349_5641_4646_494e]));
        let ac = environment.acoustics();
        let mut m = Self::zeros();

        let style_comp_bias = match style {
            EnsembleStyle::VelvetBand => 0.05,
            EnsembleStyle::NeonBounce => -0.06,
            EnsembleStyle::IronChoir => 0.02,
            EnsembleStyle::GlassQuartet => 0.08,
        };
        let env_coop = (0.60 - ac.competition_bias) * 0.25;

        // Baseline musical coupling structure across the 5 musicians:
        // Vox(0) <-> Glass(1) warm lyrical support; Vox(0) <-> Spark(2) agile call/response;
        // Floor(3) <-> Pulse(4) rhythmic pocket lock.
        let base_handoff: [[f64; 5]; 5] = [
            [0.0, 0.30, 0.24, 0.10, 0.08],
            [0.28, 0.0, 0.26, 0.14, 0.10],
            [0.22, 0.24, 0.0, 0.12, 0.14],
            [0.10, 0.16, 0.12, 0.0, 0.32],
            [0.08, 0.12, 0.16, 0.34, 0.0],
        ];
        let base_theft: [[f64; 5]; 5] = [
            [0.0, 0.18, 0.22, 0.06, -0.06],
            [0.20, 0.0, 0.24, 0.10, -0.05],
            [0.24, 0.20, 0.0, 0.08, 0.06],
            [0.05, 0.12, 0.08, 0.0, 0.18],
            [-0.05, -0.04, 0.08, 0.20, 0.0],
        ];
        let base_defer: [[f64; 5]; 5] = [
            [0.0, 0.22, 0.16, 0.14, 0.12],
            [0.28, 0.0, 0.22, 0.16, 0.12],
            [0.20, 0.18, 0.0, 0.12, 0.10],
            [0.24, 0.22, 0.18, 0.0, 0.16],
            [0.18, 0.16, 0.14, 0.20, 0.0],
        ];

        for i in 0..ACTIVE_MUSICIANS {
            for j in 0..ACTIVE_MUSICIANS {
                if i == j {
                    continue;
                }
                let j1 = f64::from(rng.signed()) * 0.03;
                let j2 = f64::from(rng.signed()) * 0.03;
                let j3 = f64::from(rng.signed()) * 0.03;
                m.handoff_fluency[i][j] = clean_zero(
                    (base_handoff[i][j] + style_comp_bias + env_coop + j1).clamp(-0.45, 0.45),
                );
                m.theft_reciprocity[i][j] =
                    clean_zero((base_theft[i][j] - env_coop * 0.6 + j2).clamp(-0.45, 0.45));
                m.spotlight_deference[i][j] = clean_zero(
                    (base_defer[i][j] + style_comp_bias + env_coop + j3).clamp(-0.45, 0.45),
                );
            }
        }
        m
    }

    pub fn validate(&self) -> Result<()> {
        for (name, mat) in [
            ("handoff_fluency", &self.handoff_fluency),
            ("theft_reciprocity", &self.theft_reciprocity),
            ("spotlight_deference", &self.spotlight_deference),
        ] {
            for (i, row) in mat.iter().enumerate() {
                for (j, &val) in row.iter().enumerate() {
                    require(
                        val.is_finite() && (-1.0..=1.0).contains(&val),
                        format!("affinity.{name}[{i}][{j}]={val} out of finite [-1, 1]"),
                    )?;
                    if i == j {
                        require(
                            val == 0.0,
                            format!("affinity.{name}[{i}][{i}] diagonal must be 0.0"),
                        )?;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn frobenius_norm(&self) -> f64 {
        let mut sq = 0.0_f64;
        for mat in [
            &self.handoff_fluency,
            &self.theft_reciprocity,
            &self.spotlight_deference,
        ] {
            for row in mat {
                for &v in row {
                    sq += v * v;
                }
            }
        }
        sq.sqrt()
    }

    pub fn frobenius_distance(&self, other: &Self) -> f64 {
        let mut sq = 0.0_f64;
        for (a, b) in [
            (&self.handoff_fluency, &other.handoff_fluency),
            (&self.theft_reciprocity, &other.theft_reciprocity),
            (&self.spotlight_deference, &other.spotlight_deference),
        ] {
            for i in 0..ACTIVE_MUSICIANS {
                for j in 0..ACTIVE_MUSICIANS {
                    let d = a[i][j] - b[i][j];
                    sq += d * d;
                }
            }
        }
        sq.sqrt()
    }

    pub fn relative_distance_from(&self, founder: &Self) -> f64 {
        let denom = founder.frobenius_norm();
        if denom <= 1e-15 {
            0.0
        } else {
            self.frobenius_distance(founder) / denom
        }
    }

    /// Strict convex projection into the founder-anchored L2 ball
    /// `||A - A_founder||_F <= max_founder_l2_rel * ||A_founder||_F`
    /// while preserving `|a_ij| <= 1.0` and `a_ii == 0.0`.
    pub fn project_into_founder_ball(&mut self, founder: &Self, max_founder_l2_rel: f64) {
        let sanitize_mat = |m: &mut [[f64; 5]; 5], f: &[[f64; 5]; 5]| {
            for i in 0..ACTIVE_MUSICIANS {
                for j in 0..ACTIVE_MUSICIANS {
                    if i == j {
                        m[i][j] = 0.0;
                    } else if m[i][j].is_finite() {
                        m[i][j] = clean_zero(m[i][j].clamp(-1.0, 1.0));
                    } else {
                        m[i][j] = f[i][j];
                    }
                }
            }
        };
        sanitize_mat(&mut self.handoff_fluency, &founder.handoff_fluency);
        sanitize_mat(&mut self.theft_reciprocity, &founder.theft_reciprocity);
        sanitize_mat(&mut self.spotlight_deference, &founder.spotlight_deference);

        let f_norm = founder.frobenius_norm();
        let max_disp = max_founder_l2_rel.max(0.0) * f_norm;
        let disp = self.frobenius_distance(founder);
        if disp > max_disp && disp > 1e-15 {
            let scale = ((max_disp / disp).min(1.0)) * (1.0 - 1e-12);
            let scale_mat = |m: &mut [[f64; 5]; 5], f: &[[f64; 5]; 5]| {
                for i in 0..ACTIVE_MUSICIANS {
                    for j in 0..ACTIVE_MUSICIANS {
                        if i == j {
                            m[i][j] = 0.0;
                        } else {
                            m[i][j] = clean_zero(
                                (f[i][j] + (m[i][j] - f[i][j]) * scale).clamp(-1.0, 1.0),
                            );
                        }
                    }
                }
            };
            scale_mat(&mut self.handoff_fluency, &founder.handoff_fluency);
            scale_mat(&mut self.theft_reciprocity, &founder.theft_reciprocity);
            scale_mat(&mut self.spotlight_deference, &founder.spotlight_deference);
        }
    }

    pub fn mean_off_diagonal(mat: &[[f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS]) -> f64 {
        let mut sum = 0.0_f64;
        let mut cnt = 0usize;
        for (i, row) in mat.iter().enumerate() {
            for (j, &v) in row.iter().enumerate() {
                if i != j {
                    sum += v;
                    cnt += 1;
                }
            }
        }
        sum / cnt.max(1) as f64
    }

    pub fn snapshot_bits(&self) -> Value {
        let flat = |m: &[[f64; 5]; 5]| -> Vec<f64> {
            let mut out = Vec::with_capacity(AFFINITY_CELLS_PER_CHANNEL);
            for row in m {
                out.extend_from_slice(row);
            }
            out
        };
        json!({
            "handoff_fluency_bits": f64_vec_bits(&flat(&self.handoff_fluency)),
            "theft_reciprocity_bits": f64_vec_bits(&flat(&self.theft_reciprocity)),
            "spotlight_deference_bits": f64_vec_bits(&flat(&self.spotlight_deference)),
        })
    }

    pub fn restore_bits(v: &Value) -> Result<Self> {
        let unflat = |key: &str| -> Result<[[f64; 5]; 5]> {
            let flat = f64_vec_from_bits_field(v, key)?;
            require(
                flat.len() == AFFINITY_CELLS_PER_CHANNEL,
                format!("affinity.{key} must have 25 elements"),
            )?;
            let mut m = [[0.0_f64; 5]; 5];
            for i in 0..ACTIVE_MUSICIANS {
                for j in 0..ACTIVE_MUSICIANS {
                    m[i][j] = flat[i * ACTIVE_MUSICIANS + j];
                }
            }
            Ok(m)
        };
        let mat = Self {
            handoff_fluency: unflat("handoff_fluency_bits")?,
            theft_reciprocity: unflat("theft_reciprocity_bits")?,
            spotlight_deference: unflat("spotlight_deference_bits")?,
        };
        mat.validate()?;
        Ok(mat)
    }
}

// ============================================================================
// Three Separated Timescales: Fast / Meso / Long-Term
// ============================================================================

/// Timescale (a): Fast inter-performance transient state governed by `CarryPolicy`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FastPerformanceState {
    pub carry_policy: CarryPolicy,
    pub has_prior_performance: bool,
    pub virtual_gap_seconds: f64,
    pub residual_tension: f64,
    pub residual_fatigue: f64,
    pub residual_openness: f64,
    pub residual_flux: f64,
    pub carryover_reservoir_energy: f64,
    pub last_lead_owner: MusicianId,
    pub last_regime: GrooveRegime,
}

impl FastPerformanceState {
    pub fn fresh(carry_policy: CarryPolicy) -> Self {
        Self {
            carry_policy,
            has_prior_performance: false,
            virtual_gap_seconds: 0.0,
            residual_tension: 0.25,
            residual_fatigue: 0.0,
            residual_openness: 0.65,
            residual_flux: 0.15,
            carryover_reservoir_energy: 0.0,
            last_lead_owner: MusicianId::Vox,
            last_regime: GrooveRegime::Stillness,
        }
    }

    pub fn reset(&mut self) {
        let policy = self.carry_policy;
        *self = Self::fresh(policy);
    }

    pub fn validate(&self) -> Result<()> {
        require(
            self.virtual_gap_seconds.is_finite() && self.virtual_gap_seconds >= 0.0,
            "fast.virtual_gap_seconds must be finite >= 0",
        )?;
        for (name, val) in [
            ("residual_tension", self.residual_tension),
            ("residual_fatigue", self.residual_fatigue),
            ("residual_openness", self.residual_openness),
        ] {
            require(
                val.is_finite() && (0.0..=1.0).contains(&val),
                format!("fast.{name}={val} out of [0, 1]"),
            )?;
        }
        require(
            self.residual_flux.is_finite() && self.residual_flux >= 0.0,
            "fast.residual_flux must be finite >= 0",
        )?;
        require(
            self.carryover_reservoir_energy.is_finite() && self.carryover_reservoir_energy >= 0.0,
            "fast.carryover_reservoir_energy must be finite >= 0",
        )?;
        Ok(())
    }

    pub fn snapshot_bits(&self) -> Value {
        json!({
            "carry_policy": self.carry_policy,
            "has_prior_performance": self.has_prior_performance,
            "virtual_gap_seconds_bits": f64_bits(self.virtual_gap_seconds),
            "residual_tension_bits": f64_bits(self.residual_tension),
            "residual_fatigue_bits": f64_bits(self.residual_fatigue),
            "residual_openness_bits": f64_bits(self.residual_openness),
            "residual_flux_bits": f64_bits(self.residual_flux),
            "carryover_reservoir_energy_bits": f64_bits(self.carryover_reservoir_energy),
            "last_lead_owner": self.last_lead_owner,
            "last_regime": self.last_regime,
        })
    }

    pub fn restore_bits(v: &Value) -> Result<Self> {
        let carry_policy: CarryPolicy = serde_json::from_value(
            v.get("carry_policy")
                .cloned()
                .ok_or("missing fast.carry_policy")?,
        )?;
        let has_prior_performance = v
            .get("has_prior_performance")
            .and_then(|x| x.as_bool())
            .ok_or("missing fast.has_prior_performance")?;
        let last_lead_owner: MusicianId = serde_json::from_value(
            v.get("last_lead_owner")
                .cloned()
                .ok_or("missing fast.last_lead_owner")?,
        )?;
        let last_regime: GrooveRegime = serde_json::from_value(
            v.get("last_regime")
                .cloned()
                .ok_or("missing fast.last_regime")?,
        )?;
        let st = Self {
            carry_policy,
            has_prior_performance,
            virtual_gap_seconds: f64_from_bits_field(v, "virtual_gap_seconds_bits")?,
            residual_tension: f64_from_bits_field(v, "residual_tension_bits")?,
            residual_fatigue: f64_from_bits_field(v, "residual_fatigue_bits")?,
            residual_openness: f64_from_bits_field(v, "residual_openness_bits")?,
            residual_flux: f64_from_bits_field(v, "residual_flux_bits")?,
            carryover_reservoir_energy: f64_from_bits_field(v, "carryover_reservoir_energy_bits")?,
            last_lead_owner,
            last_regime,
        };
        st.validate()?;
        Ok(st)
    }
}

/// Consolidated macro-cultural and acoustic fingerprint for a musical tradition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TraditionFingerprint {
    /// Probability distribution across the 6 `GrooveRegime`s (sums to 1.0).
    pub regime_dist: [f64; NUM_REGIMES],
    /// Probability distribution across the 6 `MotifTransform`s (sums to 1.0).
    pub transform_dist: [f64; NUM_TRANSFORMS],
    pub mean_spectral_centroid_hz: f64,
    pub mean_spectral_bandwidth_hz: f64,
    pub mean_crest_factor_db: f64,
    pub mean_stereo_correlation: f64,
    pub mean_ember_wet_rms: f64,
    pub mean_ember_perceptual_reward: f64,
    pub mean_handoffs_per_perf: f64,
    pub mean_thefts_per_perf: f64,
    pub mean_chamber_adoptions_per_perf: f64,
    pub observations: u64,
    /// Bounded top-salience cross-ensemble signature motifs (`<= MAX_SIGNATURE_MOTIFS = 8`).
    pub signature_motifs: Vec<Vec<i16>>,
}

impl TraditionFingerprint {
    pub fn founder(environment: EnvironmentProfile) -> Self {
        let mut regime_dist = match environment {
            EnvironmentProfile::Cathedral => [0.28, 0.18, 0.28, 0.10, 0.10, 0.06],
            EnvironmentProfile::NeonClub => [0.08, 0.16, 0.16, 0.30, 0.24, 0.06],
            EnvironmentProfile::GlassChamber => [0.20, 0.24, 0.18, 0.18, 0.14, 0.06],
            EnvironmentProfile::Wilderness => [0.18, 0.18, 0.22, 0.16, 0.18, 0.08],
        };
        normalize_simplex(&mut regime_dist);
        let mut transform_dist = [1.0 / (NUM_TRANSFORMS as f64); NUM_TRANSFORMS];
        normalize_simplex(&mut transform_dist);
        let init_centroid = match environment {
            EnvironmentProfile::Cathedral => 1_150.0,
            EnvironmentProfile::NeonClub => 2_250.0,
            EnvironmentProfile::GlassChamber => 1_650.0,
            EnvironmentProfile::Wilderness => 1_450.0,
        };
        Self {
            regime_dist,
            transform_dist,
            mean_spectral_centroid_hz: init_centroid,
            mean_spectral_bandwidth_hz: 1_200.0,
            mean_crest_factor_db: 12.0,
            mean_stereo_correlation: 0.55,
            mean_ember_wet_rms: 0.08,
            mean_ember_perceptual_reward: 0.65,
            mean_handoffs_per_perf: 0.0,
            mean_thefts_per_perf: 0.0,
            mean_chamber_adoptions_per_perf: 0.0,
            observations: 0,
            signature_motifs: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        require(
            self.signature_motifs.len() <= MAX_SIGNATURE_MOTIFS,
            format!(
                "tradition signature_motifs len {} exceeds {MAX_SIGNATURE_MOTIFS}",
                self.signature_motifs.len()
            ),
        )?;
        for &p in &self.regime_dist {
            require(
                p.is_finite() && (0.0..=1.0).contains(&p),
                "invalid regime_dist",
            )?;
        }
        for &p in &self.transform_dist {
            require(
                p.is_finite() && (0.0..=1.0).contains(&p),
                "invalid transform_dist",
            )?;
        }
        for (name, val) in [
            ("mean_spectral_centroid_hz", self.mean_spectral_centroid_hz),
            (
                "mean_spectral_bandwidth_hz",
                self.mean_spectral_bandwidth_hz,
            ),
            ("mean_crest_factor_db", self.mean_crest_factor_db),
            ("mean_stereo_correlation", self.mean_stereo_correlation),
            ("mean_ember_wet_rms", self.mean_ember_wet_rms),
            (
                "mean_ember_perceptual_reward",
                self.mean_ember_perceptual_reward,
            ),
            ("mean_handoffs_per_perf", self.mean_handoffs_per_perf),
            ("mean_thefts_per_perf", self.mean_thefts_per_perf),
            (
                "mean_chamber_adoptions_per_perf",
                self.mean_chamber_adoptions_per_perf,
            ),
        ] {
            require(val.is_finite(), format!("tradition.{name} must be finite"))?;
        }
        Ok(())
    }

    pub fn snapshot_bits(&self) -> Value {
        json!({
            "regime_dist_bits": f64_vec_bits(&self.regime_dist),
            "transform_dist_bits": f64_vec_bits(&self.transform_dist),
            "mean_spectral_centroid_hz_bits": f64_bits(self.mean_spectral_centroid_hz),
            "mean_spectral_bandwidth_hz_bits": f64_bits(self.mean_spectral_bandwidth_hz),
            "mean_crest_factor_db_bits": f64_bits(self.mean_crest_factor_db),
            "mean_stereo_correlation_bits": f64_bits(self.mean_stereo_correlation),
            "mean_ember_wet_rms_bits": f64_bits(self.mean_ember_wet_rms),
            "mean_ember_perceptual_reward_bits": f64_bits(self.mean_ember_perceptual_reward),
            "mean_handoffs_per_perf_bits": f64_bits(self.mean_handoffs_per_perf),
            "mean_thefts_per_perf_bits": f64_bits(self.mean_thefts_per_perf),
            "mean_chamber_adoptions_per_perf_bits": f64_bits(self.mean_chamber_adoptions_per_perf),
            "observations": self.observations,
            "signature_motifs": self.signature_motifs,
        })
    }

    pub fn restore_bits(v: &Value) -> Result<Self> {
        let rv = f64_vec_from_bits_field(v, "regime_dist_bits")?;
        require(
            rv.len() == NUM_REGIMES,
            "invalid tradition.regime_dist_bits",
        )?;
        let mut regime_dist = [0.0_f64; NUM_REGIMES];
        regime_dist.copy_from_slice(&rv);

        let tv = f64_vec_from_bits_field(v, "transform_dist_bits")?;
        require(
            tv.len() == NUM_TRANSFORMS,
            "invalid tradition.transform_dist_bits",
        )?;
        let mut transform_dist = [0.0_f64; NUM_TRANSFORMS];
        transform_dist.copy_from_slice(&tv);

        let signature_motifs: Vec<Vec<i16>> = serde_json::from_value(
            v.get("signature_motifs")
                .cloned()
                .ok_or("missing tradition.signature_motifs")?,
        )?;
        let fp = Self {
            regime_dist,
            transform_dist,
            mean_spectral_centroid_hz: f64_from_bits_field(v, "mean_spectral_centroid_hz_bits")?,
            mean_spectral_bandwidth_hz: f64_from_bits_field(v, "mean_spectral_bandwidth_hz_bits")?,
            mean_crest_factor_db: f64_from_bits_field(v, "mean_crest_factor_db_bits")?,
            mean_stereo_correlation: f64_from_bits_field(v, "mean_stereo_correlation_bits")?,
            mean_ember_wet_rms: f64_from_bits_field(v, "mean_ember_wet_rms_bits")?,
            mean_ember_perceptual_reward: f64_from_bits_field(
                v,
                "mean_ember_perceptual_reward_bits",
            )?,
            mean_handoffs_per_perf: f64_from_bits_field(v, "mean_handoffs_per_perf_bits")?,
            mean_thefts_per_perf: f64_from_bits_field(v, "mean_thefts_per_perf_bits")?,
            mean_chamber_adoptions_per_perf: f64_from_bits_field(
                v,
                "mean_chamber_adoptions_per_perf_bits",
            )?,
            observations: u64_field(v, "observations")?,
            signature_motifs,
        };
        fp.validate()?;
        Ok(fp)
    }
}

pub fn default_civilization_plasticity_config() -> PlasticityConfig {
    PlasticityConfig {
        beta: 0.30,
        eta: 0.16,
        mu: 0.08,
        max_step_delta: 0.07,
        max_founder_l2_rel: DEFAULT_MAX_FOUNDER_L2_REL,
        adapt_reservoirs: true,
        adapt_partials: true,
    }
}

fn plasticity_cfg_snapshot_bits(cfg: &PlasticityConfig) -> Value {
    json!({
        "beta_bits": f64_bits(cfg.beta),
        "eta_bits": f64_bits(cfg.eta),
        "mu_bits": f64_bits(cfg.mu),
        "max_step_delta_bits": f64_bits(cfg.max_step_delta),
        "max_founder_l2_rel_bits": f64_bits(cfg.max_founder_l2_rel),
        "adapt_reservoirs": cfg.adapt_reservoirs,
        "adapt_partials": cfg.adapt_partials,
    })
}

fn plasticity_cfg_restore_bits(v: &Value) -> Result<PlasticityConfig> {
    let cfg = PlasticityConfig {
        beta: f64_from_bits_field(v, "beta_bits")?,
        eta: f64_from_bits_field(v, "eta_bits")?,
        mu: f64_from_bits_field(v, "mu_bits")?,
        max_step_delta: f64_from_bits_field(v, "max_step_delta_bits")?,
        max_founder_l2_rel: f64_from_bits_field(v, "max_founder_l2_rel_bits")?,
        adapt_reservoirs: v
            .get("adapt_reservoirs")
            .and_then(|x| x.as_bool())
            .ok_or("missing plasticity.adapt_reservoirs")?,
        adapt_partials: v
            .get("adapt_partials")
            .and_then(|x| x.as_bool())
            .ok_or("missing plasticity.adapt_partials")?,
    };
    require(
        cfg.max_founder_l2_rel > 0.0
            && cfg.max_founder_l2_rel <= DEFAULT_MAX_FOUNDER_L2_REL + 1e-12,
        format!(
            "civilization max_founder_l2_rel={} exceeds hard cap {DEFAULT_MAX_FOUNDER_L2_REL}",
            cfg.max_founder_l2_rel
        ),
    )?;
    Ok(cfg)
}

/// Timescale (b): Meso performance memory — consolidated motifs, traits, relational norms,
/// and tradition fingerprint, anchored strictly to founder state.
#[derive(Clone, Debug)]
pub struct MesoMemoryState {
    pub founder_musicians: [MusicianIdentity; ACTIVE_MUSICIANS],
    pub musicians: [MusicianIdentity; ACTIVE_MUSICIANS],
    pub founder_affinity: AffinityMatrix,
    pub affinity: AffinityMatrix,
    pub tradition: TraditionFingerprint,
    pub plasticity: PlasticityConfig,
    pub consolidations_applied: u64,
    pub cultural_transmissions_received: u64,
}

impl PartialEq for MesoMemoryState {
    fn eq(&self, other: &Self) -> bool {
        self.founder_musicians == other.founder_musicians
            && self.musicians == other.musicians
            && self.founder_affinity == other.founder_affinity
            && self.affinity == other.affinity
            && self.tradition == other.tradition
            && self.plasticity.beta.to_bits() == other.plasticity.beta.to_bits()
            && self.plasticity.eta.to_bits() == other.plasticity.eta.to_bits()
            && self.plasticity.mu.to_bits() == other.plasticity.mu.to_bits()
            && self.plasticity.max_step_delta.to_bits() == other.plasticity.max_step_delta.to_bits()
            && self.plasticity.max_founder_l2_rel.to_bits()
                == other.plasticity.max_founder_l2_rel.to_bits()
            && self.plasticity.adapt_reservoirs == other.plasticity.adapt_reservoirs
            && self.plasticity.adapt_partials == other.plasticity.adapt_partials
            && self.consolidations_applied == other.consolidations_applied
            && self.cultural_transmissions_received == other.cultural_transmissions_received
    }
}

impl MesoMemoryState {
    pub fn founder(
        style: EnsembleStyle,
        environment: EnvironmentProfile,
        seed: u64,
    ) -> Result<Self> {
        let mut musicians_vec = Vec::with_capacity(ACTIVE_MUSICIANS);
        for i in 0..ACTIVE_MUSICIANS {
            musicians_vec.push(MusicianIdentity::founder(
                MusicianId::from_active_index(i),
                style,
                environment,
                seed,
            )?);
        }
        let founder_musicians: [MusicianIdentity; ACTIVE_MUSICIANS] = musicians_vec
            .try_into()
            .map_err(|_| "expected 5 musicians")?;
        let founder_affinity = AffinityMatrix::founder_prior(style, environment, seed);
        Ok(Self {
            musicians: founder_musicians.clone(),
            founder_musicians,
            affinity: founder_affinity.clone(),
            founder_affinity,
            tradition: TraditionFingerprint::founder(environment),
            plasticity: default_civilization_plasticity_config(),
            consolidations_applied: 0,
            cultural_transmissions_received: 0,
        })
    }

    pub fn affinity_founder_l2_rel(&self) -> f64 {
        self.affinity.relative_distance_from(&self.founder_affinity)
    }

    pub fn trait_founder_l2_rel(&self) -> f64 {
        let denom = musician_trait_norm(&self.founder_musicians);
        if denom <= 1e-15 {
            0.0
        } else {
            musician_trait_l2_distance(&self.musicians, &self.founder_musicians) / denom
        }
    }

    pub fn enforce_bounds(&mut self) {
        let radius = self
            .plasticity
            .max_founder_l2_rel
            .clamp(0.0, DEFAULT_MAX_FOUNDER_L2_REL);
        self.affinity
            .project_into_founder_ball(&self.founder_affinity, radius);
        project_musicians_into_founder_ball(&mut self.musicians, &self.founder_musicians, radius);
        for id in &mut self.musicians {
            id.lexicon.prune_to_capacity();
            id.refresh_preferred_transform();
        }
        self.refresh_signature_motifs();
    }

    pub fn refresh_signature_motifs(&mut self) {
        let mut ranked: Vec<(f64, Vec<i16>)> = Vec::new();
        for id in &self.musicians {
            for e in &id.lexicon.entries {
                ranked.push((e.utility(), e.intervals.clone()));
            }
        }
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let mut uniq: Vec<Vec<i16>> = Vec::with_capacity(MAX_SIGNATURE_MOTIFS);
        for (_, iv) in ranked {
            if !uniq.iter().any(|u| u == &iv) {
                uniq.push(iv);
                if uniq.len() >= MAX_SIGNATURE_MOTIFS {
                    break;
                }
            }
        }
        self.tradition.signature_motifs = uniq;
    }

    pub fn validate(&self) -> Result<()> {
        for m in &self.founder_musicians {
            m.validate()?;
        }
        for m in &self.musicians {
            m.validate()?;
        }
        self.founder_affinity.validate()?;
        self.affinity.validate()?;
        self.tradition.validate()?;
        let cap = self.plasticity.max_founder_l2_rel + 1e-9;
        let aff_rel = self.affinity_founder_l2_rel();
        require(
            aff_rel <= cap,
            format!(
                "affinity relative founder L2 {aff_rel:.6} exceeds bound {:.6}",
                self.plasticity.max_founder_l2_rel
            ),
        )?;
        let trait_rel = self.trait_founder_l2_rel();
        require(
            trait_rel <= cap,
            format!(
                "musician trait relative founder L2 {trait_rel:.6} exceeds bound {:.6}",
                self.plasticity.max_founder_l2_rel
            ),
        )?;
        Ok(())
    }

    pub fn snapshot_bits(&self) -> Value {
        json!({
            "founder_musicians": self.founder_musicians.iter().map(MusicianIdentity::snapshot_bits).collect::<Vec<_>>(),
            "musicians": self.musicians.iter().map(MusicianIdentity::snapshot_bits).collect::<Vec<_>>(),
            "founder_affinity": self.founder_affinity.snapshot_bits(),
            "affinity": self.affinity.snapshot_bits(),
            "tradition": self.tradition.snapshot_bits(),
            "plasticity": plasticity_cfg_snapshot_bits(&self.plasticity),
            "consolidations_applied": self.consolidations_applied,
            "cultural_transmissions_received": self.cultural_transmissions_received,
        })
    }

    pub fn restore_bits(v: &Value) -> Result<Self> {
        let restore_arr = |key: &str| -> Result<[MusicianIdentity; ACTIVE_MUSICIANS]> {
            let arr = v
                .get(key)
                .and_then(|x| x.as_array())
                .ok_or_else(|| format!("missing meso.{key}"))?;
            require(
                arr.len() == ACTIVE_MUSICIANS,
                format!("meso.{key} must have {ACTIVE_MUSICIANS} entries"),
            )?;
            let mut out = Vec::with_capacity(ACTIVE_MUSICIANS);
            for item in arr {
                out.push(MusicianIdentity::restore_bits(item)?);
            }
            out.try_into()
                .map_err(|_| "failed converting musician array".into())
        };
        let state = Self {
            founder_musicians: restore_arr("founder_musicians")?,
            musicians: restore_arr("musicians")?,
            founder_affinity: AffinityMatrix::restore_bits(
                v.get("founder_affinity")
                    .ok_or("missing meso.founder_affinity")?,
            )?,
            affinity: AffinityMatrix::restore_bits(
                v.get("affinity").ok_or("missing meso.affinity")?,
            )?,
            tradition: TraditionFingerprint::restore_bits(
                v.get("tradition").ok_or("missing meso.tradition")?,
            )?,
            plasticity: plasticity_cfg_restore_bits(
                v.get("plasticity").ok_or("missing meso.plasticity")?,
            )?,
            consolidations_applied: u64_field(v, "consolidations_applied")?,
            cultural_transmissions_received: u64_field(v, "cultural_transmissions_received")?,
        };
        state.validate()?;
        Ok(state)
    }
}

/// Timescale (c) metadata: Long-term lineage identity & ancestry chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LineageIdentity {
    pub lineage_id: String,
    pub name: String,
    pub founder_seed: u64,
    pub ensemble_style: EnsembleStyle,
    pub environment: EnvironmentProfile,
    pub sample_rate: u32,
    pub generation: u32,
    pub parent_lineage_id: Option<String>,
    pub parent_checkpoint_digest: Option<String>,
    pub ember_checkpoint_digest: String,
    pub checkpoint_digest: String,
    pub performances_committed: u64,
    pub total_beats_experienced: u64,
    /// Strictly bounded ring of recent performance IDs (`<= MAX_RECENT_PERFORMANCE_IDS`).
    pub recent_performance_ids: Vec<String>,
}

impl LineageIdentity {
    fn push_recent_performance_id(&mut self, id: String) {
        if self.recent_performance_ids.len() >= MAX_RECENT_PERFORMANCE_IDS {
            let overflow = self.recent_performance_ids.len() + 1 - MAX_RECENT_PERFORMANCE_IDS;
            self.recent_performance_ids.drain(0..overflow);
        }
        self.recent_performance_ids.push(id);
    }

    pub fn validate(&self) -> Result<()> {
        require(!self.lineage_id.is_empty(), "lineage_id must not be empty")?;
        require(!self.name.is_empty(), "lineage name must not be empty")?;
        check_rate(self.sample_rate)?;
        require(
            self.recent_performance_ids.len() <= MAX_RECENT_PERFORMANCE_IDS,
            format!(
                "recent_performance_ids len {} exceeds {MAX_RECENT_PERFORMANCE_IDS}",
                self.recent_performance_ids.len()
            ),
        )?;
        Ok(())
    }
}

// ============================================================================
// Chronicle (Append-Only Idempotent Event Ledger)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChronicleEventKind {
    Performance,
    CulturalTransmission,
    Branched,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChronicleEntry {
    pub event_id: String,
    pub kind: ChronicleEventKind,
    pub lineage_id: String,
    pub environment: EnvironmentProfile,
    pub seed: u64,
    pub bars: u32,
    pub plasticity_mode: PlasticityMode,
    pub carry_policy: CarryPolicy,
    pub meso_updated: bool,
    pub lead_handoffs: usize,
    pub motif_thefts: usize,
    pub chamber_adoptions: usize,
    pub affinity_founder_l2_rel: f64,
    pub trait_founder_l2_rel: f64,
    pub ember_founder_l2_distance: f64,
    pub ember_operator_delta_k: f64,
    pub max_lexicon_len: usize,
    pub pre_checkpoint_digest: String,
    pub post_checkpoint_digest: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChronicleVerification {
    pub entry_count: usize,
    pub unique_event_ids: usize,
    pub chain_intact: bool,
    pub matches_checkpoint: bool,
    pub final_digest: String,
}

/// Read all entries from `<dir>/chronicle.jsonl` (returns empty Vec if file does not exist yet).
pub fn read_chronicle(dir: &Path) -> Result<Vec<ChronicleEntry>> {
    let path = dir.join("chronicle.jsonl");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path)?;
    let mut entries = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let entry: ChronicleEntry = serde_json::from_str(trimmed)
            .map_err(|e| format!("chronicle.jsonl line {} parse error: {e}", idx + 1))?;
        entries.push(entry);
    }
    Ok(entries)
}

fn append_chronicle_entry(dir: &Path, entry: &ChronicleEntry) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("chronicle.jsonl"))?;
    writeln!(f, "{}", serde_json::to_string(entry)?)?;
    f.sync_all()?;
    Ok(())
}

/// Independently verify chronicle idempotency (zero duplicate event IDs), hash-chain continuity,
/// and exact agreement with the persisted `civilization.json` checkpoint.
pub fn verify_chronicle(dir: &Path) -> Result<ChronicleVerification> {
    let civ = Civilization::open(dir)?;
    let entries = read_chronicle(dir)?;
    let mut seen = BTreeSet::new();
    let mut chain_intact = true;

    for (idx, entry) in entries.iter().enumerate() {
        require(
            seen.insert(entry.event_id.clone()),
            format!("duplicate chronicle event_id '{}'", entry.event_id),
        )?;
        if idx > 0 && entries[idx - 1].post_checkpoint_digest != entry.pre_checkpoint_digest {
            chain_intact = false;
        }
    }

    let final_digest = entries
        .last()
        .map(|e| e.post_checkpoint_digest.clone())
        .unwrap_or_else(|| civ.lineage.checkpoint_digest.clone());
    let matches_checkpoint = final_digest == civ.lineage.checkpoint_digest;

    Ok(ChronicleVerification {
        entry_count: entries.len(),
        unique_event_ids: seen.len(),
        chain_intact,
        matches_checkpoint,
        final_digest,
    })
}

// ============================================================================
// Performance Request & Outcome
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PerformanceRequest {
    pub performance_id: String,
    pub seed: u64,
    pub bars: u32,
    pub plasticity_mode: PlasticityMode,
    pub carry_policy: CarryPolicy,
    pub virtual_gap_seconds: f64,
    pub update_meso_memory: bool,
    pub write_stems: bool,
    pub ecology_window_seconds: f64,
    pub write_ember_wav: bool,
}

impl PerformanceRequest {
    pub fn standard(performance_id: impl Into<String>, seed: u64, bars: u32) -> Self {
        Self {
            performance_id: performance_id.into(),
            seed,
            bars,
            plasticity_mode: PlasticityMode::Weights,
            carry_policy: CarryPolicy::ReservoirOnly,
            virtual_gap_seconds: 1.0,
            update_meso_memory: true,
            write_stems: false,
            ecology_window_seconds: DEFAULT_ECOLOGY_WINDOW_SECONDS,
            write_ember_wav: false,
        }
    }

    pub fn zero_memory_control(performance_id: impl Into<String>, seed: u64, bars: u32) -> Self {
        Self {
            performance_id: performance_id.into(),
            seed,
            bars,
            plasticity_mode: PlasticityMode::Off,
            carry_policy: CarryPolicy::Reset,
            virtual_gap_seconds: 0.0,
            update_meso_memory: false,
            write_stems: false,
            ecology_window_seconds: DEFAULT_ECOLOGY_WINDOW_SECONDS,
            write_ember_wav: false,
        }
    }

    pub fn validate(&self) -> Result<()> {
        require(
            !self.performance_id.trim().is_empty(),
            "performance_id must not be empty",
        )?;
        require(
            (16..=64).contains(&self.bars),
            format!("performance bars {} must be in 16..=64", self.bars),
        )?;
        require(
            self.virtual_gap_seconds.is_finite() && self.virtual_gap_seconds >= 0.0,
            "virtual_gap_seconds must be finite >= 0",
        )?;
        require(
            self.ecology_window_seconds.is_finite()
                && (0.5..=30.0).contains(&self.ecology_window_seconds),
            "ecology_window_seconds must be finite in [0.5, 30.0]",
        )?;
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PerformanceOutcome {
    pub chronicle_entry: ChronicleEntry,
    pub effective_options: CrosstalkOptions,
    pub trace: CrosstalkTrace,
    pub audio_stats: AudioStats,
    pub ember_report: PerformanceReport,
    pub bundle_dir: String,
}

// ============================================================================
// Persistent Musical Civilization
// ============================================================================

#[derive(Clone, Debug)]
pub struct Civilization {
    pub schema_version: u32,
    pub lineage: LineageIdentity,
    pub fast: FastPerformanceState,
    pub meso: MesoMemoryState,
    pub ecology: EmberEcology,
}

impl Civilization {
    /// Create a brand-new founder Civilization persisted atomically under `dir`, linked to a
    /// calibrated `EmberEcology` under `<dir>/ember`.
    pub fn create_founder(
        dir: &Path,
        name: impl Into<String>,
        ensemble_style: EnsembleStyle,
        environment: EnvironmentProfile,
        sample_rate: u32,
        founder_seed: u64,
    ) -> Result<Self> {
        check_rate(sample_rate)?;
        let name = name.into();
        require(
            !name.trim().is_empty(),
            "civilization name must not be empty",
        )?;

        fs::create_dir_all(dir)?;
        let ember_dir = dir.join("ember");
        let founder_genome = environment.build_founder_genome(ensemble_style)?;
        let ember_seed = derive(founder_seed, &[0x4349_5645_4d42_4552]);
        let ecology = EmberEcology::create(
            &ember_dir,
            format!("{}-ember", sanitize_id(&name)),
            founder_genome,
            sample_rate,
            ember_seed,
        )?;

        let meso = MesoMemoryState::founder(ensemble_style, environment, founder_seed)?;
        let fast = FastPerformanceState::fresh(environment.acoustics().default_carry_policy);
        let short_tag = sha256_hex(
            format!("{name}:{founder_seed}:{ensemble_style:?}:{environment:?}").as_bytes(),
        );
        let lineage_id = format!("{}-g0-{}", sanitize_id(&name), &short_tag[..8]);

        let lineage = LineageIdentity {
            lineage_id,
            name,
            founder_seed,
            ensemble_style,
            environment,
            sample_rate,
            generation: 0,
            parent_lineage_id: None,
            parent_checkpoint_digest: None,
            ember_checkpoint_digest: ecology.identity.checkpoint_digest.clone(),
            checkpoint_digest: String::new(),
            performances_committed: 0,
            total_beats_experienced: 0,
            recent_performance_ids: Vec::new(),
        };

        let mut civ = Self {
            schema_version: CIVILIZATION_SCHEMA_VERSION,
            lineage,
            fast,
            meso,
            ecology,
        };
        civ.meso.enforce_bounds();
        civ.lineage.checkpoint_digest = civ.compute_digest();
        civ.validate()?;
        civ.save_atomic(dir)?;
        Ok(civ)
    }

    /// Exact IEEE-754 bit-preserving JSON snapshot of all Civilization state.
    pub fn snapshot_bits(&self) -> Value {
        json!({
            "schema_version": self.schema_version,
            "lineage": self.lineage,
            "fast": self.fast.snapshot_bits(),
            "meso": self.meso.snapshot_bits(),
            "ember_checkpoint_digest": self.ecology.identity.checkpoint_digest,
        })
    }

    /// Deterministic SHA-256 checkpoint digest over canonical bit-exact state and linked ecology.
    pub fn compute_digest(&self) -> String {
        let payload = json!({
            "schema_version": self.schema_version,
            "lineage_id": self.lineage.lineage_id,
            "name": self.lineage.name,
            "founder_seed": self.lineage.founder_seed,
            "ensemble_style": self.lineage.ensemble_style,
            "environment": self.lineage.environment,
            "sample_rate": self.lineage.sample_rate,
            "generation": self.lineage.generation,
            "parent_lineage_id": self.lineage.parent_lineage_id,
            "parent_checkpoint_digest": self.lineage.parent_checkpoint_digest,
            "performances_committed": self.lineage.performances_committed,
            "total_beats_experienced": self.lineage.total_beats_experienced,
            "recent_performance_ids": self.lineage.recent_performance_ids,
            "ember_checkpoint_digest": self.ecology.identity.checkpoint_digest,
            "fast": self.fast.snapshot_bits(),
            "meso": self.meso.snapshot_bits(),
        });
        let bytes = serde_json::to_vec(&payload).unwrap_or_default();
        sha256_hex(&bytes)
    }

    /// Crash-safe atomic save of `civilization.json` and linked `ember/ecology.json`.
    pub fn save_atomic(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir)?;
        self.ecology.save_atomic(&dir.join("ember"))?;
        write_json_atomic(&dir.join("civilization.json"), &self.snapshot_bits())?;
        Ok(())
    }

    /// Load and cryptographically verify a persisted Civilization and its linked `EmberEcology`.
    pub fn open(dir: &Path) -> Result<Self> {
        let bytes = fs::read(dir.join("civilization.json"))?;
        let v: Value = serde_json::from_slice(&bytes)?;
        let schema_version = u64_field(&v, "schema_version")? as u32;
        require(
            schema_version == CIVILIZATION_SCHEMA_VERSION,
            format!("unsupported civilization schema_version {schema_version}"),
        )?;
        let lineage: LineageIdentity =
            serde_json::from_value(v.get("lineage").cloned().ok_or("missing lineage")?)?;
        let fast = FastPerformanceState::restore_bits(v.get("fast").ok_or("missing fast")?)?;
        let meso = MesoMemoryState::restore_bits(v.get("meso").ok_or("missing meso")?)?;
        let ecology = EmberEcology::open(&dir.join("ember"))?;

        let stored_ember = v
            .get("ember_checkpoint_digest")
            .and_then(|x| x.as_str())
            .ok_or("missing ember_checkpoint_digest")?;
        require(
            stored_ember == ecology.identity.checkpoint_digest
                && lineage.ember_checkpoint_digest == ecology.identity.checkpoint_digest,
            format!(
                "linked EmberEcology checkpoint digest mismatch: civ={stored_ember}, ember={}",
                ecology.identity.checkpoint_digest
            ),
        )?;

        let civ = Self {
            schema_version,
            lineage,
            fast,
            meso,
            ecology,
        };
        let actual_digest = civ.compute_digest();
        require(
            actual_digest == civ.lineage.checkpoint_digest,
            format!(
                "civilization checkpoint digest mismatch: expected {}, got {}",
                civ.lineage.checkpoint_digest, actual_digest
            ),
        )?;
        civ.validate()?;
        Ok(civ)
    }

    /// Branch a persisted civilization into a new descendant lineage placed in `new_environment`,
    /// preserving full ancestry, linked `EmberEcology` state, and a continuous `chronicle.jsonl`.
    pub fn branch(
        src_dir: &Path,
        dst_dir: &Path,
        new_name: impl Into<String>,
        new_environment: EnvironmentProfile,
    ) -> Result<Self> {
        let new_name = new_name.into();
        require(!new_name.trim().is_empty(), "branch name must not be empty")?;
        let mut civ = Self::open(src_dir)?;
        fs::create_dir_all(dst_dir)?;

        let pre_digest = civ.lineage.checkpoint_digest.clone();
        let parent_id = civ.lineage.lineage_id.clone();

        let branched_eco = EmberEcology::branch(
            &src_dir.join("ember"),
            &dst_dir.join("ember"),
            Some(format!("{}-ember", sanitize_id(&new_name))),
        )?;
        civ.ecology = branched_eco;
        civ.lineage.generation = civ.lineage.generation.saturating_add(1);
        civ.lineage.parent_lineage_id = Some(parent_id.clone());
        civ.lineage.parent_checkpoint_digest = Some(pre_digest.clone());
        civ.lineage.name = new_name.clone();
        civ.lineage.environment = new_environment;
        civ.lineage.ember_checkpoint_digest = civ.ecology.identity.checkpoint_digest.clone();
        let branch_tag = sha256_hex(
            format!(
                "{parent_id}:{pre_digest}:{new_name}:{new_environment:?}:{}",
                civ.lineage.generation
            )
            .as_bytes(),
        );
        civ.lineage.lineage_id = format!(
            "{}-g{}-{}",
            sanitize_id(&new_name),
            civ.lineage.generation,
            &branch_tag[..8]
        );
        civ.fast.carry_policy = new_environment.acoustics().default_carry_policy;
        civ.lineage.checkpoint_digest = civ.compute_digest();
        civ.validate()?;
        civ.save_atomic(dst_dir)?;

        let src_chronicle = src_dir.join("chronicle.jsonl");
        let dst_chronicle = dst_dir.join("chronicle.jsonl");
        if src_chronicle.exists() {
            fs::copy(&src_chronicle, &dst_chronicle)?;
        }
        let branch_entry = ChronicleEntry {
            event_id: format!("branch-{}-{}", sanitize_id(&new_name), &branch_tag[..12]),
            kind: ChronicleEventKind::Branched,
            lineage_id: civ.lineage.lineage_id.clone(),
            environment: new_environment,
            seed: civ.lineage.founder_seed,
            bars: 0,
            plasticity_mode: PlasticityMode::Off,
            carry_policy: civ.fast.carry_policy,
            meso_updated: false,
            lead_handoffs: 0,
            motif_thefts: 0,
            chamber_adoptions: 0,
            affinity_founder_l2_rel: civ.affinity_founder_l2_rel(),
            trait_founder_l2_rel: civ.trait_founder_l2_rel(),
            ember_founder_l2_distance: civ.ecology.founder_l2_distance(),
            ember_operator_delta_k: 0.0,
            max_lexicon_len: civ.max_lexicon_len(),
            pre_checkpoint_digest: pre_digest,
            post_checkpoint_digest: civ.lineage.checkpoint_digest.clone(),
            note: format!("branched from {parent_id} into {new_environment:?}"),
        };
        append_chronicle_entry(dst_dir, &branch_entry)?;
        Ok(civ)
    }

    pub fn validate(&self) -> Result<()> {
        require(
            self.schema_version == CIVILIZATION_SCHEMA_VERSION,
            "invalid civilization schema_version",
        )?;
        self.lineage.validate()?;
        self.fast.validate()?;
        self.meso.validate()?;
        Ok(())
    }

    pub fn reset_fast_state(&mut self) {
        self.fast.reset();
    }

    pub fn affinity_founder_l2_rel(&self) -> f64 {
        self.meso.affinity_founder_l2_rel()
    }

    pub fn trait_founder_l2_rel(&self) -> f64 {
        self.meso.trait_founder_l2_rel()
    }

    pub fn max_lexicon_len(&self) -> usize {
        self.meso
            .musicians
            .iter()
            .map(|m| m.lexicon.entries.len())
            .max()
            .unwrap_or(0)
    }

    /// Synthesize validated `CrosstalkOptions` steered genuinely by all three timescales:
    /// long-term `EnvironmentProfile` + linked `EmberEcology` acoustic state, meso musician
    /// traits / `AffinityMatrix` / `MotifLexicon` heritage, and fast `CarryPolicy` state.
    pub fn compose_crosstalk_options(&self, req: &PerformanceRequest) -> Result<CrosstalkOptions> {
        req.validate()?;
        let ac = self.lineage.environment.acoustics();

        // 1. Meso trait deltas relative to founder anchor
        let mut reg_delta = 0.0_f64;
        let mut dens_delta = 0.0_f64;
        let mut list_delta = 0.0_f64;
        let mut adv_delta = 0.0_f64;
        let mut spec_delta = 0.0_f64;
        let mut nov_delta = 0.0_f64;
        let mut lex_chroma = 0.0_f64;
        let mut lex_chamber = 0.0_f64;
        let mut lex_fill = 0.0_f64;

        for i in 0..ACTIVE_MUSICIANS {
            let m = &self.meso.musicians[i];
            let f = &self.meso.founder_musicians[i];
            reg_delta += m.register_pref - f.register_pref;
            dens_delta += m.density_pref - f.density_pref;
            list_delta += m.listening_pref - f.listening_pref;
            adv_delta += m.adventure_pref - f.adventure_pref;
            spec_delta += m.specialization_score - f.specialization_score;
            nov_delta += m.novelty_setpoint - f.novelty_setpoint;
            lex_chroma += m.lexicon.chromaticity();
            lex_chamber += m.lexicon.chamber_linked_fraction();
            lex_fill += m.lexicon.entries.len() as f64 / m.lexicon.capacity.max(1) as f64;
        }
        let inv_m = 1.0 / (ACTIVE_MUSICIANS as f64);
        reg_delta *= inv_m;
        dens_delta *= inv_m;
        list_delta *= inv_m;
        adv_delta *= inv_m;
        spec_delta *= inv_m;
        nov_delta *= inv_m;
        lex_chroma *= inv_m;
        lex_chamber *= inv_m;
        lex_fill *= inv_m;

        // 2. Learned 5x5 AffinityMatrix relational deltas from founder
        let fluency_delta = AffinityMatrix::mean_off_diagonal(&self.meso.affinity.handoff_fluency)
            - AffinityMatrix::mean_off_diagonal(&self.meso.founder_affinity.handoff_fluency);
        let theft_delta = AffinityMatrix::mean_off_diagonal(&self.meso.affinity.theft_reciprocity)
            - AffinityMatrix::mean_off_diagonal(&self.meso.founder_affinity.theft_reciprocity);
        let defer_delta =
            AffinityMatrix::mean_off_diagonal(&self.meso.affinity.spotlight_deference)
                - AffinityMatrix::mean_off_diagonal(
                    &self.meso.founder_affinity.spotlight_deference,
                );

        // 3. Long-term EmberEcology structural resonance displacement (strictly bounded)
        let ember_l2 = self.ecology.founder_l2_distance();
        let ember_shift = (ember_l2 * 0.45).clamp(0.0, 0.25);

        // 4. Fast performance carryover (STRICTLY zero under CarryPolicy::Reset or before first performance!)
        let (fast_tension_shift, fast_space_shift) = match req.carry_policy {
            CarryPolicy::Reset => (0.0, 0.0),
            CarryPolicy::ReservoirOnly | CarryPolicy::Continuous => {
                if !self.fast.has_prior_performance {
                    (0.0, 0.0)
                } else {
                    let decay = (-0.28 * req.virtual_gap_seconds).exp();
                    let scale = if req.carry_policy == CarryPolicy::ReservoirOnly {
                        0.55 * decay
                    } else {
                        decay
                    };
                    let t_bias =
                        ((self.fast.residual_tension - 0.45) * 0.14 * scale).clamp(-0.08, 0.08);
                    let e_norm = (self.fast.carryover_reservoir_energy / 4.0).clamp(0.0, 1.0);
                    let s_bias = (e_norm * 0.08 * scale).clamp(0.0, 0.08);
                    (t_bias, s_bias)
                }
            }
        };

        let competition =
            (ac.competition_bias + 0.48 * theft_delta - 0.42 * defer_delta - 0.22 * fluency_delta
                + 0.35 * spec_delta
                + 0.08 * lex_fill
                + fast_tension_shift)
                .clamp(0.10, 0.98) as f32;

        let listen_coupling = (0.76 + 0.85 * list_delta + 0.32 * fluency_delta + 0.10 * ember_shift)
            .clamp(0.25, 0.98) as f32;

        let weirdness = (ac.weirdness_bias
            + 0.90 * adv_delta
            + 0.16 * lex_chroma
            + 0.22 * ember_shift
            + 0.18 * nov_delta)
            .clamp(0.08, 0.96) as f32;

        let density = (ac.density_bias + 0.90 * dens_delta + 0.06 * lex_fill - 0.20 * defer_delta
            + fast_tension_shift * 0.5)
            .clamp(0.18, 0.95) as f32;

        let space = (ac.space_bias + 0.25 * defer_delta + 0.18 * ember_shift + fast_space_shift)
            .clamp(0.15, 0.98) as f32;

        let chamber =
            (ac.chamber_bias + 0.24 * ember_shift + 0.14 * lex_chamber + fast_space_shift * 0.6)
                .clamp(0.10, 0.96) as f32;

        let scatter = (ac.scatter_bias + 0.40 * nov_delta + 0.18 * ember_shift + 0.08 * lex_chroma)
            .clamp(0.12, 0.95) as f32;

        let desk =
            (ac.desk_bias + 0.18 * defer_delta - 0.12 * theft_delta).clamp(0.30, 0.95) as f32;

        let base_root = i32::from(style_base_root(self.lineage.ensemble_style));
        let reg_semi = (reg_delta * 16.0).round().clamp(-4.0, 4.0) as i32;
        let root = (base_root + ac.root_shift_semitones + reg_semi).clamp(36, 72) as u8;

        let opts = CrosstalkOptions {
            seed: req.seed,
            bars: req.bars,
            root: Some(root),
            ensemble: self.lineage.ensemble_style,
            competition,
            listen_coupling,
            weirdness,
            density,
            space,
            desk,
            scatter,
            chamber,
            binaural: true,
            rate: self.lineage.sample_rate,
            write_stems: req.write_stems,
        };
        opts.validate()?;
        Ok(opts)
    }

    /// Derive the matching validated `BandConfig` from this Civilization's learned priors.
    pub fn compose_band_config(&self, req: &PerformanceRequest) -> Result<BandConfig> {
        let opts = self.compose_crosstalk_options(req)?;
        let cfg = BandConfig {
            seed: opts.seed,
            bars: opts.bars,
            root_midi: opts.root.unwrap_or_else(|| style_base_root(opts.ensemble)),
            style: opts.ensemble,
            competition: opts.competition,
            listen_coupling: opts.listen_coupling,
            weirdness: opts.weirdness,
            density: opts.density,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn has_committed_performance(
        &self,
        persist_dir: Option<&Path>,
        performance_id: &str,
    ) -> Result<bool> {
        if self
            .lineage
            .recent_performance_ids
            .iter()
            .any(|id| id == performance_id)
        {
            return Ok(true);
        }
        if let Some(dir) = persist_dir {
            for entry in read_chronicle(dir)? {
                if entry.event_id == performance_id {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Execute a full coupled Crosstalk + EmberEcology performance:
    /// 1. Steer `CrosstalkOptions` from fast/meso/long-term civilization state.
    /// 2. Run real `crosstalk::generate_bundle` producing `score.json`, `raw.wav`, `master.wav`,
    ///    and `CrosstalkTrace`.
    /// 3. Extract a deterministic active stereo `ExcitationBus` directly from the rendered
    ///    `master.wav` and perform it through the linked `EmberEcology` under `req.plasticity_mode`
    ///    and `req.carry_policy`.
    /// 4. Consolidate real empirical motifs, traits, 5x5 signed affinities, and tradition metrics
    ///    into meso memory (when `req.update_meso_memory == true`) while enforcing strict bounds.
    /// 5. Atomically persist `civilization.json` + `ember/ecology.json` and append to
    ///    `chronicle.jsonl` (with strict idempotency guard against duplicate `performance_id`).
    pub fn perform(
        &mut self,
        persist_dir: Option<&Path>,
        req: &PerformanceRequest,
    ) -> Result<PerformanceOutcome> {
        self.perform_with_band(persist_dir, req, &crosstalk::BandFeatures::default(), false)
    }

    /// Read the pre-performance lexicon only. Consolidation still happens after rendering.
    pub fn perform_with_band(
        &mut self,
        persist_dir: Option<&Path>,
        req: &PerformanceRequest,
        features: &crosstalk::BandFeatures,
        recall: bool,
    ) -> Result<PerformanceOutcome> {
        req.validate()?;
        features.validate()?;
        if persist_dir.is_some() {
            require(
                !self.has_committed_performance(persist_dir, &req.performance_id)?,
                format!(
                    "performance_id '{}' already committed (idempotency guard prevents double-learning)",
                    req.performance_id
                ),
            )?;
        }

        let pre_digest = self.lineage.checkpoint_digest.clone();
        // Compute steered options BEFORE mutating fast state so a fresh founder never injects
        // phantom carryover on performance #1 and fallible I/O cannot dirty self.fast.
        let effective_opts = self.compose_crosstalk_options(req)?;

        // Prepare fresh directory for real Crosstalk bundle output
        let bundle_dir = match persist_dir {
            Some(dir) => dir
                .join("performances")
                .join(sanitize_id(&req.performance_id)),
            None => std::env::temp_dir().join(format!(
                "bangerlab-civ-ephemeral-{}-{}-{}",
                sanitize_id(&self.lineage.lineage_id),
                sanitize_id(&req.performance_id),
                req.seed
            )),
        };
        if bundle_dir.exists() {
            fs::remove_dir_all(&bundle_dir)?;
        }

        // 1. Real Crosstalk beat-by-beat audio-to-score synthesis
        let trace = crosstalk::generate_with_band(
            &effective_opts,
            &bundle_dir,
            features,
            recall.then_some(&*self),
        )?;
        let score: Score = load_json(&bundle_dir.join("score.json"))?;
        let master_wav = bundle_dir.join("master.wav");
        let audio_stats = analysis::wav(&master_wav)?;

        // 2. Build real ExcitationBus from Crosstalk master.wav and couple into EmberEcology
        let bus = excitation_bus_from_wav(
            &master_wav,
            self.lineage.sample_rate,
            req.ecology_window_seconds,
            0.14,
        )?;
        let ember_dir = persist_dir.map(|d| d.join("ember"));
        let ember_wav = req
            .write_ember_wav
            .then(|| bundle_dir.join("ember_resonance.wav"));
        let (ember_report, _, _, _, _, _) = self.ecology.perform_bus(
            ember_dir.as_deref(),
            &req.performance_id,
            &format!("crosstalk:{:?}", self.lineage.environment),
            &bus,
            req.plasticity_mode,
            req.carry_policy,
            req.virtual_gap_seconds,
            ember_wav.as_deref(),
        )?;

        // 3. Update fast transient state (explicitly decoupled from meso & long-term!)
        if let Some(last_beat) = trace.beats.last() {
            self.fast.residual_tension = clean_zero(f64::from(last_beat.tension).clamp(0.0, 1.0));
            self.fast.residual_fatigue = clean_zero(f64::from(last_beat.fatigue).clamp(0.0, 1.0));
            self.fast.residual_openness = clean_zero(f64::from(last_beat.openness).clamp(0.0, 1.0));
            self.fast.residual_flux = clean_zero(f64::from(last_beat.flux).max(0.0));
            self.fast.last_lead_owner = last_beat.lead_owner;
            self.fast.last_regime = last_beat.regime;
        }
        let thermal_sum: f64 = self
            .ecology
            .thermal
            .reservoir_energies
            .iter()
            .map(|&e| e.max(0.0))
            .sum();
        self.fast.carryover_reservoir_energy = if req.carry_policy == CarryPolicy::Reset {
            0.0
        } else {
            clean_zero(thermal_sum)
        };
        if req.carry_policy == CarryPolicy::Reset {
            self.fast.reset();
        } else {
            self.fast.has_prior_performance = true;
        }
        self.fast.carry_policy = req.carry_policy;
        self.fast.virtual_gap_seconds = req.virtual_gap_seconds;

        // 4. Consolidate empirical performance observations into meso memory (skipped for zero-memory controls)
        if req.update_meso_memory {
            self.consolidate_observation(
                &trace,
                Some(&score),
                Some(&audio_stats),
                Some(&ember_report),
                &req.performance_id,
            )?;
        }

        // 5. Update lineage counters, checkpoint digest, atomic persistence, and chronicle ledger
        self.lineage.ember_checkpoint_digest = self.ecology.identity.checkpoint_digest.clone();
        if persist_dir.is_some() {
            self.lineage.performances_committed =
                self.lineage.performances_committed.saturating_add(1);
            self.lineage.total_beats_experienced = self
                .lineage
                .total_beats_experienced
                .saturating_add(trace.beats.len() as u64);
            self.lineage
                .push_recent_performance_id(req.performance_id.clone());
            self.lineage.parent_checkpoint_digest = Some(pre_digest.clone());
        }
        self.lineage.checkpoint_digest = self.compute_digest();
        self.validate()?;

        let chronicle_entry = ChronicleEntry {
            event_id: req.performance_id.clone(),
            kind: ChronicleEventKind::Performance,
            lineage_id: self.lineage.lineage_id.clone(),
            environment: self.lineage.environment,
            seed: req.seed,
            bars: req.bars,
            plasticity_mode: req.plasticity_mode,
            carry_policy: req.carry_policy,
            meso_updated: req.update_meso_memory,
            lead_handoffs: trace.summary.lead_handoffs,
            motif_thefts: trace.summary.motif_thefts,
            chamber_adoptions: trace.summary.chamber_adoptions,
            affinity_founder_l2_rel: self.affinity_founder_l2_rel(),
            trait_founder_l2_rel: self.trait_founder_l2_rel(),
            ember_founder_l2_distance: self.ecology.founder_l2_distance(),
            ember_operator_delta_k: ember_report.ledger_entry.effective_operator_delta_k,
            max_lexicon_len: self.max_lexicon_len(),
            pre_checkpoint_digest: pre_digest,
            post_checkpoint_digest: self.lineage.checkpoint_digest.clone(),
            note: format!(
                "crosstalk+ember env={:?} root={} comp={:.3} weird={:.3} dens={:.3}",
                self.lineage.environment,
                effective_opts.root.unwrap_or(50),
                effective_opts.competition,
                effective_opts.weirdness,
                effective_opts.density
            ),
        };

        if let Some(dir) = persist_dir {
            self.save_atomic(dir)?;
            append_chronicle_entry(dir, &chronicle_entry)?;
        }

        Ok(PerformanceOutcome {
            chronicle_entry,
            effective_options: effective_opts,
            trace,
            audio_stats,
            ember_report,
            bundle_dir: bundle_dir.display().to_string(),
        })
    }

    /// Idempotent performance execution: if `req.performance_id` is already recorded in
    /// `chronicle.jsonl`, returns the previously committed `ChronicleEntry` with ZERO state
    /// mutation and ZERO duplicate chronicle writes; otherwise performs and commits atomically.
    pub fn perform_idempotent(
        &mut self,
        persist_dir: &Path,
        req: &PerformanceRequest,
    ) -> Result<ChronicleEntry> {
        self.perform_idempotent_with_band(
            persist_dir,
            req,
            &crosstalk::BandFeatures::default(),
            false,
        )
    }

    /// Reusing an event ID returns its original result even with different controls.
    pub fn perform_idempotent_with_band(
        &mut self,
        persist_dir: &Path,
        req: &PerformanceRequest,
        features: &crosstalk::BandFeatures,
        recall: bool,
    ) -> Result<ChronicleEntry> {
        req.validate()?;
        features.validate()?;
        for entry in read_chronicle(persist_dir)? {
            if entry.event_id == req.performance_id {
                return Ok(entry);
            }
        }
        let outcome = self.perform_with_band(Some(persist_dir), req, features, recall)?;
        Ok(outcome.chronicle_entry)
    }

    /// Consolidate a performance observation (`CrosstalkTrace` + optional `Score`, `AudioStats`,
    /// `EmberEcology` `PerformanceReport`) into meso memory while strictly enforcing bounded
    /// lexicons (`<= 16`) and founder-anchored L2 projection (`<= max_founder_l2_rel`).
    pub fn consolidate_observation(
        &mut self,
        trace: &CrosstalkTrace,
        score: Option<&Score>,
        audio_stats: Option<&AudioStats>,
        ember_report: Option<&PerformanceReport>,
        _performance_id: &str,
    ) -> Result<()> {
        let total_beats = trace.beats.len().max(1) as f64;
        let cfg = self.meso.plasticity.clone();

        // 1. Empirical per-musician & pairwise statistics from real BeatTrace + DeskReport + thefts
        let mut lead_beats = [0.0_f64; ACTIVE_MUSICIANS];
        let mut dom_audio_beats = [0.0_f64; ACTIVE_MUSICIANS];
        let mut tension_sum = [0.0_f64; ACTIVE_MUSICIANS];
        let mut openness_sum = [0.0_f64; ACTIVE_MUSICIANS];
        let mut flux_sum = [0.0_f64; ACTIVE_MUSICIANS];
        let mut transform_counts = [[0.0_f64; NUM_TRANSFORMS]; ACTIVE_MUSICIANS];
        let mut regime_counts = [0.0_f64; NUM_REGIMES];
        let mut global_tx_counts = [0.0_f64; NUM_TRANSFORMS];

        let mut handoff_obs = [[0.0_f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS];
        let mut handoff_n = [[0.0_f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS];
        let mut theft_count = [[0.0_f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS];
        let mut theft_tension = [[0.0_f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS];
        let mut defer_obs = [[0.0_f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS];
        let mut defer_n = [[0.0_f64; ACTIVE_MUSICIANS]; ACTIVE_MUSICIANS];

        let mut prev_lead: Option<MusicianId> = None;
        for beat in &trace.beats {
            regime_counts[regime_index(beat.regime)] += 1.0;

            let li = beat.lead_owner.index();
            let di = beat.dominant_audio_musician.index();
            if li < ACTIVE_MUSICIANS {
                lead_beats[li] += 1.0;
                tension_sum[li] += f64::from(beat.tension);
                openness_sum[li] += f64::from(beat.openness);
                flux_sum[li] += f64::from(beat.flux);

                // Spotlight deference: when `li` owns the lead, non-lead musicians who leave
                // acoustic space earn positive deference; competing for audio dominance lowers it.
                for other in 0..ACTIVE_MUSICIANS {
                    if other == li {
                        continue;
                    }
                    let yielded = if di == other {
                        -0.45
                    } else {
                        0.25 + 0.55 * f64::from(beat.openness)
                    };
                    defer_obs[other][li] += yielded;
                    defer_n[other][li] += 1.0;
                }
            }
            if di < ACTIVE_MUSICIANS {
                dom_audio_beats[di] += 1.0;
            }
            if beat.handoff {
                if let Some(prev) = prev_lead {
                    let pi = prev.index();
                    if pi < ACTIVE_MUSICIANS && li < ACTIVE_MUSICIANS && pi != li {
                        let fluency = (0.35 + 0.65 * f64::from(beat.openness)
                            - 0.35 * f64::from(beat.fatigue))
                        .clamp(-1.0, 1.0);
                        handoff_obs[pi][li] += fluency;
                        handoff_n[pi][li] += 1.0;
                    }
                }
            }
            prev_lead = Some(beat.lead_owner);
        }

        for theft in &trace.summary.thefts {
            let fi = theft.from.index();
            let ti = theft.to.index();
            let txi = transform_index(theft.transform);
            global_tx_counts[txi] += 1.0;
            if ti < ACTIVE_MUSICIANS {
                transform_counts[ti][txi] += 1.0;
            }
            if fi < ACTIVE_MUSICIANS && ti < ACTIVE_MUSICIANS && fi != ti {
                theft_count[ti][fi] += 1.0;
                let beat_t = trace
                    .beats
                    .get(theft.beat as usize)
                    .map(|b| f64::from(b.tension))
                    .unwrap_or(0.5);
                theft_tension[ti][fi] += beat_t;
            }
        }

        // Per-musician desk RMS & carve telemetry from real DeskReport
        let mut mus_rms = [0.0_f64; ACTIVE_MUSICIANS];
        let mut mus_carve = [0.0_f64; ACTIVE_MUSICIANS];
        let mut mus_tracks = [0.0_f64; ACTIVE_MUSICIANS];
        for tr in &trace.desk.tracks {
            if let Some(bt) = BandTrack::ALL.iter().find(|b| b.name() == tr.name) {
                if let Some(mid) = bt.musician() {
                    let idx = mid.index();
                    if idx < ACTIVE_MUSICIANS {
                        mus_rms[idx] += f64::from(tr.output_rms.max(0.0));
                        mus_carve[idx] += f64::from(tr.avg_carve_db.abs());
                        mus_tracks[idx] += 1.0;
                    }
                }
            }
        }
        let total_rms: f64 = mus_rms.iter().sum::<f64>().max(1e-6);

        // Optional note pitch & density statistics from real Score
        let mut mus_mean_midi = [None::<f64>; ACTIVE_MUSICIANS];
        let mut mus_note_rate = [None::<f64>; ACTIVE_MUSICIANS];
        if let Some(sc) = score {
            let mut sum_midi = [0.0_f64; ACTIVE_MUSICIANS];
            let mut cnt_notes = [0usize; ACTIVE_MUSICIANS];
            for track in &sc.tracks {
                if let Some(bt) = BandTrack::ALL.iter().find(|b| b.name() == track.name) {
                    if let Some(mid) = bt.musician() {
                        let idx = mid.index();
                        if idx < ACTIVE_MUSICIANS {
                            for n in &track.notes {
                                sum_midi[idx] += f64::from(n.pitch.midi);
                                cnt_notes[idx] += 1;
                            }
                        }
                    }
                }
            }
            for i in 0..ACTIVE_MUSICIANS {
                if cnt_notes[i] > 0 {
                    mus_mean_midi[i] = Some(sum_midi[i] / cnt_notes[i] as f64);
                    mus_note_rate[i] = Some((cnt_notes[i] as f64 / total_beats).clamp(0.0, 6.0));
                }
            }
        }

        // 2. Age all personal lexicons, consolidate observed motifs & score contours
        let lineage_id = self.lineage.lineage_id.clone();
        for id in &mut self.meso.musicians {
            id.lexicon.age_and_decay(0.90);
            id.performances_seen = id.performances_seen.saturating_add(1);
        }

        for theft in &trace.summary.thefts {
            if theft.intervals.is_empty() {
                continue;
            }
            let ti = theft.to.index();
            let fi = theft.from.index();
            let chamber_hz = theft.chamber_hz.map(f64::from);
            if ti < ACTIVE_MUSICIANS {
                self.meso.musicians[ti]
                    .lexicon
                    .observe_or_consolidate(MotifEntry {
                        intervals: theft.intervals.clone(),
                        transform: theft.transform,
                        salience: if chamber_hz.is_some() { 0.86 } else { 0.74 },
                        age: 0,
                        reinforcements: 1,
                        lineage_birth_id: lineage_id.clone(),
                        origin_musician: theft.from,
                        transmitted_from: None,
                        chamber_hz,
                    });
            }
            if fi < ACTIVE_MUSICIANS {
                self.meso.musicians[fi]
                    .lexicon
                    .observe_or_consolidate(MotifEntry {
                        intervals: theft.intervals.clone(),
                        transform: MotifTransform::Echo,
                        salience: 0.60,
                        age: 0,
                        reinforcements: 1,
                        lineage_birth_id: lineage_id.clone(),
                        origin_musician: theft.from,
                        transmitted_from: None,
                        chamber_hz,
                    });
            }
        }

        // Extract per-musician empirical interval/rhythm contours directly from real Score
        // so all 5 musicians (including Floor & Pulse) accumulate genuine bounded lexicons!
        if let Some(sc) = score {
            let root = i16::from(sc.root_midi);
            let chamber_hint = trace
                .beats
                .iter()
                .filter_map(|b| b.chamber_hz.map(f64::from))
                .next();
            for m_idx in 0..ACTIVE_MUSICIANS {
                let mid = MusicianId::from_active_index(m_idx);
                let mut gathered: Vec<(u32, i16)> = Vec::new();
                for track in &sc.tracks {
                    if let Some(bt) = BandTrack::ALL.iter().find(|b| b.name() == track.name) {
                        if bt.musician() == Some(mid) {
                            for n in &track.notes {
                                gathered.push((n.tick, i16::from(n.pitch.midi) - root));
                            }
                        }
                    }
                }
                gathered.sort_by_key(|&(tick, iv)| (tick, iv));
                if gathered.len() >= 4 {
                    // Sample up to 2 distinct phrase windows from the score for this musician
                    let stride = (gathered.len() / 2).max(4);
                    for start in [0usize, stride.min(gathered.len().saturating_sub(4))] {
                        let end = (start + 5).min(gathered.len());
                        let slice = &gathered[start..end];
                        let ivs: Vec<i16> = if mid == MusicianId::Pulse {
                            // Quantized rhythmic inter-onset intervals in 16th-note units (240 ticks)
                            slice
                                .windows(2)
                                .map(|w| {
                                    let dt = w[1].0.saturating_sub(w[0].0);
                                    ((dt / 120).min(16)) as i16
                                })
                                .collect()
                        } else {
                            slice.iter().map(|&(_, iv)| iv.clamp(-24, 24)).collect()
                        };
                        if !ivs.is_empty() {
                            let tx = self.meso.musicians[m_idx].preferred_transform;
                            self.meso.musicians[m_idx]
                                .lexicon
                                .observe_or_consolidate(MotifEntry {
                                    intervals: ivs,
                                    transform: tx,
                                    salience: 0.54
                                        + 0.16 * (mus_rms[m_idx] / total_rms).clamp(0.0, 1.0),
                                    age: 0,
                                    reinforcements: 1,
                                    lineage_birth_id: lineage_id.clone(),
                                    origin_musician: mid,
                                    transmitted_from: None,
                                    chamber_hz: if m_idx < 3 { chamber_hint } else { None },
                                });
                        }
                    }
                }
            }
        }

        // 3. Homeostatic founder-anchored update of MusicianIdentity continuous traits
        let eta = cfg.eta;
        let mu = cfg.mu;
        let max_step = cfg.max_step_delta;
        let opts = &trace.options;

        for i in 0..ACTIVE_MUSICIANS {
            let lead_share = lead_beats[i] / total_beats;
            let dom_share = dom_audio_beats[i] / total_beats;
            let rms_share = (mus_rms[i] / total_rms).clamp(0.0, 1.0);
            let mean_open = if lead_beats[i] > 0.0 {
                openness_sum[i] / lead_beats[i]
            } else {
                0.55
            };
            let mean_flux = if lead_beats[i] > 0.0 {
                (flux_sum[i] / lead_beats[i]).clamp(0.0, 1.5)
            } else {
                0.35
            };
            let mean_tens = if lead_beats[i] > 0.0 {
                tension_sum[i] / lead_beats[i]
            } else {
                0.45
            };

            let obs_reg = mus_mean_midi[i]
                .map(|m| ((m - 30.0) / 60.0).clamp(0.08, 0.92))
                .unwrap_or(self.meso.founder_musicians[i].register_pref);
            let obs_dens = mus_note_rate[i]
                .map(|r| (0.20 + 0.22 * r + 0.35 * f64::from(opts.density)).clamp(0.10, 0.92))
                .unwrap_or((0.30 + 0.55 * f64::from(opts.density)).clamp(0.10, 0.92));
            let obs_list = (0.45 * f64::from(opts.listen_coupling)
                + 0.35 * mean_open
                + 0.20 * (1.0 - (mus_carve[i] / mus_tracks[i].max(1.0) / 12.0).clamp(0.0, 1.0)))
            .clamp(0.10, 0.92);
            let obs_adv = (0.55 * f64::from(opts.weirdness)
                + 0.25 * self.meso.musicians[i].lexicon.chromaticity()
                + 0.20 * (mean_flux / 1.2).clamp(0.0, 1.0))
            .clamp(0.10, 0.92);
            let obs_spec =
                (0.35 + 0.45 * (lead_share - dom_share).abs() + 0.40 * rms_share).clamp(0.10, 0.92);
            let obs_nov = (0.45 * mean_tens
                + 0.35 * (mean_flux / 1.2).clamp(0.0, 1.0)
                + 0.20 * f64::from(opts.competition))
            .clamp(0.10, 0.92);

            let obs_arr = [obs_reg, obs_dens, obs_list, obs_adv, obs_spec, obs_nov];
            let f_arr = self.meso.founder_musicians[i].trait_array();
            let mut cur_arr = self.meso.musicians[i].trait_array();
            for k in 0..TRAITS_PER_MUSICIAN {
                let delta = (eta * (obs_arr[k] - cur_arr[k]) - mu * (cur_arr[k] - f_arr[k]))
                    .clamp(-max_step, max_step);
                cur_arr[k] = (cur_arr[k] + delta).clamp(0.05, 0.95);
            }
            self.meso.musicians[i].set_trait_array(cur_arr);

            // Update per-musician transform weights & preferred_transform
            let tx_sum: f64 = transform_counts[i].iter().sum();
            if tx_sum > 0.0 {
                for k in 0..NUM_TRANSFORMS {
                    let emp = transform_counts[i][k] / tx_sum;
                    self.meso.musicians[i].transform_weights[k] = (1.0 - cfg.beta)
                        * self.meso.musicians[i].transform_weights[k]
                        + cfg.beta * emp;
                }
                self.meso.musicians[i].refresh_preferred_transform();
            }
        }

        // 4. Homeostatic founder-anchored update of 5x5x3 signed AffinityMatrix
        let max_thefts = theft_count
            .iter()
            .flatten()
            .copied()
            .fold(1.0_f64, f64::max);
        let env_coop_signal = (0.55 - f64::from(opts.competition)) * 0.45;
        let chamber_signal = (trace.summary.chamber_adoptions as f64 / 8.0).clamp(0.0, 0.35);

        for i in 0..ACTIVE_MUSICIANS {
            for j in 0..ACTIVE_MUSICIANS {
                if i == j {
                    continue;
                }
                // Channel 1: Handoff fluency
                let obs_hf = if handoff_n[i][j] > 0.0 {
                    (handoff_obs[i][j] / handoff_n[i][j]).clamp(-1.0, 1.0)
                } else {
                    (env_coop_signal + chamber_signal * 0.4).clamp(-0.6, 0.6)
                };
                let f_hf = self.meso.founder_affinity.handoff_fluency[i][j];
                let c_hf = self.meso.affinity.handoff_fluency[i][j];
                let step_hf =
                    (eta * (obs_hf - c_hf) - mu * (c_hf - f_hf)).clamp(-max_step, max_step);
                self.meso.affinity.handoff_fluency[i][j] = (c_hf + step_hf).clamp(-1.0, 1.0);

                // Channel 2: Motif-theft reciprocity (mutual balanced exchange positive, one-sided high-tension predation negative)
                let fwd = theft_count[i][j] / max_thefts;
                let rev = theft_count[j][i] / max_thefts;
                let obs_tr = if theft_count[i][j] + theft_count[j][i] > 0.0 {
                    let symmetry = 1.0 - (fwd - rev).abs();
                    let avg_t = if theft_count[i][j] > 0.0 {
                        theft_tension[i][j] / theft_count[i][j]
                    } else {
                        0.5
                    };
                    ((fwd + rev) * 0.45 * symmetry - 0.35 * (avg_t - 0.5)
                        + 0.15 * f64::from(opts.competition))
                    .clamp(-1.0, 1.0)
                } else {
                    (0.25 * (f64::from(opts.competition) - 0.5)).clamp(-0.6, 0.6)
                };
                let f_tr = self.meso.founder_affinity.theft_reciprocity[i][j];
                let c_tr = self.meso.affinity.theft_reciprocity[i][j];
                let step_tr =
                    (eta * (obs_tr - c_tr) - mu * (c_tr - f_tr)).clamp(-max_step, max_step);
                self.meso.affinity.theft_reciprocity[i][j] = (c_tr + step_tr).clamp(-1.0, 1.0);

                // Channel 3: Spotlight deference
                let obs_sd = if defer_n[i][j] > 0.0 {
                    (defer_obs[i][j] / defer_n[i][j]).clamp(-1.0, 1.0)
                } else {
                    (env_coop_signal + 0.2 * f64::from(opts.space)).clamp(-0.6, 0.6)
                };
                let f_sd = self.meso.founder_affinity.spotlight_deference[i][j];
                let c_sd = self.meso.affinity.spotlight_deference[i][j];
                let step_sd =
                    (eta * (obs_sd - c_sd) - mu * (c_sd - f_sd)).clamp(-max_step, max_step);
                self.meso.affinity.spotlight_deference[i][j] = (c_sd + step_sd).clamp(-1.0, 1.0);
            }
        }

        // 5. Update TraditionFingerprint (exact normalized distributions + EMA acoustic stats)
        let alpha = if self.meso.tradition.observations == 0 {
            0.55
        } else {
            cfg.beta.clamp(0.10, 0.45)
        };
        let mut emp_reg = regime_counts;
        normalize_simplex(&mut emp_reg);
        for k in 0..NUM_REGIMES {
            self.meso.tradition.regime_dist[k] =
                (1.0 - alpha) * self.meso.tradition.regime_dist[k] + alpha * emp_reg[k];
        }
        normalize_simplex(&mut self.meso.tradition.regime_dist);

        let gtx_sum: f64 = global_tx_counts.iter().sum();
        if gtx_sum > 0.0 {
            let mut emp_tx = global_tx_counts;
            normalize_simplex(&mut emp_tx);
            for k in 0..NUM_TRANSFORMS {
                self.meso.tradition.transform_dist[k] =
                    (1.0 - alpha) * self.meso.tradition.transform_dist[k] + alpha * emp_tx[k];
            }
            normalize_simplex(&mut self.meso.tradition.transform_dist);
        }

        let ema = |cur: f64, obs: f64| -> f64 {
            if obs.is_finite() {
                clean_zero((1.0 - alpha) * cur + alpha * obs)
            } else {
                cur
            }
        };
        if let Some(st) = audio_stats {
            if let Some(c) = st.spectral_centroid_hz {
                self.meso.tradition.mean_spectral_centroid_hz =
                    ema(self.meso.tradition.mean_spectral_centroid_hz, c);
            }
            if let Some(bw) = st.spectral_bandwidth_hz {
                self.meso.tradition.mean_spectral_bandwidth_hz =
                    ema(self.meso.tradition.mean_spectral_bandwidth_hz, bw);
            }
            if let Some(cf) = st.crest_factor_db {
                self.meso.tradition.mean_crest_factor_db =
                    ema(self.meso.tradition.mean_crest_factor_db, cf);
            }
            if let Some(corr) = st.stereo_correlation {
                self.meso.tradition.mean_stereo_correlation =
                    ema(self.meso.tradition.mean_stereo_correlation, corr);
            }
        }
        if let Some(er) = ember_report {
            self.meso.tradition.mean_ember_wet_rms = ema(
                self.meso.tradition.mean_ember_wet_rms,
                er.perceptual_metrics.wet_rms,
            );
            self.meso.tradition.mean_ember_perceptual_reward = ema(
                self.meso.tradition.mean_ember_perceptual_reward,
                f64::from(er.perceptual_rewards.aggregate),
            );
        }
        self.meso.tradition.mean_handoffs_per_perf = ema(
            self.meso.tradition.mean_handoffs_per_perf,
            trace.summary.lead_handoffs as f64,
        );
        self.meso.tradition.mean_thefts_per_perf = ema(
            self.meso.tradition.mean_thefts_per_perf,
            trace.summary.motif_thefts as f64,
        );
        self.meso.tradition.mean_chamber_adoptions_per_perf = ema(
            self.meso.tradition.mean_chamber_adoptions_per_perf,
            trace.summary.chamber_adoptions as f64,
        );
        self.meso.tradition.observations = self.meso.tradition.observations.saturating_add(1);
        self.meso.consolidations_applied = self.meso.consolidations_applied.saturating_add(1);

        // 6. Strict L2 founder projection & lexicon capacity enforcement (zero drift / zero blowup!)
        self.meso.enforce_bounds();
        self.lineage.checkpoint_digest = self.compute_digest();
        self.validate()?;
        Ok(())
    }

    /// Receive cultural transmission from `donor`, optionally persisting atomically and recording
    /// a `ChronicleEventKind::CulturalTransmission` entry in `chronicle.jsonl`.
    pub fn receive_culture(
        &mut self,
        persist_dir: Option<&Path>,
        donor: &Civilization,
        rate: f64,
        seed: u64,
    ) -> Result<CulturalTransmissionReport> {
        let pre_digest = self.lineage.checkpoint_digest.clone();
        let report = transmit_culture(donor, self, rate, seed)?;
        self.lineage.parent_checkpoint_digest = Some(pre_digest.clone());
        self.lineage.checkpoint_digest = self.compute_digest();
        self.validate()?;

        if let Some(dir) = persist_dir {
            self.save_atomic(dir)?;
            let tag = sha256_hex(
                format!(
                    "tx:{}:{}:{}:{seed}",
                    donor.lineage.lineage_id,
                    self.lineage.lineage_id,
                    f64_bits(rate)
                )
                .as_bytes(),
            );
            let entry = ChronicleEntry {
                event_id: format!("tx-{}", &tag[..16]),
                kind: ChronicleEventKind::CulturalTransmission,
                lineage_id: self.lineage.lineage_id.clone(),
                environment: self.lineage.environment,
                seed,
                bars: 0,
                plasticity_mode: PlasticityMode::Off,
                carry_policy: self.fast.carry_policy,
                meso_updated: true,
                lead_handoffs: 0,
                motif_thefts: report.motifs_transferred,
                chamber_adoptions: 0,
                affinity_founder_l2_rel: self.affinity_founder_l2_rel(),
                trait_founder_l2_rel: self.trait_founder_l2_rel(),
                ember_founder_l2_distance: self.ecology.founder_l2_distance(),
                ember_operator_delta_k: 0.0,
                max_lexicon_len: self.max_lexicon_len(),
                pre_checkpoint_digest: pre_digest,
                post_checkpoint_digest: self.lineage.checkpoint_digest.clone(),
                note: format!(
                    "cultural transmission from {} rate={:.3} motifs={}",
                    donor.lineage.lineage_id, rate, report.motifs_transferred
                ),
            };
            append_chronicle_entry(dir, &entry)?;
        }

        Ok(report)
    }
}

// ============================================================================
// Audio Bridge: Rendered Crosstalk WAV -> Deterministic Ember ExcitationBus
// ============================================================================

/// Read a rendered Crosstalk stereo WAV and deterministically extract the highest-energy
/// contiguous musical window up to `max_seconds`, RMS-normalized into an `ExcitationBus` for
/// real `EmberEcology` acoustic resonance coupling.
pub fn excitation_bus_from_wav(
    wav_path: &Path,
    expected_rate: u32,
    max_seconds: f64,
    target_rms: f64,
) -> Result<ExcitationBus> {
    require(
        max_seconds.is_finite() && max_seconds > 0.0,
        "max_seconds must be finite > 0",
    )?;
    require(
        target_rms.is_finite() && target_rms > 0.0,
        "target_rms must be finite > 0",
    )?;

    let mut reader = WavReader::open(wav_path)?;
    let spec = reader.spec();
    require(
        spec.channels == 2 && spec.sample_rate == expected_rate,
        format!(
            "WAV rate/channels ({}, {}) must match expected ({expected_rate}, 2)",
            spec.sample_rate, spec.channels
        ),
    )?;

    let mut raw_l = Vec::with_capacity(reader.duration() as usize);
    let mut raw_r = Vec::with_capacity(reader.duration() as usize);
    if spec.sample_format == SampleFormat::Float {
        let mut it = reader.samples::<f32>();
        while let (Some(l), Some(r)) = (it.next(), it.next()) {
            let lv = l?;
            let rv = r?;
            require(lv.is_finite() && rv.is_finite(), "non-finite WAV sample")?;
            raw_l.push(lv);
            raw_r.push(rv);
        }
    } else {
        let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
        let mut it = reader.samples::<i32>();
        while let (Some(l), Some(r)) = (it.next(), it.next()) {
            raw_l.push(l? as f32 / scale);
            raw_r.push(r? as f32 / scale);
        }
    }

    let total_frames = raw_l.len();
    require(total_frames > 0, "Crosstalk WAV had zero frames")?;

    // Exclude trailing 6-second release tail when selecting the active musical window
    let musical_end = total_frames
        .saturating_sub((expected_rate as usize) * 6)
        .max(total_frames / 2)
        .min(total_frames);
    let win_frames = ((max_seconds * f64::from(expected_rate)).round() as usize)
        .max(256)
        .min(musical_end);

    // Deterministic sliding window scan over active musical region to capture richest ensemble energy
    let step = (expected_rate as usize / 4).max(1);
    let mut best_start = 0usize;
    let mut best_energy = -1.0_f64;
    let mut s = 0usize;
    while s + win_frames <= musical_end {
        let mut e = 0.0_f64;
        // Strided energy scan within window (deterministic, fast)
        let mut k = s;
        while k < s + win_frames {
            let l = f64::from(raw_l[k]);
            let r = f64::from(raw_r[k]);
            e += 0.5 * (l * l + r * r);
            k += 4;
        }
        if e > best_energy {
            best_energy = e;
            best_start = s;
        }
        s += step;
    }

    let slice_l = &raw_l[best_start..best_start + win_frames];
    let slice_r = &raw_r[best_start..best_start + win_frames];
    let mut sq = 0.0_f64;
    for (&l, &r) in slice_l.iter().zip(slice_r.iter()) {
        sq += 0.5 * (f64::from(l) * f64::from(l) + f64::from(r) * f64::from(r));
    }
    let rms = (sq / win_frames as f64).sqrt();
    let gain = if rms > 1e-6 {
        (target_rms / rms).clamp(0.15, 4.0) as f32
    } else {
        1.0_f32
    };

    let dry_l: Vec<f32> = slice_l.iter().map(|&x| x * gain * 0.44).collect();
    let dry_r: Vec<f32> = slice_r.iter().map(|&x| x * gain * 0.44).collect();
    let excite_l: Vec<f32> = slice_l.iter().map(|&x| x * gain * 0.82).collect();
    let excite_r: Vec<f32> = slice_r.iter().map(|&x| x * gain * 0.82).collect();
    let digest = fnv_f32_pair(&excite_l, &excite_r);

    Ok(ExcitationBus {
        rate: expected_rate,
        frames: win_frames,
        dry_l,
        dry_r,
        excite_l,
        excite_r,
        digest,
    })
}

// ============================================================================
// Cultural Transmission (Bounded Motifs + Norms with Explicit Provenance)
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CulturalTransmissionReport {
    pub donor_lineage_id: String,
    pub receiver_lineage_id: String,
    pub rate: f64,
    pub seed: u64,
    pub motifs_transferred: usize,
    pub motifs_per_musician: [usize; ACTIVE_MUSICIANS],
    pub affinity_delta_frobenius: f64,
    pub trait_delta_l2: f64,
    pub receiver_founder_affinity_rel_after: f64,
    pub receiver_founder_trait_rel_after: f64,
    pub transferred_provenance_tags: Vec<String>,
}

/// Transfer top-salience personal motifs and bounded relational norms from `donor` to `receiver`
/// with explicit donor provenance tags, strictly preserving `receiver`'s founder L2 ball and
/// per-musician lexicon caps (`<= 16`).
pub fn transmit_culture(
    donor: &Civilization,
    receiver: &mut Civilization,
    rate: f64,
    seed: u64,
) -> Result<CulturalTransmissionReport> {
    require(
        rate.is_finite() && (0.0..=1.0).contains(&rate),
        format!("transmission rate {rate} must be finite in [0, 1]"),
    )?;
    donor.validate()?;
    receiver.validate()?;

    let aff_before = receiver.meso.affinity.clone();
    let mus_before = receiver.meso.musicians.clone();

    let mut rng = Rng::new(derive(seed, &[0x4349_5654_5241_4e53]));
    let mut motifs_per_musician = [0usize; ACTIVE_MUSICIANS];
    let mut motifs_transferred = 0usize;
    let mut provenance_set = BTreeSet::new();

    if rate > 0.0 {
        // 1. Transfer top-salience motifs per musician with explicit provenance
        for m in 0..ACTIVE_MUSICIANS {
            let donor_entries = &donor.meso.musicians[m].lexicon.entries;
            if donor_entries.is_empty() {
                continue;
            }
            let mut sorted = donor_entries.clone();
            sorted.sort_by(|a, b| {
                b.salience
                    .total_cmp(&a.salience)
                    .then_with(|| b.reinforcements.cmp(&a.reinforcements))
                    .then_with(|| a.age.cmp(&b.age))
                    .then_with(|| a.intervals.cmp(&b.intervals))
            });
            let budget = ((sorted.len() as f64 * rate).ceil() as usize)
                .clamp(1, 6)
                .min(sorted.len());

            for entry in sorted.into_iter().take(budget) {
                let mut imported = entry;
                let jitter = f64::from(rng.unit()) * 0.03;
                imported.salience = clean_zero(
                    (imported.salience * (0.58 + 0.38 * rate) + jitter).clamp(0.18, 0.98),
                );
                imported.age = 0;
                imported.reinforcements = 1;
                imported.transmitted_from = Some(donor.lineage.lineage_id.clone());
                provenance_set.insert(format!(
                    "{}->{}",
                    donor.lineage.lineage_id, imported.lineage_birth_id
                ));
                receiver.meso.musicians[m]
                    .lexicon
                    .observe_or_consolidate(imported);
                motifs_per_musician[m] += 1;
                motifs_transferred += 1;
            }
        }

        // 2. Transfer bounded relational norms (5x5x3 AffinityMatrix)
        let norm_alpha = (0.38 * rate).clamp(0.0, 0.38);
        for i in 0..ACTIVE_MUSICIANS {
            for j in 0..ACTIVE_MUSICIANS {
                if i == j {
                    continue;
                }
                receiver.meso.affinity.handoff_fluency[i][j] = clean_zero(
                    (1.0 - norm_alpha) * receiver.meso.affinity.handoff_fluency[i][j]
                        + norm_alpha * donor.meso.affinity.handoff_fluency[i][j],
                );
                receiver.meso.affinity.theft_reciprocity[i][j] = clean_zero(
                    (1.0 - norm_alpha) * receiver.meso.affinity.theft_reciprocity[i][j]
                        + norm_alpha * donor.meso.affinity.theft_reciprocity[i][j],
                );
                receiver.meso.affinity.spotlight_deference[i][j] = clean_zero(
                    (1.0 - norm_alpha) * receiver.meso.affinity.spotlight_deference[i][j]
                        + norm_alpha * donor.meso.affinity.spotlight_deference[i][j],
                );
            }
        }

        // 3. Gently blend musician continuous traits & transform preferences
        let trait_alpha = (0.22 * rate).clamp(0.0, 0.22);
        let tx_alpha = (0.28 * rate).clamp(0.0, 0.28);
        for m in 0..ACTIVE_MUSICIANS {
            let da = donor.meso.musicians[m].trait_array();
            let mut ra = receiver.meso.musicians[m].trait_array();
            for k in 0..TRAITS_PER_MUSICIAN {
                ra[k] = (1.0 - trait_alpha) * ra[k] + trait_alpha * da[k];
            }
            receiver.meso.musicians[m].set_trait_array(ra);
            for k in 0..NUM_TRANSFORMS {
                receiver.meso.musicians[m].transform_weights[k] = (1.0 - tx_alpha)
                    * receiver.meso.musicians[m].transform_weights[k]
                    + tx_alpha * donor.meso.musicians[m].transform_weights[k];
            }
            receiver.meso.musicians[m].refresh_preferred_transform();
        }

        // 4. Gently blend tradition transform & regime priors (preserving probability simplex)
        let trad_alpha = (0.16 * rate).clamp(0.0, 0.16);
        for k in 0..NUM_REGIMES {
            receiver.meso.tradition.regime_dist[k] = (1.0 - trad_alpha)
                * receiver.meso.tradition.regime_dist[k]
                + trad_alpha * donor.meso.tradition.regime_dist[k];
        }
        normalize_simplex(&mut receiver.meso.tradition.regime_dist);
        for k in 0..NUM_TRANSFORMS {
            receiver.meso.tradition.transform_dist[k] = (1.0 - trad_alpha)
                * receiver.meso.tradition.transform_dist[k]
                + trad_alpha * donor.meso.tradition.transform_dist[k];
        }
        normalize_simplex(&mut receiver.meso.tradition.transform_dist);

        receiver.meso.cultural_transmissions_received = receiver
            .meso
            .cultural_transmissions_received
            .saturating_add(1);
    }

    // Strict founder L2 projection & lexicon caps AFTER cultural transfer
    receiver.meso.enforce_bounds();
    receiver.lineage.checkpoint_digest = receiver.compute_digest();
    receiver.validate()?;

    let affinity_delta_frobenius = receiver.meso.affinity.frobenius_distance(&aff_before);
    let trait_delta_l2 = musician_trait_l2_distance(&receiver.meso.musicians, &mus_before);

    Ok(CulturalTransmissionReport {
        donor_lineage_id: donor.lineage.lineage_id.clone(),
        receiver_lineage_id: receiver.lineage.lineage_id.clone(),
        rate,
        seed,
        motifs_transferred,
        motifs_per_musician,
        affinity_delta_frobenius,
        trait_delta_l2,
        receiver_founder_affinity_rel_after: receiver.affinity_founder_l2_rel(),
        receiver_founder_trait_rel_after: receiver.trait_founder_l2_rel(),
        transferred_provenance_tags: provenance_set.into_iter().collect(),
    })
}

// ============================================================================
// Quantitative Lineage Comparison
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LineageComparison {
    pub lineage_a_id: String,
    pub lineage_b_id: String,
    pub lineage_a_name: String,
    pub lineage_b_name: String,
    pub checkpoint_a: String,
    pub checkpoint_b: String,
    pub environment_a: EnvironmentProfile,
    pub environment_b: EnvironmentProfile,
    pub motif_jaccard_distance: f64,
    pub per_musician_motif_jaccard: [f64; ACTIVE_MUSICIANS],
    pub relational_frobenius_delta: f64,
    pub musician_trait_l2_delta: f64,
    pub regime_js_divergence: f64,
    pub transform_js_divergence: f64,
    pub spectral_acoustic_divergence: f64,
    pub spectral_centroid_diff_hz: f64,
    pub ember_operator_distance_frob: f64,
    pub ember_operator_distance_rel: f64,
    pub composite_divergence: f64,
}

fn jaccard_distance<T: Ord>(a: &BTreeSet<T>, b: &BTreeSet<T>) -> f64 {
    let union = a.union(b).count();
    if union == 0 {
        0.0
    } else {
        let inter = a.intersection(b).count();
        (1.0 - (inter as f64 / union as f64)).clamp(0.0, 1.0)
    }
}

/// Compare two musical civilizations across motif repertoire (Jaccard distance), 5x5x3 relational
/// norms (Frobenius delta), groove/transform distributions (base-2 Jensen-Shannon divergence),
/// and spectral/acoustic divergence (including linked `EmberEcology` partial stiffness operator).
pub fn compare_lineages(a: &Civilization, b: &Civilization) -> Result<LineageComparison> {
    a.validate()?;
    b.validate()?;

    let mut set_a: BTreeSet<(usize, Vec<i16>)> = BTreeSet::new();
    let mut set_b: BTreeSet<(usize, Vec<i16>)> = BTreeSet::new();
    let mut per_musician_motif_jaccard = [0.0_f64; ACTIVE_MUSICIANS];

    for m in 0..ACTIVE_MUSICIANS {
        let mut ma: BTreeSet<Vec<i16>> = BTreeSet::new();
        let mut mb: BTreeSet<Vec<i16>> = BTreeSet::new();
        for e in &a.meso.musicians[m].lexicon.entries {
            ma.insert(e.intervals.clone());
            set_a.insert((m, e.intervals.clone()));
        }
        for e in &b.meso.musicians[m].lexicon.entries {
            mb.insert(e.intervals.clone());
            set_b.insert((m, e.intervals.clone()));
        }
        per_musician_motif_jaccard[m] = jaccard_distance(&ma, &mb);
    }
    let motif_jaccard_distance = jaccard_distance(&set_a, &set_b);

    let relational_frobenius_delta = a.meso.affinity.frobenius_distance(&b.meso.affinity);
    let musician_trait_l2_delta = musician_trait_l2_distance(&a.meso.musicians, &b.meso.musicians);

    let regime_js_divergence =
        jensen_shannon_divergence(&a.meso.tradition.regime_dist, &b.meso.tradition.regime_dist);
    let transform_js_divergence = jensen_shannon_divergence(
        &a.meso.tradition.transform_dist,
        &b.meso.tradition.transform_dist,
    );

    let eval_rate = a.lineage.sample_rate.min(b.lineage.sample_rate);
    let core_a = PartialNetworkCore::from_genome(eval_rate, 110.0, &a.ecology.active_genome)?;
    let core_b = PartialNetworkCore::from_genome(eval_rate, 110.0, &b.ecology.active_genome)?;
    let (frob_ab, rel_ab) = core_a.stiffness_operator_distance(&core_b);
    let (frob_ba, rel_ba) = core_b.stiffness_operator_distance(&core_a);
    let ember_operator_distance_frob = 0.5 * (frob_ab + frob_ba);
    let ember_operator_distance_rel = 0.5 * (rel_ab + rel_ba);

    let spectral_centroid_diff_hz = (a.meso.tradition.mean_spectral_centroid_hz
        - b.meso.tradition.mean_spectral_centroid_hz)
        .abs();
    let cent_rel = spectral_centroid_diff_hz
        / (a.meso.tradition.mean_spectral_centroid_hz
            + b.meso.tradition.mean_spectral_centroid_hz
            + 100.0);
    let bw_rel = (a.meso.tradition.mean_spectral_bandwidth_hz
        - b.meso.tradition.mean_spectral_bandwidth_hz)
        .abs()
        / (a.meso.tradition.mean_spectral_bandwidth_hz
            + b.meso.tradition.mean_spectral_bandwidth_hz
            + 100.0);
    let wet_rel = (a.meso.tradition.mean_ember_wet_rms - b.meso.tradition.mean_ember_wet_rms).abs()
        / (a.meso.tradition.mean_ember_wet_rms + b.meso.tradition.mean_ember_wet_rms + 0.05);
    let stereo_diff =
        (a.meso.tradition.mean_stereo_correlation - b.meso.tradition.mean_stereo_correlation).abs()
            * 0.5;
    let spectral_acoustic_divergence = (0.35 * cent_rel
        + 0.15 * bw_rel
        + 0.20 * wet_rel
        + 0.10 * stereo_diff
        + 0.20 * ember_operator_distance_rel.min(2.0))
    .max(0.0);

    let composite_divergence = (0.28 * motif_jaccard_distance
        + 0.24 * (relational_frobenius_delta / 1.5).min(1.0)
        + 0.24 * regime_js_divergence
        + 0.24 * spectral_acoustic_divergence.min(1.0))
    .clamp(0.0, 1.0);

    Ok(LineageComparison {
        lineage_a_id: a.lineage.lineage_id.clone(),
        lineage_b_id: b.lineage.lineage_id.clone(),
        lineage_a_name: a.lineage.name.clone(),
        lineage_b_name: b.lineage.name.clone(),
        checkpoint_a: a.lineage.checkpoint_digest.clone(),
        checkpoint_b: b.lineage.checkpoint_digest.clone(),
        environment_a: a.lineage.environment,
        environment_b: b.lineage.environment,
        motif_jaccard_distance,
        per_musician_motif_jaccard,
        relational_frobenius_delta,
        musician_trait_l2_delta,
        regime_js_divergence,
        transform_js_divergence,
        spectral_acoustic_divergence,
        spectral_centroid_diff_hz,
        ember_operator_distance_frob,
        ember_operator_distance_rel,
        composite_divergence,
    })
}

// ============================================================================
// Controlled Experiment Runner (`run_civilization_study`)
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudyControlComparison {
    pub perf1_options_identical: bool,
    pub perf2_options_l2_delta: f64,
    pub perf2_master_rms_diff: f64,
    pub perf2_spectral_centroid_diff_hz: f64,
    pub perf2_trace_regime_js: f64,
    pub learned_vs_control_lineage: LineageComparison,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudyTransmissionOutcome {
    pub report: CulturalTransmissionReport,
    pub donor_vs_receiver_before: LineageComparison,
    pub donor_vs_receiver_after: LineageComparison,
    pub jaccard_reduced: bool,
    pub relational_delta_reduced: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudyBoundsSummary {
    pub max_observed_lexicon_len: usize,
    pub lexicon_cap: usize,
    pub max_observed_affinity_founder_l2_rel: f64,
    pub max_observed_trait_founder_l2_rel: f64,
    pub max_founder_l2_rel_cap: f64,
    pub max_observed_ember_founder_l2_distance: f64,
    pub all_reloads_bit_exact: bool,
    pub all_chronicles_verified: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CivilizationStudyReport {
    pub schema_version: u32,
    pub seed: u64,
    pub sample_rate: u32,
    pub bars_per_performance: u32,
    pub founder_lineage_id: String,
    pub cathedral_lineage_id: String,
    pub neon_club_lineage_id: String,
    pub zero_memory_control: StudyControlComparison,
    pub cathedral_vs_neon_club: LineageComparison,
    pub cultural_transmission: StudyTransmissionOutcome,
    pub bounds: StudyBoundsSummary,
    pub checkpoints: BTreeMap<String, String>,
}

fn options_l2_delta(a: &CrosstalkOptions, b: &CrosstalkOptions) -> f64 {
    let diffs = [
        f64::from(a.competition - b.competition),
        f64::from(a.listen_coupling - b.listen_coupling),
        f64::from(a.weirdness - b.weirdness),
        f64::from(a.density - b.density),
        f64::from(a.space - b.space),
        f64::from(a.desk - b.desk),
        f64::from(a.scatter - b.scatter),
        f64::from(a.chamber - b.chamber),
        f64::from(a.root.unwrap_or(50) as i32 - b.root.unwrap_or(50) as i32) / 12.0,
    ];
    diffs.iter().map(|d| d * d).sum::<f64>().sqrt()
}

fn trace_regime_distribution(trace: &CrosstalkTrace) -> [f64; NUM_REGIMES] {
    let mut dist = [0.0_f64; NUM_REGIMES];
    for beat in &trace.beats {
        dist[regime_index(beat.regime)] += 1.0;
    }
    normalize_simplex(&mut dist);
    dist
}

fn wav_rms_difference(path_a: &Path, path_b: &Path) -> Result<f64> {
    let mut ra = WavReader::open(path_a)?;
    let mut rb = WavReader::open(path_b)?;
    let sa: Vec<f32> = ra.samples::<f32>().collect::<std::result::Result<_, _>>()?;
    let sb: Vec<f32> = rb.samples::<f32>().collect::<std::result::Result<_, _>>()?;
    let n = sa.len().min(sb.len()).max(1);
    let mut sq = 0.0_f64;
    for i in 0..n {
        let d = f64::from(sa[i]) - f64::from(sb[i]);
        sq += d * d;
    }
    Ok((sq / n as f64).sqrt())
}

/// Run the controlled Frontier 1 Musical Civilization study:
/// - Founder (`VelvetBand` in `GlassChamber`) -> 2 performances
/// - Matched `ZeroMemoryControl` (same seeds, reset every performance, zero plasticity/meso update)
/// - Branch Founder into `Cathedral` vs `NeonClub` descendants -> 2 performances each (shared seeds)
/// - `CulturalTransmission` (`NeonClub` -> cloned `Cathedral` descendant)
/// - Verifies atomic reload bit-exactness, chronicle integrity, bounded lexicons (`<= 16`),
///   and founder L2 ball bounds (`<= 0.25`), then writes `<out_dir>/civilization-study.json`.
pub fn run_civilization_study(
    out_dir: &Path,
    seed: u64,
    rate: u32,
) -> Result<CivilizationStudyReport> {
    check_rate(rate)?;
    fs::create_dir_all(out_dir)?;

    let bars = 16u32;
    let seed_p1 = derive(seed, &[0x4349_5653_5455_4459, 1]);
    let seed_p2 = derive(seed, &[0x4349_5653_5455_4459, 2]);
    let seed_b1 = derive(seed, &[0x4349_5653_5455_4459, 11]);
    let seed_b2 = derive(seed, &[0x4349_5653_5455_4459, 12]);
    let seed_tx = derive(seed, &[0x4349_5653_5455_4459, 99]);

    // 1. Founder civilization -> 2 performances (CarryPolicy::Reset isolates persistent meso + Ember memory
    // cleanly against the matched ZeroMemoryControl without fast-state confounding)
    let founder_dir = out_dir.join("founder");
    let mut founder = Civilization::create_founder(
        &founder_dir,
        "founder-velvet",
        EnsembleStyle::VelvetBand,
        EnvironmentProfile::GlassChamber,
        rate,
        seed,
    )?;

    let f_req1 = PerformanceRequest {
        carry_policy: CarryPolicy::Reset,
        virtual_gap_seconds: 0.0,
        ..PerformanceRequest::standard("founder-p1", seed_p1, bars)
    };
    let f_req2 = PerformanceRequest {
        carry_policy: CarryPolicy::Reset,
        virtual_gap_seconds: 0.0,
        ..PerformanceRequest::standard("founder-p2", seed_p2, bars)
    };
    let f_out1 = founder.perform(Some(&founder_dir), &f_req1)?;
    let f_out2 = founder.perform(Some(&founder_dir), &f_req2)?;

    // 2. Matched ZeroMemoryControl -> identical seeds, reset every performance, plasticity & meso OFF
    let ctrl_dir = out_dir.join("zero_memory_control");
    let mut control = Civilization::create_founder(
        &ctrl_dir,
        "zero-memory-control",
        EnsembleStyle::VelvetBand,
        EnvironmentProfile::GlassChamber,
        rate,
        seed,
    )?;
    let c_req1 = PerformanceRequest::zero_memory_control("ctrl-p1", seed_p1, bars);
    let c_req2 = PerformanceRequest::zero_memory_control("ctrl-p2", seed_p2, bars);
    let c_out1 = control.perform(Some(&ctrl_dir), &c_req1)?;
    let c_out2 = control.perform(Some(&ctrl_dir), &c_req2)?;

    let perf1_options_identical =
        options_l2_delta(&f_out1.effective_options, &c_out1.effective_options) == 0.0;
    let perf2_options_l2_delta =
        options_l2_delta(&f_out2.effective_options, &c_out2.effective_options);
    let perf2_master_rms_diff = wav_rms_difference(
        &Path::new(&f_out2.bundle_dir).join("master.wav"),
        &Path::new(&c_out2.bundle_dir).join("master.wav"),
    )?;
    let perf2_spectral_centroid_diff_hz = (f_out2.audio_stats.spectral_centroid_hz.unwrap_or(0.0)
        - c_out2.audio_stats.spectral_centroid_hz.unwrap_or(0.0))
    .abs();
    let perf2_trace_regime_js = jensen_shannon_divergence(
        &trace_regime_distribution(&f_out2.trace),
        &trace_regime_distribution(&c_out2.trace),
    );
    let learned_vs_control_lineage = compare_lineages(&founder, &control)?;

    let zero_memory_control = StudyControlComparison {
        perf1_options_identical,
        perf2_options_l2_delta,
        perf2_master_rms_diff,
        perf2_spectral_centroid_diff_hz,
        perf2_trace_regime_js,
        learned_vs_control_lineage,
    };

    // 3. Branch founder into Cathedral vs NeonClub descendants (2 performances each, shared seeds)
    let cathedral_dir = out_dir.join("branch_cathedral");
    let neon_dir = out_dir.join("branch_neon_club");
    let mut cathedral = Civilization::branch(
        &founder_dir,
        &cathedral_dir,
        "cathedral-lineage",
        EnvironmentProfile::Cathedral,
    )?;
    let mut neon_club = Civilization::branch(
        &founder_dir,
        &neon_dir,
        "neon-club-lineage",
        EnvironmentProfile::NeonClub,
    )?;

    let cat_req1 = PerformanceRequest {
        carry_policy: CarryPolicy::ReservoirOnly,
        ..PerformanceRequest::standard("cathedral-p1", seed_b1, bars)
    };
    let cat_req2 = PerformanceRequest {
        carry_policy: CarryPolicy::ReservoirOnly,
        ..PerformanceRequest::standard("cathedral-p2", seed_b2, bars)
    };
    let _ = cathedral.perform(Some(&cathedral_dir), &cat_req1)?;
    let _ = cathedral.perform(Some(&cathedral_dir), &cat_req2)?;

    let neon_req1 = PerformanceRequest {
        carry_policy: CarryPolicy::Reset,
        ..PerformanceRequest::standard("neon-p1", seed_b1, bars)
    };
    let neon_req2 = PerformanceRequest {
        carry_policy: CarryPolicy::Reset,
        ..PerformanceRequest::standard("neon-p2", seed_b2, bars)
    };
    let _ = neon_club.perform(Some(&neon_dir), &neon_req1)?;
    let _ = neon_club.perform(Some(&neon_dir), &neon_req2)?;

    let cathedral_vs_neon_club = compare_lineages(&cathedral, &neon_club)?;

    // 4. Cultural Transmission: NeonClub -> Cathedral clone (preserving pristine Cathedral branch)
    let infused_dir = out_dir.join("cathedral_infused");
    let mut cathedral_infused = Civilization::branch(
        &cathedral_dir,
        &infused_dir,
        "cathedral-infused",
        EnvironmentProfile::Cathedral,
    )?;
    let donor_vs_receiver_before = compare_lineages(&neon_club, &cathedral_infused)?;
    let tx_report =
        cathedral_infused.receive_culture(Some(&infused_dir), &neon_club, 0.65, seed_tx)?;
    let donor_vs_receiver_after = compare_lineages(&neon_club, &cathedral_infused)?;

    let cultural_transmission = StudyTransmissionOutcome {
        jaccard_reduced: donor_vs_receiver_after.motif_jaccard_distance
            < donor_vs_receiver_before.motif_jaccard_distance,
        relational_delta_reduced: donor_vs_receiver_after.relational_frobenius_delta
            < donor_vs_receiver_before.relational_frobenius_delta,
        report: tx_report,
        donor_vs_receiver_before,
        donor_vs_receiver_after,
    };

    // 5. Verify bit-exact reload, chronicle integrity, and strict bounds across ALL lineages
    let dirs_and_civs: [(&str, &Path, &Civilization); 5] = [
        ("founder", &founder_dir, &founder),
        ("zero_memory_control", &ctrl_dir, &control),
        ("cathedral", &cathedral_dir, &cathedral),
        ("neon_club", &neon_dir, &neon_club),
        ("cathedral_infused", &infused_dir, &cathedral_infused),
    ];

    let mut max_lex = 0usize;
    let mut max_aff_rel = 0.0_f64;
    let mut max_trait_rel = 0.0_f64;
    let mut max_ember_l2 = 0.0_f64;
    let mut all_reloads_bit_exact = true;
    let mut all_chronicles_verified = true;
    let mut checkpoints = BTreeMap::new();

    for (label, dir, live) in dirs_and_civs {
        max_lex = max_lex.max(live.max_lexicon_len());
        max_aff_rel = max_aff_rel.max(live.affinity_founder_l2_rel());
        max_trait_rel = max_trait_rel.max(live.trait_founder_l2_rel());
        max_ember_l2 = max_ember_l2.max(live.ecology.founder_l2_distance());

        let reloaded = Civilization::open(dir)?;
        if reloaded.snapshot_bits() != live.snapshot_bits()
            || reloaded.lineage.checkpoint_digest != live.lineage.checkpoint_digest
        {
            all_reloads_bit_exact = false;
        }
        let ver = verify_chronicle(dir)?;
        if !ver.chain_intact || !ver.matches_checkpoint {
            all_chronicles_verified = false;
        }
        checkpoints.insert(label.to_string(), live.lineage.checkpoint_digest.clone());
    }

    let bounds = StudyBoundsSummary {
        max_observed_lexicon_len: max_lex,
        lexicon_cap: MAX_LEXICON_ENTRIES,
        max_observed_affinity_founder_l2_rel: max_aff_rel,
        max_observed_trait_founder_l2_rel: max_trait_rel,
        max_founder_l2_rel_cap: DEFAULT_MAX_FOUNDER_L2_REL,
        max_observed_ember_founder_l2_distance: max_ember_l2,
        all_reloads_bit_exact,
        all_chronicles_verified,
    };

    let report = CivilizationStudyReport {
        schema_version: CIVILIZATION_SCHEMA_VERSION,
        seed,
        sample_rate: rate,
        bars_per_performance: bars,
        founder_lineage_id: founder.lineage.lineage_id.clone(),
        cathedral_lineage_id: cathedral.lineage.lineage_id.clone(),
        neon_club_lineage_id: neon_club.lineage.lineage_id.clone(),
        zero_memory_control,
        cathedral_vs_neon_club,
        cultural_transmission,
        bounds,
        checkpoints,
    };
    write_json_atomic(&out_dir.join("civilization-study.json"), &report)?;
    Ok(report)
}
