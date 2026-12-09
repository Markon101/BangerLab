# Emergent Evolutionary Composition Intelligence

BangerLab's evolutionary composition subsystem (`crates/bangerlab/src/composer_evo.rs`, CLI `bangerlab genome`) represents a composer as a hierarchical, evolvable program (`ComposerGenotype`, `schema: 1`) rather than a fixed vector of scalar synth parameters.

## 1. Founding Population & Lineage Preservation

Existing hand-crafted composers remain untouched and directly selectable (`bangerlab generate --composer <name>`). Five of them are extracted into the founding evolutionary population (`bangerlab genome founders`):

- **`founder-afterhours`** (`afterhours`): minor sustained harmonic bed, ducked `PulseBass`, vocal `AirChoir` phrases, `GatedSnare`, and `MasterGlue` studio staging.
- **`founder-colossus`** (`colossus`): multi-meter cinematic arc (`4/4 -> 6/8 -> 5/4 -> 4/4`), `AnalogBrass`, `AirChoir`, `Cascade`, `Orbit`, and `SubBoom`.
- **`founder-monolith`** (`monolith`): extended modern structural baseline with multi-meter transitions and weighted sub-bass architecture.
- **`founder-kinetic`** (`kinetic`): 4-meter driven trajectory (`[4,4]`, `[7,8]`, `[5,4]`, `[3,4]`) with `EuclideanPulse`, `ArpStream`, and percussive syncopation.
- **`founder-nocturne`** (`nocturne`): high long-range symbolic coherence (`coherence=0.475` at 16 bars) and sparser, restraint-oriented arrangement (`harmonic_entropy_bits=2.18`).

## 2. Hierarchical Musical Genotype (`ComposerGenotype`)

Each genotype decomposes a composer into independently evolvable modules:

1. **`GroundingProfile`**: `mode` (`grounded`, `adaptive`, `exploratory`, `frontier`), per-dimension priors (`harmony`, `rhythm`, `arrangement`, `synthesis` in `[0, 1]`), and `adaptive_arc` (`-1.0..=1.0`) modulating grounding across composition sections.
2. **`TemporalProgram`**: `bpm_min`, `bpm_max`, and ordered `SectionNode` entries (`kind`, `weight`, `meter`, `tempo_start`, `tempo_end`, `transpose`, `energy`, `brightness`, `pre_drop_breath`, `false_drop_tease`).
3. **`HarmonicProgram`**: functional `ChordSpec` voicings, per-section progressions, `motif_intervals`, a chain of `MotifOp` transforms (`Identity`, `Invert`, `Retrograde`, `Shift`, `Fragment`), and optional 12-pitch-class `microtonal_cents` detuning offsets.
4. **`Vec<RoleNode>`**: 5..=16 instrument nodes binding `RoleKind`, `Instrument` (with 25 instrument kinds in the default mutation pool), full `TrackMix` (including `chorus`, `delay`, `hpf_hz`, `air`), `active_sections`, `energy_coupling`, and symbolic `PatternOp` operators (`SustainedChord`, `VocalPhrase`, `ArpStream`, `EuclideanPulse`, `StabSyncopation`, `ImpactMarker`, `DrumPattern`).
5. **`ProductionPolicy`**: `master_glue`, `reverb_scale`, `drive_scale`, and `chorus_scale`.

## 3. Structural Mutation, Cross-Lineage Crossover & Four Separate Archives

- **`mutate`**: applies grounding-scaled structural edits (section meter shifts `[4,4]`/`[7,8]`/`[5,4]`/`[6,8]`/`[3,4]`, tempo ramps, `pre_drop_breath` / `false_drop_tease` gating, `MotifOp` mutations, microtonal centroid exploration, `PatternOp` swaps, `Instrument` reassignment with FX modulation, role section gating, and role addition/pruning).
- **`crossover`**: transplants `HarmonicProgram` from parent B onto `TemporalProgram` from parent A, optionally inherits parent B's `ProductionPolicy`, and recombines rhythm/bass/impact roles from A with upper melodic/harmonic roles from B while tracking `lineage` and `parents`.
- **Multi-objective evaluation (`evaluate_genotype`, 16 bars @ 16 kHz)**: maintains four independent archives instead of collapsing objectives into one reward:
  - `grounded_quality`: technical pass + `(1 - stagnation)` + coherence + section contrast + motif development + dynamic contrast - loudness deviation penalty.
  - `cinematic_scale`: technical pass + dynamic contrast + `sub_share` + section contrast + `fiedler_connectivity` - loudness deviation penalty.
  - `experimental_novelty`: Jaccard signature novelty against founders + `unique_meters` + IOI entropy + harmonic diversity.
  - `unusual_math`: microtonal bonus + `unique_meters` + Euclidean pattern count + Frontier voice count + IOI entropy.

All evaluations and archive winners persist to `ledger.json` and `genotypes/*.genotype.json`.

## 4. Measured Evolutionary Campaigns (`16`-bar Controls)

Both campaigns completed with `failures = 0` under deterministic seeds:

| Campaign | Mode / Config | Evaluations | Archive | Winner (`lineage`, gen) | Archive Score | Observed Traits |
|---|---|---:|---|---|---:|---|
| `runs/evo-composer-adaptive-01` | `adaptive`, 4 gens x pop 12 (`seed=202612`) | 48 | `grounded_quality` | `gen02-m05` (`afterhours`, g2) | `3.5311` | `stagn=0.0855`, `coh=0.395`, `dyn=26.35 dB` |
| `runs/evo-composer-adaptive-01` | `adaptive`, 4 gens x pop 12 (`seed=202612`) | 48 | `cinematic_scale` | `gen04-m09` (`afterhours`, g4) | `4.0477` | `dyn=26.32 dB`, `sub=0.331`, `loud=-15.78 dBFS` |
| `runs/evo-composer-adaptive-01` | `adaptive`, 4 gens x pop 12 (`seed=202612`) | 48 | `experimental_novelty` | `gen04-m03` (`colossusxnocturne`, g4) | `3.1711` | `stagn=0.0000`, `4` meters, `12` roles |
| `runs/evo-composer-adaptive-01` | `adaptive`, 4 gens x pop 12 (`seed=202612`) | 48 | `unusual_math` | `gen03-m03` (`kinetic`, g3) | `2.9777` | `stagn=0.0070`, `fiedler=0.598`, `4` meters |
| `runs/evo-composer-exploratory-01` | `exploratory`, 3 gens x pop 10 (`seed=202699`) | 30 | `grounded_quality` | `gen03-m08` (`afterhoursxafterhoursxmonolith`, g3) | `3.6844` | `stagn=0.0443`, `dyn=28.86 dB`, `sub=0.398` |
| `runs/evo-composer-exploratory-01` | `exploratory`, 3 gens x pop 10 (`seed=202699`) | 30 | `cinematic_scale` | `gen03-m08` (`afterhoursxafterhoursxmonolith`, g3) | `4.3938` | `dyn=28.86 dB`, `sub=0.398`, `fiedler=0.487` |
| `runs/evo-composer-exploratory-01` | `exploratory`, 3 gens x pop 10 (`seed=202699`) | 30 | `experimental_novelty` | `gen02-x05` (`kineticxmonolith`, g2) | `2.9161` | `stagn=0.0083`, `sub=0.449`, `4` meters |
| `runs/evo-composer-exploratory-01` | `exploratory`, 3 gens x pop 10 (`seed=202699`) | 30 | `unusual_math` | `gen03-m07` (`nocturnexcolossus`, g3) | `3.9389` | `microtonal=true` (`+/-25c`), `WavePacket+fx`, `coh=0.468`, `3` meters |

Signal/symbolic archive scores above are proxy measurements computed on 16-bar 16 kHz renders; full double-length 48 kHz listening validation is performed separately.
