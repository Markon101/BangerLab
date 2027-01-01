use bangerlab::{
    afterglow::{self, AfterglowOptions, AfterglowStyle},
    analysis, atlas,
    band::EnsembleStyle,
    check_rate,
    civilization::{self, Civilization, EnvironmentProfile, PerformanceRequest},
    composer_evo::{self, ComposerGenotype, GroundingMode},
    crosstalk::{self, CrosstalkOptions},
    desk::{self, DeskOptions},
    dsp::{Instrument, Kind, Stereo, Voice},
    evolve, export,
    foundry::{self, CurriculumStage, DatasetManifest, GenerativeRecipe},
    frontier,
    graph::Patch,
    living_math::{self, CouplingConfig, LivingMathOptions, MorphMode},
    load_json,
    modular::{
        self,
        ember::ecology::{CarryPolicy, PlasticityMode},
        ModularGraph, PersistentWorld,
    },
    music::{self, nca, variation, voices, ComposeOptions, Composer, PhraseSearch, Pitch, Score},
    neural::{Model, WaveBank},
    oracle::{self, CandidateItem, FeedbackLabel, PreferenceLedger, RatingRecord},
    render::{self, Sink},
    require, save_json,
    unified_graph::{self, NodeCapability, UnifiedGraphSpec},
    Result, SCHEMA,
};
use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::{ser::Serializer, Serialize};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Parser)]
#[command(version, about = "BangerLab Genesis — Evolution has a sound.")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Move harmonics of pitched stems in an exported bundle. Optionally add a synth.
    Scatter {
        bundle: PathBuf,
        /// Comma-separated track names. The first drives the optional synth.
        #[arg(long, value_delimiter = ',', required = true)]
        tracks: Vec<String>,
        /// Process the complete raw bundle including its tail (up to 10 million frames).
        #[arg(long, conflicts_with_all = ["start_bar", "bars"])]
        whole_song: bool,
        /// Zero-based first bar.
        #[arg(long, default_value_t = 0)]
        start_bar: u32,
        #[arg(long, default_value_t = 8)]
        bars: u32,
        /// Stereo travel of the overtones, 0..1.
        #[arg(long, default_value_t = 0.9)]
        width: f32,
        /// Motion rate multiplier, 0..4. Zero freezes the positions.
        #[arg(long, default_value_t = 1.0)]
        speed: f32,
        /// Additive octave-down layer, 0..1.
        #[arg(long, default_value_t = 0.0)]
        synth: f32,
        /// Interpolate from narrow pulse to detuned saw, 0..1.
        #[arg(long, default_value_t = 0.55)]
        morph: f32,
        /// Open and close the effect across the selected passage.
        #[arg(long)]
        arc: bool,
        #[arg(long)]
        out: PathBuf,
    },
    /// Compose Borrowed Light, a 128-bar narrative variation on Prism Relay.
    Story {
        #[arg(long, default_value_t = 8173)]
        seed: u64,
        /// Restore the rhythm section at the first apparent climax.
        #[arg(long)]
        full_first: bool,
        #[arg(long)]
        out: PathBuf,
    },
    /// Compose, render, and export a new score bundle.
    Generate {
        #[command(flatten)]
        compose: CompositionArgs,
        #[command(flatten)]
        render: RenderArgs,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        no_stems: bool,
    },
    /// Write a versioned symbolic score JSON.
    Compose {
        #[command(flatten)]
        compose: CompositionArgs,
        #[arg(long)]
        out: PathBuf,
    },
    /// Shape ensemble expression and stereo percussion from a tension score.
    Orchestrate {
        score: PathBuf,
        #[arg(long, default_value_t = 0.75)]
        expression: f32,
        #[arg(long, default_value_t = 0.75)]
        rhythm: f32,
        /// Use rising chord-tone bells in place of the alternating hats.
        #[arg(long)]
        bells: bool,
        #[arg(long)]
        out: PathBuf,
    },
    /// Write an approach and delayed resolution at peaks and returns.
    Tension {
        score: PathBuf,
        /// Target height from 0 (chord tones only) to 1.
        #[arg(long, default_value_t = 0.75)]
        amount: f32,
        /// Resolution delay in ticks after arrival (240..=1440).
        #[arg(long, default_value_t = 720)]
        delay: u32,
        #[arg(long, default_value = "flue_organ")]
        voice: String,
        #[arg(long, default_value_t = 0.48)]
        gain: f32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Recall an earlier motif in another voice at later peaks and returns.
    Reprise {
        score: PathBuf,
        #[arg(long)]
        source: String,
        /// First source bar, counting from zero.
        #[arg(long, default_value_t = 0)]
        start_bar: u32,
        #[arg(long, default_value_t = 2)]
        bars: u32,
        /// Instrument kind or preset JSON path.
        #[arg(long, default_value = "formant")]
        voice: String,
        /// Also recall the theme at half speed during breaks before the climax.
        #[arg(long)]
        bridge: bool,
        #[arg(long, default_value_t = 0.68)]
        gain: f32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Trade three-note motifs and compose pickups between two players.
    Dialogue {
        score: PathBuf,
        #[arg(long)]
        lead: String,
        #[arg(long)]
        partner: String,
        /// Probability of trying an exchange per bar.
        #[arg(long, default_value_t = 0.4)]
        density: f32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Shape ensemble dynamics around a lead and a responding player.
    Ensemble {
        score: PathBuf,
        #[arg(long)]
        lead: String,
        #[arg(long)]
        partner: String,
        #[arg(long, default_value_t = 0.75)]
        strength: f32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Add melodic replies, phrase recalls or long bass gestures to a saved score.
    Vary {
        score: PathBuf,
        #[arg(long, required_unless_present_any = ["long_bass", "key_strength", "reply_to"])]
        memory: bool,
        /// Add Orbit replies inside rests of this pitched track.
        #[arg(long)]
        reply_to: Option<String>,
        /// Ticks to leave free of reply gates before each section ends (960 per quarter).
        #[arg(long, requires = "reply_to", default_value_t = 1920)]
        reply_reserve: u32,
        #[arg(long)]
        long_bass: bool,
        #[command(flatten)]
        key: KeyArgs,
        #[arg(long)]
        out: PathBuf,
    },
    /// Inspect warmup and song updates over the harmony and form of a saved score.
    NcaTrace {
        score: PathBuf,
        #[command(flatten)]
        nca: NcaArgs,
        /// Number of song updates to include after the warmup.
        #[arg(long, default_value_t = 48)]
        steps: usize,
        #[arg(long)]
        out: PathBuf,
    },
    /// Render a saved symbolic score.
    Render {
        score: PathBuf,
        #[command(flatten)]
        voices: VoiceArgs,
        #[command(flatten)]
        gates: GateArgs,
        #[command(flatten)]
        render: RenderArgs,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        no_stems: bool,
    },
    /// Audition a voice or typed patch as stereo float WAV.
    Synth {
        /// Built-in name, preset path, or "random" for a seeded catalog draw.
        #[arg(long, conflicts_with = "patch")]
        instrument: Option<String>,
        #[arg(long)]
        patch: Option<PathBuf>,
        #[arg(long, default_value = "A3")]
        note: String,
        #[arg(long, default_value_t = 0)]
        cents: i16,
        /// Strike velocity for a pitched voice.
        #[arg(long, default_value_t = 111, value_parser = clap::value_parser!(u8).range(1..=127), conflicts_with = "patch")]
        velocity: u8,
        #[arg(long, default_value_t = 3.0)]
        duration: f32,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long)]
        out: PathBuf,
    },
    /// Validate a patch and report its executable domains and timing.
    Patch {
        #[command(subcommand)]
        action: PatchAction,
    },
    /// Run bounded quality-diversity search and export its lineage and patches.
    Evolve {
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 32)]
        population: usize,
        #[arg(long, default_value_t = 24)]
        generations: usize,
        #[arg(long, default_value_t = 110.0)]
        hz: f32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Analyze WAV acoustics or summarize a symbolic score.
    Analyze { source: PathBuf },
    /// Time the in-memory arrangement renderer in release builds.
    Bench {
        #[command(flatten)]
        compose: CompositionArgs,
        #[arg(long, default_value = "1,2,4,6,8")]
        threads: String,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 8192)]
        slab: usize,
        #[arg(long, default_value_t = 5)]
        repeats: usize,
        #[arg(long, default_value_t = 96)]
        memory_mib: usize,
    },
    /// Run a bounded reproducible research experiment.
    Experiment {
        #[command(subcommand)]
        action: Experiment,
    },
    /// Run the opt-in mathematical synthesis laboratory.
    Math {
        #[command(subcommand)]
        action: MathAction,
    },
    /// Automated acoustic/structural evaluation, equation audit, and active audition curation.
    Oracle {
        #[command(subcommand)]
        action: OracleAction,
    },
    /// Provenance-preserving synthetic music, counterfactual, and conditioning datasets.
    Foundry {
        #[command(subcommand)]
        action: FoundryAction,
    },
    /// Comparative musicology, pitch-graph Laplacian topology, and inverse spectral synthesis.
    Atlas {
        #[command(subcommand)]
        action: AtlasAction,
    },
    /// Emergent evolutionary composition genotypes, structural search, and rendering.
    Genome {
        #[command(subcommand)]
        action: GenomeAction,
    },
    /// Universal modular runtime, self-describing catalog, and persistent controller worlds (Core v1).
    Modular {
        #[command(subcommand)]
        action: ModularAction,
    },
    /// Autonomous 3D acoustic world and spectral mixing desk for an exported bundle.
    Desk {
        bundle: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 0.72)]
        carve: f32,
        #[arg(long, default_value_t = 0.75)]
        space: f32,
        #[arg(long, default_value_t = 0.45)]
        scatter: f32,
        #[arg(long, default_value_t = 0.35)]
        chamber: f32,
        #[arg(long)]
        no_binaural: bool,
        #[arg(long, default_value_t = 0.90)]
        target_peak: f32,
    },
    /// Closed-loop sound-to-score compositional ecology (AFG-01).
    Afterglow {
        /// Let the lead answer the repeated coda figure and thin the final chord.
        #[arg(long)]
        coda_answer: bool,
        #[command(flatten)]
        voices: VoiceArgs,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 32)]
        bars: u32,
        #[arg(long)]
        root: Option<String>,
        #[arg(long, value_enum, default_value_t = AfterglowStyle::Velvet)]
        style: AfterglowStyle,
        #[arg(long, default_value_t = 0.90)]
        listen_coupling: f32,
        #[arg(long, default_value_t = 0.50)]
        weirdness: f32,
        #[arg(long, default_value_t = 0.82)]
        sustain: f32,
        #[arg(long, default_value_t = 0.78)]
        space: f32,
        #[arg(long, default_value_t = 0.75)]
        desk: f32,
        #[arg(long, default_value_t = 0.48)]
        scatter: f32,
        #[arg(long, default_value_t = 0.45)]
        chamber: f32,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long)]
        no_binaural: bool,
        #[arg(long)]
        no_stems: bool,
    },
    /// Beat-level competing band ecology with live causal audio-to-score feedback (AFG-02).
    Crosstalk {
        #[command(flatten)]
        band: BandArgs,
        /// Borrow motifs from this saved civilization without updating it.
        #[arg(long)]
        recall_from: Option<PathBuf>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 32)]
        bars: u32,
        #[arg(long)]
        root: Option<String>,
        /// Select a fixed ensemble or draw one from the song seed.
        #[arg(long, value_parser = ensemble_values(), default_value = "velvet-band")]
        ensemble: String,
        #[arg(long, default_value_t = 0.78)]
        competition: f32,
        #[arg(long, default_value_t = 0.92)]
        listen_coupling: f32,
        #[arg(long, default_value_t = 0.50)]
        weirdness: f32,
        #[arg(long, default_value_t = 0.65)]
        density: f32,
        #[arg(long, default_value_t = 0.78)]
        space: f32,
        #[arg(long, default_value_t = 0.76)]
        desk: f32,
        #[arg(long, default_value_t = 0.48)]
        scatter: f32,
        #[arg(long, default_value_t = 0.45)]
        chamber: f32,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long)]
        no_binaural: bool,
        #[arg(long)]
        no_stems: bool,
    },
    /// Persistent musical civilizations linking Crosstalk ensembles to EmberEcology memory (Frontier 1).
    Civilization {
        #[command(subcommand)]
        action: CivilizationAction,
    },
    /// Cross-coupled Living Mathematics orchestra (Sethares, Wasserstein, Sabra proxy, Kuramoto) (Frontier 2).
    Orchestra {
        #[command(subcommand)]
        action: OrchestraAction,
    },
    /// Typed multirate unified musical event & signal graph IR and runtime (Frontier 3).
    UnifiedGraph {
        #[command(subcommand)]
        action: UnifiedGraphAction,
    },
    /// List bundled genre IDs.
    Genres,
    /// Print versioned instrument presets.
    Instruments,
}

#[derive(Subcommand)]
enum CivilizationAction {
    /// Create a persistent founder musical civilization linked to an EmberEcology.
    Create {
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        name: Option<String>,
        /// Select a fixed ensemble or draw one from the song seed.
        #[arg(long, value_parser = ensemble_values(), default_value = "velvet-band")]
        ensemble: String,
        #[arg(long, value_enum, default_value_t = EnvironmentProfile::GlassChamber)]
        env: EnvironmentProfile,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
    /// Perform a coupled Crosstalk + EmberEcology session and commit bounded memory updates.
    Perform {
        #[command(flatten)]
        band: BandArgs,
        /// Borrow prior motifs. Defaults on with --full-band.
        #[arg(long, num_args=0..=1, default_missing_value="true")]
        recall: Option<bool>,
        #[arg(long)]
        dir: PathBuf,
        #[arg(long)]
        id: Option<String>,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 16)]
        bars: u32,
        #[arg(long, value_enum, default_value_t = CarryPolicy::ReservoirOnly)]
        carry: CarryPolicy,
        #[arg(long, value_enum, default_value_t = PlasticityMode::Weights)]
        plasticity: PlasticityMode,
        #[arg(long, default_value_t = 1.0)]
        gap_s: f64,
        #[arg(long)]
        no_stems: bool,
        #[arg(long)]
        no_learn: bool,
        /// Replay safely without double-learning when --id already exists in chronicle.jsonl.
        #[arg(long)]
        idempotent: bool,
    },
    /// Branch a persisted civilization into a descendant lineage under a target acoustic environment.
    Branch {
        #[arg(long)]
        from: PathBuf,
        #[arg(long)]
        to: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, value_enum)]
        env: Option<EnvironmentProfile>,
        /// Optional lineage metadata seed tag (branch ancestry deterministically inherits parent founder_seed).
        #[arg(long)]
        seed: Option<u64>,
    },
    /// Transmit salient motifs and bounded relational norms from donor to receiver civilization.
    Transmit {
        #[arg(long)]
        donor: PathBuf,
        #[arg(long)]
        receiver: PathBuf,
        #[arg(long, default_value_t = 0.5)]
        rate: f64,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
    },
    /// Compare two saved civilization lineages across motif, relational, regime, and acoustic metrics.
    Compare {
        #[arg(long)]
        a: PathBuf,
        #[arg(long)]
        b: PathBuf,
    },
    /// Open and cryptographically verify a saved civilization checkpoint and its chronicle.
    Status {
        #[arg(long)]
        dir: PathBuf,
    },
    /// Run the controlled Frontier 1 Musical Civilization study (founder, zero-memory control, branching, transmission).
    Study {
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
}

#[derive(Subcommand)]
enum OrchestraAction {
    /// Render stereo audio, time-series trace, and manifest from the Living Mathematics orchestra.
    Render {
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 2026_0502)]
        seed: u64,
        #[arg(long, default_value_t = 16)]
        bars: u16,
        /// Root MIDI key (36..=72) or pitch name such as D3 (default D3 / 50).
        #[arg(long)]
        root: Option<String>,
        /// Tempo in BPM (40..=220).
        #[arg(long, default_value_t = 116.0)]
        tempo: f64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        /// Enable Sethares/Plomp-Levelt adaptive microtonal tuning.
        #[arg(
            long,
            default_value_t = true,
            num_args = 0..=1,
            default_missing_value = "true",
            action = clap::ArgAction::Set
        )]
        sethares: bool,
        /// Enable 1D Wasserstein optimal-transport spectral portamento (false = linear crossfade control).
        #[arg(
            long,
            default_value_t = true,
            num_args = 0..=1,
            default_missing_value = "true",
            action = clap::ArgAction::Set
        )]
        wasserstein: bool,
        /// Enable reduced-order 16-shell helical Sabra turbulence modulation proxy.
        #[arg(
            long,
            default_value_t = true,
            num_args = 0..=1,
            default_missing_value = "true",
            action = clap::ArgAction::Set
        )]
        sabra: bool,
        /// Enable 5-musician Kuramoto entrainment groove engine.
        #[arg(
            long,
            default_value_t = true,
            num_args = 0..=1,
            default_missing_value = "true",
            action = clap::ArgAction::Set
        )]
        kuramoto: bool,
        /// Coupling weight: Sabra turbulence bursts -> Kuramoto coupling loosening (0..=1).
        #[arg(long, default_value_t = 0.78)]
        sabra_to_kuramoto: f64,
        /// Coupling weight: Kuramoto desync -> Sethares sensory roughness (0..=1).
        #[arg(long, default_value_t = 0.85)]
        kuramoto_to_sethares: f64,
        /// Coupling weight: live ModalChamber resonant modes -> Sethares tuning scale (0..=1).
        #[arg(long, default_value_t = 0.42)]
        chamber_to_sethares: f64,
        /// Coupling weight: tension memory -> Wasserstein spectral portamento (0..=1).
        #[arg(long, default_value_t = 0.80)]
        tension_to_wasserstein: f64,
        /// Tonal anchor preservation strength for unison/fifth/octave (0..=1).
        #[arg(long, default_value_t = 0.65)]
        anchor_strength: f64,
        /// Base Sabra turbulence Reynolds forcing drive (0..=1).
        #[arg(long, default_value_t = 0.55)]
        reynolds_drive: f64,
        /// Kuramoto external pulse grounding strength (0..=1).
        #[arg(long, default_value_t = 0.72)]
        groove_grounding: f64,
        /// Disable all cross-coupling weights (sets all coupling weights to 0.0).
        #[arg(long)]
        no_coupling: bool,
    },
    /// Run the 6-condition matched-seed Living Mathematics ablation suite.
    Ablation {
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 2026_0502)]
        seed: u64,
        #[arg(long, default_value_t = 16)]
        bars: u16,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
}

#[derive(Subcommand)]
enum UnifiedGraphAction {
    /// Run the closed-loop (or --open-loop counterfactual) multirate unified graph vertical slice demo.
    Demo {
        #[arg(long)]
        out: Option<PathBuf>,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        /// Use delay_gain=0.0 for the matched open-loop counterfactual control.
        #[arg(long)]
        open_loop: bool,
    },
    /// Load and validate/compile a UnifiedGraphSpec JSON file, printing structured GraphDiagnostic JSON.
    Validate {
        spec_json: PathBuf,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
    },
    /// Compile a UnifiedGraphSpec JSON and inspect nodes, stages, digest, capabilities, and causal paths.
    Inspect {
        spec_json: PathBuf,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        /// Query nodes declaring this capability (e.g. math_kernel, feedback_breaker, causal_delay, dsp_voice).
        #[arg(long)]
        capability: Option<String>,
        /// Source node ID for causal path tracing (requires --to).
        #[arg(long, requires = "to")]
        from: Option<String>,
        /// Target node ID for causal path tracing (requires --from).
        #[arg(long, requires = "from")]
        to: Option<String>,
    },
}

#[derive(Subcommand)]
enum PatchAction {
    Validate {
        path: PathBuf,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
    Inspect {
        path: PathBuf,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
}

#[derive(Subcommand)]
enum ModularAction {
    /// Print the machine-readable catalog of all registered modules, ports, and parameters.
    Catalog,
    /// Export a built-in modular JSON graph preset (`self-reg-synth`, `self-reg-open`, `ember-pulse`).
    Preset {
        name: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Validate a modular JSON graph and report execution order, causal delays, and costs.
    Validate {
        path: PathBuf,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
    },
    /// Automatically connect compatible typed module ports and write the wired JSON graph.
    AutoWire {
        path: PathBuf,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Create, run, resume, control, and inspect a persistent modular world.
    World {
        #[command(subcommand)]
        action: WorldAction,
    },
    /// Project Ember (Phase 2): reservoirs, 64-partial network, tiny JEPA predictor, evolution & 5-condition study.
    Ember {
        #[command(subcommand)]
        action: EmberAction,
    },
}

#[derive(Subcommand)]
enum EmberAction {
    /// Run the full 5-condition (+ diagnostic 4b & matched-budget random control 5b) Project Ember study.
    Study {
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 16.0)]
        seconds: f64,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        /// Equal evaluation budget for evolutionary search and random-topology control.
        #[arg(long, default_value_t = 20)]
        budget: usize,
        /// Multi-step latent rollout consistency horizon K (EMBER-06).
        #[arg(long, default_value_t = 8)]
        predictor_horizon: usize,
        /// Reward profile: `perceptual-v2` (EMBER-07) or `legacy-v1`.
        #[arg(long, default_value = "perceptual-v2")]
        reward_profile: String,
    },
    /// Phase 3 (ECO-01..03): Persistent musical ecology across full compositions & sessions.
    Ecology {
        #[command(subcommand)]
        action: EcologyAction,
    },
}

#[derive(Subcommand)]
enum EcologyAction {
    /// Initialize a persistent Ember ecology world from the reference coupled founder topology.
    Create {
        dir: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
    /// Perform a full BangerLab symbolic Score JSON inside a persistent ecology and commit plasticity.
    Perform {
        dir: PathBuf,
        #[arg(long)]
        score: PathBuf,
        #[arg(long)]
        performance_id: Option<String>,
        #[arg(long, value_enum, default_value_t = modular::ember::ecology::PlasticityMode::Weights)]
        plasticity: modular::ember::ecology::PlasticityMode,
        #[arg(long, value_enum, default_value_t = modular::ember::ecology::CarryPolicy::Reset)]
        carry: modular::ember::ecology::CarryPolicy,
        #[arg(long, default_value_t = 0.0)]
        gap_seconds: f64,
        #[arg(long)]
        max_seconds: Option<f64>,
        #[arg(long)]
        out_wav: Option<PathBuf>,
    },
    /// Clone an existing persistent ecology into a new independent branch preserving lineage.
    Branch {
        src: PathBuf,
        dst: PathBuf,
        #[arg(long)]
        name: Option<String>,
    },
    /// Inspect a persistent ecology's lineage, founder displacement, plasticity, and learner status.
    Status { dir: PathBuf },
    /// Compare two saved ecologies read-only on cloned checkpoints over an identical Score JSON.
    Compare {
        dir_a: PathBuf,
        dir_b: PathBuf,
        #[arg(long)]
        score: PathBuf,
        #[arg(long, value_enum, default_value_t = modular::ember::ecology::CarryPolicy::Reset)]
        carry: modular::ember::ecology::CarryPolicy,
        #[arg(long)]
        max_seconds: Option<f64>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Run the full 7-arm ECO-01 controlled musical history & identity-retrieval study (E0..E6).
    Study {
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 8.0)]
        conditioning_seconds: f64,
        #[arg(long, default_value_t = 12.0)]
        probe_seconds: f64,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
    },
}

#[derive(Subcommand)]
enum WorldAction {
    /// Initialize a persistent modular world from a JSON graph.
    Create {
        dir: PathBuf,
        #[arg(long)]
        graph: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
    /// Run or resume a persistent modular world deterministically and save an atomic checkpoint.
    Run {
        dir: PathBuf,
        #[arg(long, default_value_t = 6.0)]
        seconds: f64,
        /// Exact frame count (overrides --seconds when specified).
        #[arg(long)]
        frames: Option<u64>,
        #[arg(long)]
        out_wav: Option<PathBuf>,
    },
    /// Queue a validated live parameter adjustment into the world's durable event journal.
    Control {
        dir: PathBuf,
        #[arg(long)]
        node: String,
        #[arg(long)]
        param: String,
        #[arg(long)]
        value: f32,
        /// Optional exact frame boundary (>= current world frame; defaults to immediate next block).
        #[arg(long)]
        at_frame: Option<u64>,
        #[arg(long)]
        note: Option<String>,
    },
    /// Inspect persistent world state, frame counter, queued events, and last telemetry.
    Status { dir: PathBuf },
}

#[derive(Subcommand)]
enum Experiment {
    /// Compare a fitted neural readout with unfitted and sinusoidal controls.
    Neural {
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
}

#[derive(Subcommand)]
enum MathAction {
    /// Render and evaluate the first mathematical synthesis studies.
    Demo {
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Render and evaluate Frontier v2 (cascade, wave-packet field, spectral curve).
    Frontier2 {
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Validate a serialized mathematical equation.
    Validate {
        path: PathBuf,
        #[arg(long, default_value_t = 110.0)]
        hz: f64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
    },
    /// Render a serialized mathematical equation.
    Render {
        path: PathBuf,
        #[arg(long, default_value_t = 110.0)]
        hz: f64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 6.0)]
        duration: f32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Score an agent-authored equation with the same two-pitch evaluator as search.
    Evaluate { path: PathBuf },
    /// Evolve equation structure and connections under a fixed scoring budget.
    Evolve {
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 256)]
        budget: usize,
        /// Draw independent mutations of the starting equation as a control.
        #[arg(long)]
        independent: bool,
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum OracleAction {
    /// Evaluate a WAV recording or symbolic JSON score.
    Evaluate { path: PathBuf },
    /// Run held-out multi-register + 2x oversampled alias audit on an equation JSON.
    AuditEquation { path: PathBuf },
    /// Measure structural and spectral survival between a conditioning WAV and downstream output.
    CompareConditioning {
        source_wav: PathBuf,
        downstream_wav: PathBuf,
    },
    /// Record a minimal-friction human preference label in a persistent ledger.
    Rate {
        #[arg(long)]
        ledger: PathBuf,
        #[arg(long)]
        artifact: String,
        #[arg(long, value_enum)]
        label: FeedbackLabel,
        #[arg(long, default_value = "default")]
        rater: String,
        #[arg(long)]
        notes: Option<String>,
        #[arg(long)]
        wav: Option<PathBuf>,
    },
    /// Select a small diverse/informative audition batch using Bayesian active learning.
    Curate {
        #[arg(long)]
        pool: PathBuf,
        #[arg(long)]
        ledger: Option<PathBuf>,
        #[arg(long, default_value_t = 4)]
        count: usize,
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum FoundryAction {
    /// Generate a provenance-tracked synthetic or counterfactual dataset.
    Generate {
        #[arg(long, value_enum)]
        stage: CurriculumStage,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 48000)]
        rate: u32,
        #[arg(long, default_value_t = 12)]
        count: usize,
        #[arg(long)]
        render_audio: bool,
        #[arg(long)]
        out: PathBuf,
    },
    /// Deterministically recreate audio from a saved Foundry recipe JSON.
    Replay {
        recipe: PathBuf,
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum AtlasAction {
    /// Recover compact SpectralCurve parameters from a WAV recording.
    InvertSpectrum {
        wav: PathBuf,
        #[arg(long)]
        out_wav: Option<PathBuf>,
    },
    /// Compute pitch-class graph Laplacian eigenvalues and transition topology on a Score JSON.
    Topology { score: PathBuf },
}

#[derive(Subcommand)]
enum GenomeAction {
    /// Export the founding compositional genotypes extracted from established composers.
    Founders {
        #[arg(long)]
        out: PathBuf,
    },
    /// Execute a serialized ComposerGenotype JSON into a symbolic Score JSON.
    Compose {
        genotype: PathBuf,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 16)]
        bars: u32,
        #[arg(long, default_value = "cinematic:0.8,hyperpop:0.6")]
        genre: String,
        #[arg(long)]
        genre_dir: Option<PathBuf>,
        #[arg(long, default_value_t = 0.65)]
        creativity: f32,
        #[arg(long)]
        root: Option<String>,
        #[command(flatten)]
        gates: GateArgs,
        #[arg(long)]
        out: PathBuf,
    },
    /// Compose and render a full audio/MIDI bundle from a serialized ComposerGenotype JSON.
    Render {
        genotype: PathBuf,
        #[arg(long, default_value_t = 1729)]
        seed: u64,
        #[arg(long, default_value_t = 16)]
        bars: u32,
        #[arg(long, default_value = "cinematic:0.8,hyperpop:0.6")]
        genre: String,
        #[arg(long)]
        genre_dir: Option<PathBuf>,
        #[arg(long, default_value_t = 0.65)]
        creativity: f32,
        #[arg(long)]
        root: Option<String>,
        #[command(flatten)]
        gates: GateArgs,
        #[command(flatten)]
        render: RenderArgs,
        #[arg(long)]
        out: PathBuf,
        #[arg(long)]
        no_stems: bool,
    },
    /// Run bounded multi-objective structural evolution over compositional genotypes.
    Evolve {
        #[arg(long, value_enum, default_value_t = GroundingMode::Adaptive)]
        mode: GroundingMode,
        #[arg(long, default_value_t = 4)]
        generations: usize,
        #[arg(long, default_value_t = 12)]
        population: usize,
        #[arg(long, default_value_t = 202612)]
        seed: u64,
        #[arg(long)]
        out: PathBuf,
    },
}

fn ensemble_values() -> clap::builder::PossibleValuesParser {
    let names = EnsembleStyle::value_variants()
        .iter()
        .filter_map(ValueEnum::to_possible_value)
        .chain(std::iter::once(clap::builder::PossibleValue::new("random")));
    clap::builder::PossibleValuesParser::new(names)
}

fn resolve_ensemble(name: &str, seed: u64) -> Result<EnsembleStyle> {
    if name == "random" {
        Ok(voices::ensemble(seed))
    } else {
        Ok(EnsembleStyle::from_str(name, false)?)
    }
}

#[derive(Args)]
struct BandArgs {
    #[command(flatten)]
    voices: VoiceArgs,
    /// Enable phrase preservation, living math, partial motion and the conductor.
    #[arg(long)]
    full_band: bool,
    /// Preserve interval shapes when shifting to a chamber peak.
    #[arg(long, num_args=0..=1, default_missing_value="true")]
    preserve_contour: Option<bool>,
    /// Adaptive tuning, groove, turbulence and spectral replies (0..1).
    #[arg(long)]
    living_math: Option<f64>,
    /// Quote an earlier four-note phrase with its rhythm during a later handoff.
    #[arg(long)]
    signature_return: bool,
    /// Repeat one distinctive first-half phrase in two later thefts with sparser backing.
    #[arg(long, conflicts_with = "signature_return")]
    signature_refrain: bool,
    /// Shape each spectral answer by prior space and accent spacing. Gain becomes a ceiling.
    #[arg(long)]
    adaptive_reply: bool,
    /// Spectral reply scale, 0..6 (default 1, adaptive ceiling 3). Zero mutes only replies.
    #[arg(long)]
    reply_gain: Option<f32>,
    /// Independent upper partial motion on the spectral replies (0..1).
    #[arg(long)]
    partial_motion: Option<f64>,
    /// Causal beat, bar and four-bar adjustments (0..1).
    #[arg(long)]
    conductor: Option<f32>,
}

impl BandArgs {
    fn resolve(&self, seed: u64) -> Result<crosstalk::BandFeatures> {
        let mut f = if self.full_band {
            crosstalk::BandFeatures::full()
        } else {
            crosstalk::BandFeatures::default()
        };
        f.voice_seed = self.voices.seed(seed);
        f.preserve_contour = self.preserve_contour.unwrap_or(f.preserve_contour);
        f.living_math = self.living_math.unwrap_or(f.living_math);
        f.partial_motion = self.partial_motion.unwrap_or(if f.living_math > 0.0 {
            f.partial_motion
        } else {
            0.0
        });
        f.conductor = self.conductor.unwrap_or(f.conductor);
        f.signature_return = self.signature_return;
        f.signature_refrain = self.signature_refrain;
        f.adaptive_reply = self.adaptive_reply;
        f.reply_gain = self.reply_gain;
        f.validate()?;
        Ok(f)
    }
}

#[derive(Args)]
struct VoiceArgs {
    /// Draw compatible pitched presets once per track, using the song seed.
    #[arg(long)]
    random_voices: bool,
    /// Choose a separate voice seed. Implies --random-voices.
    #[arg(long)]
    voice_seed: Option<u64>,
}

impl VoiceArgs {
    fn seed(&self, song: u64) -> Option<u64> {
        self.voice_seed.or(self.random_voices.then_some(song))
    }

    fn apply(&self, score: &mut Score) -> Result<()> {
        if let Some(seed) = self.seed(score.seed) {
            score.validate()?;
            voices::randomize(&mut score.tracks, seed);
            score.validate()?;
        }
        Ok(())
    }
}

#[derive(Args)]
struct CompositionArgs {
    #[command(flatten)]
    voices: VoiceArgs,
    #[arg(long, default_value_t = 1729)]
    seed: u64,
    #[arg(long, default_value_t = 16)]
    bars: u32,
    #[arg(long, default_value = "cinematic:0.8,hyperpop:0.6")]
    genre: String,
    #[arg(long)]
    genre_dir: Option<PathBuf>,
    #[arg(long, default_value_t = 0.65)]
    creativity: f32,
    #[arg(long)]
    root: Option<String>,
    #[command(flatten)]
    gates: GateArgs,
    #[arg(long, value_enum, default_value_t = Method::Phrase)]
    composer: Method,
    /// Undertow only. Influence of held notes on form and reharmonization (0..1).
    #[arg(long)]
    coupling: Option<f32>,
    /// Undertow only. Length of the lead's held syllables (0..1).
    #[arg(long)]
    sustain: Option<f32>,
    /// Undertow only. Write bar decisions before optional score edits.
    #[arg(long)]
    undertow_trace: Option<PathBuf>,
    /// Recall earlier melody figures. Enabled by default for Afterhours.
    #[arg(long)]
    memory: bool,
    /// Tune existing sub impacts and add a held rumble where the score has room for it.
    #[arg(long)]
    long_bass: bool,
    #[command(flatten)]
    nca: NcaArgs,
    #[command(flatten)]
    key: KeyArgs,
}

#[derive(Args)]
struct KeyArgs {
    /// Pull melody targets toward the key, from 0 (original) to 1 (all targets).
    #[arg(long)]
    key_strength: Option<f32>,
    /// Pitched track to adjust. Repeat for more tracks. Defaults to the main melody.
    #[arg(long, requires = "key_strength")]
    key_track: Vec<String>,
}

impl KeyArgs {
    fn apply(&self, score: &mut Score) -> Result<usize> {
        self.key_strength.map_or(Ok(0), |strength| {
            variation::adjust_key(score, strength, &self.key_track)
        })
    }
}

#[derive(Args)]
struct NcaArgs {
    /// Reset the NCA to its warmed opening state at section boundaries.
    #[arg(long)]
    nca_reset_sections: bool,
    /// Run this many silent NCA updates before the first bar.
    #[arg(long, default_value_t = 0)]
    nca_warmup_steps: usize,
    /// Precompute this many song updates before decoding the lead.
    #[arg(long, default_value_t = 0)]
    nca_pregen_steps: usize,
    /// Number of NCA updates per bar.
    #[arg(long, default_value_t = nca::DEFAULT_STEPS_PER_BAR)]
    nca_steps_per_bar: usize,
    /// Read the end-of-bar state or the state for each note's step in the bar.
    #[arg(long, value_enum, default_value_t = nca::Readout::Bar)]
    nca_readout: nca::Readout,
}

impl NcaArgs {
    fn settings(&self) -> nca::Settings {
        nca::Settings {
            steps_per_bar: self.nca_steps_per_bar,
            warmup_steps: self.nca_warmup_steps,
            pregen_steps: self.nca_pregen_steps,
            readout: self.nca_readout,
        }
    }

    fn composer(&self) -> nca::ConfiguredNca {
        let mode = if self.nca_reset_sections {
            nca::Nca::ResetSections
        } else {
            nca::Nca::Carry
        };
        mode.with_settings(self.settings())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Method {
    Phrase,
    PhraseLegacy,
    Slingshot,
    Nocturne,
    Kinetic,
    Monolith,
    Afterhours,
    AfterhoursLegacy,
    Colossus,
    Undertow,
    Nca,
}

#[derive(Args)]
struct GateArgs {
    /// Set all pitched gates in ticks (960 per quarter).
    #[arg(long, conflicts_with = "gate_quantum")]
    fixed_gate: Option<u32>,
    /// Round pitched gate lengths to a tick grid, leaving onsets intact.
    #[arg(long)]
    gate_quantum: Option<u32>,
}

#[derive(Args)]
struct RenderArgs {
    #[arg(long, default_value_t = 48000)]
    rate: u32,
    #[arg(long, default_value_t = 2)]
    threads: usize,
    #[arg(long, default_value_t = 96)]
    memory_mib: usize,
    #[arg(long, default_value_t = 8192)]
    slab: usize,
}
impl From<RenderArgs> for render::Options {
    fn from(args: RenderArgs) -> Self {
        Self {
            rate: args.rate,
            threads: args.threads,
            memory_mib: args.memory_mib,
            slab: args.slab,
        }
    }
}
impl CompositionArgs {
    fn score(&self) -> Result<Score> {
        require(
            self.composer == Method::Nca
                || (!self.nca.nca_reset_sections
                    && self.nca.settings() == nca::Settings::default()),
            "NCA options require --composer nca",
        )?;
        require(
            self.composer == Method::Undertow
                || (self.coupling.is_none()
                    && self.sustain.is_none()
                    && self.undertow_trace.is_none()),
            "coupling, sustain and undertow-trace require --composer undertow",
        )?;
        let genre = music::blend(&self.genre, self.genre_dir.as_deref())?;
        let root = self.root.as_deref().map(parse_note).transpose()?;
        let options = ComposeOptions {
            seed: self.seed,
            bars: self.bars,
            genre,
            creativity: self.creativity,
            root,
        };
        let mut score = match self.composer {
            Method::Phrase => music::ExpressivePhrase.compose(options)?,
            Method::PhraseLegacy => PhraseSearch.compose(options)?,
            Method::Slingshot => music::atlas::Atlas::Slingshot.compose(options)?,
            Method::Nocturne => music::atlas::Atlas::Nocturne.compose(options)?,
            Method::Kinetic => music::atlas::Atlas::Kinetic.compose(options)?,
            Method::Monolith => music::atlas::Atlas::Monolith.compose(options)?,
            Method::Afterhours => music::atlas::Atlas::Afterhours.compose(options)?,
            Method::AfterhoursLegacy => music::atlas::Atlas::AfterhoursLegacy.compose(options)?,
            Method::Colossus => music::atlas::Atlas::Colossus.compose(options)?,
            Method::Undertow => {
                let mut composer = music::undertow::Undertow::default();
                if let Some(c) = self.coupling {
                    composer.coupling = c;
                }
                if let Some(s) = self.sustain {
                    composer.sustain = s;
                }
                let (score, trace) = composer.plan(options)?;
                if let Some(path) = &self.undertow_trace {
                    save_json(path, &trace)?;
                }
                score
            }
            Method::Nca => self.nca.composer().compose(options)?,
        };
        if self.composer != Method::Afterhours && (self.memory || self.long_bass) {
            score = variation::apply(&score, self.memory, self.long_bass)?.0;
        }
        self.key.apply(&mut score)?;
        score.set_gates(self.gates.fixed_gate, self.gates.gate_quantum)?;
        self.voices.apply(&mut score)?;
        Ok(score)
    }
}

fn parse_note(s: &str) -> Result<u8> {
    if let Ok(n) = s.parse::<u8>() {
        require(n < 128, "MIDI note must be 0..=127")?;
        return Ok(n);
    }
    let mut chars = s.chars();
    let pc = match chars.next().map(|c| c.to_ascii_uppercase()) {
        Some('C') => 0,
        Some('D') => 2,
        Some('E') => 4,
        Some('F') => 5,
        Some('G') => 7,
        Some('A') => 9,
        Some('B') => 11,
        _ => return Err("expected a MIDI key such as 57 or pitch name A3".into()),
    };
    let rest = chars.as_str();
    let (offset, octave) = if let Some(n) = rest.strip_prefix('#') {
        (1, n)
    } else if let Some(n) = rest.strip_prefix('b') {
        (-1, n)
    } else {
        (0, rest)
    };
    let octave = octave.parse::<i16>()?;
    let midi = (i32::from(octave) + 1) * 12 + pc + offset;
    require((0..128).contains(&midi), "pitch out of MIDI range")?;
    Ok(midi as u8)
}

fn instrument(arg: &str) -> Result<Instrument> {
    let obj = if let Ok(kind) =
        serde_json::from_value::<Kind>(serde_json::Value::String(arg.to_owned()))
    {
        Instrument::preset(kind)
    } else {
        load_json(Path::new(arg))?
    };
    obj.validate()?;
    Ok(obj)
}

#[derive(Serialize)]
struct BenchRow {
    requested_threads: usize,
    active_threads: usize,
    seconds: Vec<f64>,
    median_seconds: f64,
    realtime_multiple: f64,
    estimated_engine_memory_bytes: usize,
    raw_peak: f32,
    master_peak: f32,
}
struct Null;
impl Sink for Null {
    fn mix(&mut self, _: &[Stereo], _: &[Stereo]) -> Result<()> {
        Ok(())
    }
}

fn parse_node_capability(raw: &str) -> Result<NodeCapability> {
    let compact: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    match compact.as_str() {
        "scoresource" => Ok(NodeCapability::ScoreSource),
        "mathkernel" => Ok(NodeCapability::MathKernel),
        "dspvoice" => Ok(NodeCapability::DspVoice),
        "spectralobserver" => Ok(NodeCapability::SpectralObserver),
        "causaldelay" => Ok(NodeCapability::CausalDelay),
        "memoryslot" => Ok(NodeCapability::MemorySlot),
        "unitconvert" => Ok(NodeCapability::UnitConvert),
        "rateconvert" => Ok(NodeCapability::RateConvert),
        "agentintentsource" => Ok(NodeCapability::AgentIntentSource),
        "audioproducer" => Ok(NodeCapability::AudioProducer),
        "audioconsumer" => Ok(NodeCapability::AudioConsumer),
        "feedbackbreaker" => Ok(NodeCapability::FeedbackBreaker),
        "persistentstate" => Ok(NodeCapability::PersistentState),
        _ => Err(format!(
            "unknown node capability '{raw}' (expected one of: score_source, math_kernel, dsp_voice, spectral_observer, causal_delay, memory_slot, unit_convert, rate_convert, agent_intent_source, audio_producer, audio_consumer, feedback_breaker, persistent_state)"
        )
        .into()),
    }
}

fn print_json(value: &impl Serialize) -> Result<()> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    serde_json::to_writer_pretty(&mut out, value)?;
    out.write_all(b"\n")?;
    Ok(())
}

fn synth(
    out: &Path,
    patch: Option<Patch>,
    voice: Option<(Instrument, Pitch)>,
    rate: u32,
    duration: f32,
    seed: u64,
    velocity: u8,
) -> Result<()> {
    check_rate(rate)?;
    require(
        (0.02..=600.0).contains(&duration),
        "audition duration must be in 0.02..=600 seconds",
    )?;
    let frames = (duration * rate as f32).round() as usize;
    let mut runner = patch.map(|p| p.compile(rate, seed)).transpose()?;
    let bank = voice
        .filter(|(i, _)| i.kind == Kind::Neural)
        .map(|_| WaveBank::bake(&Model::fit(seed).0, rate));
    let mut player = None;
    let mut board = None;
    if let Some((program, pitch)) = voice {
        let hz = pitch.hz();
        require(
            program.kind.percussion() || hz < rate as f32 * 0.45,
            "note is above the synthesis guard band",
        )?;
        let release = ((program.release_s * rate as f32).ceil() as usize).min(frames / 2);
        player = Some(Voice::new(
            program,
            rate,
            hz,
            0,
            frames - release,
            velocity,
            seed,
        ));
        if program.kind == Kind::ConcertGrand {
            board = Some(bangerlab::dsp::PianoBoard::new(
                rate,
                program.piano_model.unwrap_or_default().soundboard,
            ));
        }
    }
    let mut wav = export::float_wav(out, rate)?;
    let mut samples = [[0.0; 2]; 1024];
    let mut mono = [0.0; 1024];
    for start in (0..frames).step_by(samples.len()) {
        let n = (frames - start).min(samples.len());
        let data = &mut samples[..n];
        data.fill([0.0; 2]);
        if let Some(graph) = &mut runner {
            graph.process(&mut mono[..n])?;
            for (dst, src) in data.iter_mut().zip(&mono) {
                *dst = [*src; 2];
            }
        }
        if let Some(v) = &mut player {
            v.render(start, data, [0.8; 2], bank.as_ref());
        }
        if let Some(board) = &mut board {
            for sample in data.iter_mut() {
                board.process(sample);
            }
        }
        let fade = (rate as usize / 50).min(frames / 2).max(1);
        for (i, frame) in data.iter_mut().enumerate() {
            let gain = dsp_fade(start + i, frames, fade);
            for ch in frame {
                require(ch.is_finite(), "audition contains a nonfinite sample")?;
                *ch *= gain;
            }
        }
        export::samples(&mut wav, data)?;
    }
    wav.finalize()?;
    Ok(())
}
fn dsp_fade(index: usize, frames: usize, fade: usize) -> f32 {
    bangerlab::dsp::smooth(index.min(frames - 1 - index).min(fade) as f32 / fade as f32)
}

struct Finite(f64);
impl Serialize for Finite {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_f64(self.0)
    }
}

fn collect_candidates(pool: &Path) -> Result<Vec<CandidateItem>> {
    if pool.is_dir() {
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(pool)? {
            let p = entry?.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
            {
                paths.push(p);
            }
        }
        paths.sort();
        let mut items = Vec::with_capacity(paths.len());
        for p in paths {
            let eval = oracle::evaluate_wav(&p)?;
            let id = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("sample")
                .to_owned();
            items.push(CandidateItem {
                id,
                artifact: p.display().to_string(),
                family_id: None,
                features: eval.feature_vector().to_vec(),
                technical_passed: eval.technical.passed,
            });
        }
        Ok(items)
    } else {
        let manifest: DatasetManifest = load_json(pool)?;
        let root = pool.parent().unwrap_or_else(|| Path::new("."));
        let mut items = Vec::new();
        for rec in manifest.records {
            let eval = if let Some(m) = rec.acoustic_metrics {
                m
            } else if let Some(rel) = &rec.audio_path {
                oracle::evaluate_wav(&root.join(rel))?
            } else {
                continue;
            };
            items.push(CandidateItem {
                id: rec.id,
                artifact: rec.audio_path.unwrap_or(rec.recipe_path),
                family_id: Some(rec.provenance.family_id),
                features: eval.feature_vector().to_vec(),
                technical_passed: eval.technical.passed,
            });
        }
        Ok(items)
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Scatter {
            bundle,
            tracks,
            whole_song,
            start_bar,
            bars,
            width,
            speed,
            synth,
            morph,
            arc,
            out,
        } => {
            let bars = if whole_song {
                load_json::<Score>(&bundle.join("score.json"))?.bars
            } else {
                bars
            };
            let opts = bangerlab::scatter::Options {
                tracks,
                whole_song,
                start_bar,
                bars,
                width,
                speed,
                synth,
                morph,
                arc,
            };
            print_json(&bangerlab::scatter::run(&bundle, &out, &opts)?)
        }
        Command::Story {
            seed,
            full_first,
            out,
        } => {
            let (score, report) = music::story::compose(seed, full_first)?;
            save_json(&out, &score)?;
            print_json(&report)
        }
        Command::Generate {
            compose,
            render,
            out,
            no_stems,
        } => print_json(&export::bundle(
            &out,
            &compose.score()?,
            render.into(),
            !no_stems,
        )?),
        Command::Compose { compose, out } => save_json(&out, &compose.score()?),
        Command::Orchestrate {
            score,
            expression,
            rhythm,
            bells,
            out,
        } => {
            let (arranged, report) =
                music::orchestration::apply(&load_json(&score)?, expression, rhythm, bells)?;
            save_json(&out, &arranged)?;
            print_json(&report)
        }
        Command::Tension {
            score,
            amount,
            delay,
            voice,
            gain,
            out,
        } => {
            let (arranged, report) = music::tension::compose(
                &load_json(&score)?,
                instrument(&voice)?,
                gain,
                amount,
                delay,
            )?;
            save_json(&out, &arranged)?;
            print_json(&report)
        }
        Command::Reprise {
            score,
            source,
            start_bar,
            bars,
            voice,
            bridge,
            gain,
            out,
        } => {
            let (arranged, report) = music::reprise::compose(
                &load_json(&score)?,
                &source,
                start_bar,
                bars,
                instrument(&voice)?,
                gain,
                bridge,
            )?;
            save_json(&out, &arranged)?;
            print_json(&report)
        }
        Command::Dialogue {
            score,
            lead,
            partner,
            density,
            out,
        } => {
            let (arranged, exchanges) =
                music::dialogue::compose(&load_json(&score)?, &lead, &partner, density)?;
            save_json(&out, &arranged)?;
            print_json(&exchanges)
        }
        Command::Ensemble {
            score,
            lead,
            partner,
            strength,
            out,
        } => {
            let (arranged, changes) =
                music::ensemble::arrange(&load_json(&score)?, &lead, &partner, strength)?;
            save_json(&out, &arranged)?;
            print_json(&changes)
        }
        Command::Vary {
            score,
            reply_to,
            reply_reserve,
            memory,
            long_bass,
            key,
            out,
        } => {
            let mut score = load_json::<Score>(&score)?;
            let report = if memory || long_bass {
                let (varied, report) = variation::apply(&score, memory, long_bass)?;
                score = varied;
                Some(report)
            } else {
                None
            };
            let adjusted = key.apply(&mut score)?;
            if let Some(source) = reply_to {
                let varied = variation::reply(&score, &source, reply_reserve)?;
                save_json(&out, &varied)?;
                return print_json(
                    &serde_json::json!({"reply_to":source,"reply_notes":varied.tracks.last().unwrap().notes.len(),"variation":report,"key_adjusted_notes":adjusted}),
                );
            }
            save_json(&out, &score)?;
            if key.key_strength.is_some() {
                print_json(
                    &serde_json::json!({"key_adjusted_notes": adjusted, "variation": report}),
                )
            } else {
                print_json(&report)
            }
        }
        Command::NcaTrace {
            score,
            nca,
            steps,
            out,
        } => {
            let score: Score = load_json(&score)?;
            save_json(&out, &nca.composer().trace(&score, steps)?)
        }
        Command::Render {
            score,
            voices,
            gates,
            render,
            out,
            no_stems,
        } => {
            let mut score: Score = load_json(&score)?;
            score.set_gates(gates.fixed_gate, gates.gate_quantum)?;
            voices.apply(&mut score)?;
            print_json(&export::bundle(&out, &score, render.into(), !no_stems)?)
        }
        Command::Synth {
            instrument: name,
            patch,
            note,
            cents,
            velocity,
            duration,
            rate,
            seed,
            out,
        } => {
            let patch = patch.as_deref().map(load_json).transpose()?;
            require(
                (-1200..=1200).contains(&cents),
                "cents must be -1200..=1200",
            )?;
            let voice = if patch.is_none() {
                Some((
                    match name.as_deref() {
                        Some("random") => Instrument::preset(voices::solo(seed)),
                        value => instrument(value.unwrap_or("neural"))?,
                    },
                    Pitch {
                        midi: parse_note(&note)?,
                        cents,
                    },
                ))
            } else {
                None
            };
            synth(&out, patch, voice, rate, duration, seed, velocity)?;
            if name.as_deref() == Some("random") {
                print_json(&serde_json::json!({"seed": seed, "instrument": voices::solo(seed)}))?;
            }
            Ok(())
        }
        Command::Patch { action } => {
            let (path, rate, inspect) = match action {
                PatchAction::Validate { path, rate } => (path, rate, false),
                PatchAction::Inspect { path, rate } => (path, rate, true),
            };
            let patch: Patch = load_json(&path)?;
            let runner = patch.compile(rate, 0)?;
            let mut info = serde_json::json!({
                "schema": patch.schema, "valid": true, "rate": rate,
                "quantum_frames": runner.quantum(), "active_nodes": runner.active_nodes(), "declared_nodes": patch.nodes.len()
            });
            if inspect {
                info["nodes"] = serde_json::json!(patch.nodes.iter().map(|node| {
                    let (inputs, output) = node.op.signature();
                    serde_json::json!({"id": node.id, "op": node.op, "input_domains": inputs, "output_domain": output})
                }).collect::<Vec<_>>());
            }
            print_json(&info)
        }
        Command::Evolve {
            seed,
            population,
            generations,
            hz,
            out,
        } => {
            require(
                (12.0..=480.0).contains(&hz),
                "evolution audition root must be 12..=480 Hz",
            )?;
            let archive = evolve::search(seed, population, generations)?;
            std::fs::create_dir(&out)?;
            for elite in &archive.elites {
                let [a, b] = elite.bin;
                save_json(
                    &out.join(format!("bin-{a}-{b}.json")),
                    &elite.genome.patch(hz)?,
                )?;
            }
            save_json(&out.join("archive.json"), &archive)?;
            print_json(
                &serde_json::json!({"schema": SCHEMA, "evaluations": population * generations, "niches": archive.elites.len()}),
            )
        }
        Command::Analyze { source } => {
            if source
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                let score: Score = load_json(&source)?;
                score.validate()?;
                print_json(
                    &serde_json::json!({"schema": score.schema, "bars": score.bars, "seed": score.seed,
                        "motif": score.motif, "phrases": score.phrases, "sections": score.sections,
                        "tracks": score.tracks.iter().map(|t| (&t.name, t.notes.len())).collect::<Vec<_>>(),
                        "harmonic_functions": score.harmony.iter().map(|h| &h.function).collect::<Vec<_>>()
                    }),
                )
            } else {
                print_json(&analysis::wav(&source)?)
            }
        }
        Command::Bench {
            compose,
            threads,
            rate,
            slab,
            repeats,
            memory_mib,
        } => {
            require((1..=30).contains(&repeats), "repeats must be 1..=30")?;
            let workers: Vec<usize> = threads
                .split(',')
                .map(str::parse)
                .collect::<std::result::Result<_, _>>()?;
            require(
                (1..=16).contains(&workers.len()) && workers.iter().all(|n| (1..=64).contains(n)),
                "invalid thread list",
            )?;
            let score = compose.score()?;
            let mut rows = Vec::new();
            let mut frames = 0;
            for requested_threads in workers {
                let opts = render::Options {
                    rate,
                    threads: requested_threads,
                    memory_mib,
                    slab,
                };
                let warmup = render::process(&score, opts, &mut Null)?;
                frames = warmup.frames;
                let mut seconds = Vec::with_capacity(repeats);
                for _ in 0..repeats {
                    let start = Instant::now();
                    render::process(&score, opts, &mut Null)?;
                    seconds.push(start.elapsed().as_secs_f64());
                }
                let mut sorted = seconds.clone();
                sorted.sort_by(f64::total_cmp);
                let median = (sorted[(repeats - 1) / 2] + sorted[repeats / 2]) * 0.5;
                rows.push(BenchRow {
                    requested_threads,
                    active_threads: warmup.active_threads,
                    seconds,
                    median_seconds: median,
                    realtime_multiple: frames as f64 / f64::from(rate) / median,
                    estimated_engine_memory_bytes: warmup.estimated_engine_memory_bytes,
                    raw_peak: warmup.raw_peak,
                    master_peak: warmup.master_peak,
                });
            }
            print_json(
                &serde_json::json!({"schema": SCHEMA, "workload": "prepared_score_render_to_null_sink_including_voice_setup",
                "warmups_per_row": 1, "repeats_per_row": repeats, "version": env!("CARGO_PKG_VERSION"),
                "seed": score.seed, "bars": score.bars, "genre": score.genre, "root_midi": score.root_midi,
                "creativity": score.creativity, "rate": rate, "frames": frames, "slab": slab, "rows": rows }),
            )
        }
        Command::Experiment {
            action: Experiment::Neural { seed, rate },
        } => {
            check_rate(rate)?;
            let (model, report) = Model::fit(seed);
            let bank = WaveBank::bake(&model, rate);
            let mut squared = 0.0;
            let mut live_means = [0.0; 3];
            let controls = [-0.64, 0.12, 0.67];
            for (i, control) in controls.into_iter().enumerate() {
                for j in 0..729 {
                    live_means[i] += model.evaluate(j as f64 / 729.0, control);
                }
                live_means[i] /= 729.0;
                for j in 0..729 {
                    let phase = j as f64 / 729.0;
                    let source = model.evaluate(phase, control) - live_means[i];
                    let baked = bank.sample(
                        WaveBank::band(110.0),
                        phase as f32,
                        (0.5 + 0.5 * control) as f32,
                    );
                    squared += (source - f64::from(baked)).powi(2);
                }
            }
            print_json(
                &serde_json::json!({"schema": SCHEMA, "experiment": "neural_waveshape_holdout",
                "seed": seed, "rate": rate, "fit": report, "bake_probe_hz": 110, "bake_probe_rows": 2187,
                "baked_vs_dc_removed_live_mse": Finite(squared / 2187.0) }),
            )
        }
        Command::Math { action } => match action {
            MathAction::Demo { seed, rate, out } => print_json(&frontier::suite(&out, rate, seed)?),
            MathAction::Frontier2 { seed, rate, out } => {
                print_json(&frontier::suite_v2(&out, rate, seed)?)
            }
            MathAction::Validate { path, hz, rate } => {
                let equation: frontier::equation::Equation = load_json(&path)?;
                print_json(&equation.compile(rate, hz)?.cost())
            }
            MathAction::Render {
                path,
                hz,
                rate,
                duration,
                out,
            } => print_json(&frontier::render_equation(
                &out,
                &load_json(&path)?,
                rate,
                hz,
                duration,
            )?),
            MathAction::Evaluate { path } => {
                print_json(&frontier::equation::evaluate(load_json(&path)?)?)
            }
            MathAction::Evolve {
                seed,
                budget,
                independent,
                out,
            } => {
                let started = Instant::now();
                let archive = frontier::equation::search(seed, budget, !independent)?;
                std::fs::create_dir(&out)?;
                for elite in &archive.elites {
                    let [a, b] = elite.niche;
                    save_json(&out.join(format!("equation-{a}-{b}.json")), &elite.equation)?;
                }
                save_json(&out.join("archive.json"), &archive)?;
                print_json(
                    &serde_json::json!({"schema": SCHEMA, "budget": budget, "rejected": archive.rejected,
                    "niches": archive.elites.len(), "seconds_including_export": started.elapsed().as_secs_f64()}),
                )
            }
        },
        Command::Oracle { action } => match action {
            OracleAction::Evaluate { path } => {
                if path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                {
                    let score: Score = load_json(&path)?;
                    print_json(&oracle::evaluate_score(&score)?)
                } else {
                    print_json(&oracle::evaluate_wav(&path)?)
                }
            }
            OracleAction::AuditEquation { path } => {
                let eq: frontier::equation::Equation = load_json(&path)?;
                print_json(&oracle::audit_equation(&eq)?)
            }
            OracleAction::CompareConditioning {
                source_wav,
                downstream_wav,
            } => print_json(&oracle::compare_conditioning(&source_wav, &downstream_wav)?),
            OracleAction::Rate {
                ledger,
                artifact,
                label,
                rater,
                notes,
                wav,
            } => {
                let mut store = PreferenceLedger::load_or_new(&ledger)?;
                let features = wav
                    .as_deref()
                    .map(|p| oracle::evaluate_wav(p).map(|e| e.feature_vector().to_vec()))
                    .transpose()?;
                store.ratings.push(RatingRecord {
                    id: format!("rating-{}", store.ratings.len() + 1),
                    artifact,
                    rater,
                    label,
                    notes,
                    provenance: wav.map(|p| p.display().to_string()),
                    features,
                });
                store.save_atomic(&ledger)?;
                print_json(&serde_json::json!({"schema": SCHEMA, "ratings": store.ratings.len()}))
            }
            OracleAction::Curate {
                pool,
                ledger,
                count,
                out,
            } => {
                let items = collect_candidates(&pool)?;
                let store = ledger
                    .as_deref()
                    .map(PreferenceLedger::load_or_new)
                    .transpose()?
                    .unwrap_or_default();
                let manifest = oracle::curate(&items, &store, count)?;
                save_json(&out, &manifest)?;
                print_json(&manifest)
            }
        },
        Command::Foundry { action } => match action {
            FoundryAction::Generate {
                stage,
                seed,
                rate,
                count,
                render_audio,
                out,
            } => print_json(&foundry::generate(
                &out,
                stage,
                seed,
                rate,
                count,
                render_audio,
            )?),
            FoundryAction::Replay { recipe, out } => {
                let rec: GenerativeRecipe = load_json(&recipe)?;
                foundry::render_recipe(&rec, &out)?;
                print_json(&oracle::evaluate_wav(&out)?)
            }
        },
        Command::Atlas { action } => match action {
            AtlasAction::InvertSpectrum { wav, out_wav } => {
                print_json(&atlas::invert_spectrum(&wav, out_wav.as_deref())?)
            }
            AtlasAction::Topology { score } => {
                let s: Score = load_json(&score)?;
                print_json(&atlas::analyze_topology(&s)?)
            }
        },
        Command::Genome { action } => match action {
            GenomeAction::Founders { out } => {
                std::fs::create_dir_all(&out)?;
                let founders = composer_evo::founding_population();
                let mut files = Vec::new();
                for f in &founders {
                    let p = out.join(format!("{}.genotype.json", f.id));
                    save_json(&p, f)?;
                    files.push(p.display().to_string());
                }
                print_json(&serde_json::json!({
                    "schema": SCHEMA,
                    "count": founders.len(),
                    "files": files,
                }))
            }
            GenomeAction::Compose {
                genotype,
                seed,
                bars,
                genre,
                genre_dir,
                creativity,
                root,
                gates,
                out,
            } => {
                let g: ComposerGenotype = load_json(&genotype)?;
                let mut score = g.compose(ComposeOptions {
                    seed,
                    bars,
                    genre: music::blend(&genre, genre_dir.as_deref())?,
                    creativity,
                    root: root.as_deref().map(parse_note).transpose()?,
                })?;
                score.set_gates(gates.fixed_gate, gates.gate_quantum)?;
                save_json(&out, &score)?;
                print_json(&oracle::evaluate_score(&score)?)
            }
            GenomeAction::Render {
                genotype,
                seed,
                bars,
                genre,
                genre_dir,
                creativity,
                root,
                gates,
                render,
                out,
                no_stems,
            } => {
                let g: ComposerGenotype = load_json(&genotype)?;
                let mut score = g.compose(ComposeOptions {
                    seed,
                    bars,
                    genre: music::blend(&genre, genre_dir.as_deref())?,
                    creativity,
                    root: root.as_deref().map(parse_note).transpose()?,
                })?;
                score.set_gates(gates.fixed_gate, gates.gate_quantum)?;
                let report = export::bundle(&out, &score, render.into(), !no_stems)?;
                print_json(&report)
            }
            GenomeAction::Evolve {
                mode,
                generations,
                population,
                seed,
                out,
            } => print_json(&composer_evo::evolve_composers(
                &out,
                mode,
                generations,
                population,
                seed,
            )?),
        },
        Command::Modular { action } => {
            let registry = modular::default_registry();
            match action {
                ModularAction::Catalog => print_json(&serde_json::json!({
                    "schema": SCHEMA,
                    "count": registry.descriptors().len(),
                    "modules": registry.descriptors(),
                })),
                ModularAction::Preset { name, out } => {
                    let g = modular::preset_by_name(&name)?;
                    let compiled = g.compile(&registry, 48_000, 1729)?;
                    save_json(&out, &g)?;
                    print_json(compiled.report())
                }
                ModularAction::Validate { path, rate, seed } => {
                    let g: ModularGraph = load_json(&path)?;
                    let compiled = g.compile(&registry, rate, seed)?;
                    print_json(compiled.report())
                }
                ModularAction::AutoWire { path, rate, out } => {
                    let g: ModularGraph = load_json(&path)?;
                    let wired = g.auto_wire(&registry)?;
                    let compiled = wired.compile(&registry, rate, 1729)?;
                    save_json(&out, &wired)?;
                    print_json(compiled.report())
                }
                ModularAction::World { action } => match action {
                    WorldAction::Create {
                        dir,
                        graph,
                        name,
                        seed,
                        rate,
                    } => {
                        let g: ModularGraph = load_json(&graph)?;
                        let world_name = name.unwrap_or_else(|| g.name.clone());
                        let world =
                            PersistentWorld::create(&dir, world_name, g, &registry, rate, seed)?;
                        print_json(&world.status(&registry)?)
                    }
                    WorldAction::Run {
                        dir,
                        seconds,
                        frames,
                        out_wav,
                    } => {
                        let world = PersistentWorld::open(&dir)?;
                        let n_frames = match frames {
                            Some(f) => f,
                            None => {
                                require(
                                    seconds.is_finite() && seconds > 0.0,
                                    "seconds must be finite and > 0",
                                )?;
                                (seconds * f64::from(world.meta.rate)).round() as u64
                            }
                        };
                        let (telemetry, ckpt) =
                            world.run(&registry, n_frames, out_wav.as_deref())?;
                        print_json(&serde_json::json!({
                            "world": world.meta.name,
                            "frame": ckpt.frame,
                            "seconds": ckpt.frame as f64 / f64::from(world.meta.rate),
                            "applied_events": ckpt.applied_events,
                            "state_digest": ckpt.state_digest,
                            "out_wav": out_wav.map(|p| p.display().to_string()),
                            "telemetry": telemetry,
                        }))
                    }
                    WorldAction::Control {
                        dir,
                        node,
                        param,
                        value,
                        at_frame,
                        note,
                    } => {
                        let world = PersistentWorld::open(&dir)?;
                        let ev =
                            world.queue_control(&registry, node, param, value, at_frame, note)?;
                        print_json(&ev)
                    }
                    WorldAction::Status { dir } => {
                        let world = PersistentWorld::open(&dir)?;
                        print_json(&world.status(&registry)?)
                    }
                },
                ModularAction::Ember { action } => match action {
                    EmberAction::Study {
                        out,
                        rate,
                        seconds,
                        seed,
                        budget,
                        predictor_horizon,
                        reward_profile,
                    } => {
                        let profile = match reward_profile.as_str() {
                            "perceptual-v2" | "perceptual" | "v2" => {
                                modular::ember::evolution::RewardProfile::PerceptualV2
                            }
                            "legacy-v1" | "legacy" | "v1" => {
                                modular::ember::evolution::RewardProfile::LegacyV1
                            }
                            other => {
                                return Err(format!(
                                    "unknown reward-profile '{other}' (expected 'perceptual-v2' or 'legacy-v1')"
                                )
                                .into())
                            }
                        };
                        let mut evo_cfg = modular::ember::evolution::EvolutionConfig::default();
                        evo_cfg.candidate_budget = budget;
                        evo_cfg.reward_profile = profile;
                        let report = modular::ember::study::run_ember_study_with_horizon(
                            &out,
                            rate,
                            seconds,
                            seed,
                            evo_cfg,
                            predictor_horizon,
                        )?;
                        print_json(&serde_json::json!({
                            "schema": report.schema,
                            "out": out.display().to_string(),
                            "predictor_horizon": report.predictor_horizon,
                            "reward_profile": report.reward_profile,
                            "shared_excitation_digest": report.shared_excitation_digest,
                            "jepa_trainable_params": report.jepa_trainable_params,
                            "hard_gates": report.hard_gates,
                            "replay_verification": report.replay_verification,
                            "memory_reactivation_probe": report.memory_reactivation_probe,
                            "jepa_collapse_in_dist": report.jepa_collapse_diagnostics_in_dist,
                            "jepa_collapse_unseen": report.jepa_collapse_diagnostics_unseen_topology,
                            "evolved_winner_score": report.evolution_comparison.evolved_winner.scalar_score,
                            "random_winner_score": report.evolution_comparison.random_winner.scalar_score,
                            "conditions": report.conditions.len(),
                        }))
                    }
                    EmberAction::Ecology { action } => match action {
                        EcologyAction::Create {
                            dir,
                            name,
                            seed,
                            rate,
                        } => {
                            let eco_name = name.unwrap_or_else(|| {
                                dir.file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("ember-ecology")
                                    .to_string()
                            });
                            let founder = modular::ember::EmberGenome::reference_coupled_l0();
                            let eco = modular::ember::ecology::EmberEcology::create(
                                &dir, eco_name, founder, rate, seed,
                            )?;
                            print_json(&eco.identity)
                        }
                        EcologyAction::Perform {
                            dir,
                            score,
                            performance_id,
                            plasticity,
                            carry,
                            gap_seconds,
                            max_seconds,
                            out_wav,
                        } => {
                            let mut eco = modular::ember::ecology::EmberEcology::open(&dir)?;
                            let sc: Score = load_json(&score)?;
                            let bus = modular::ember::ecology::render_score_to_excitation_bus(
                                &sc,
                                eco.identity.sample_rate,
                                max_seconds,
                                None,
                            )?;
                            let pid = performance_id.unwrap_or_else(|| {
                                format!(
                                    "perf-{:04}-{}",
                                    eco.identity.performances_committed + 1,
                                    &bus.digest[..8]
                                )
                            });
                            let (rep, _, _, _, _, _) = eco.perform_bus(
                                Some(&dir),
                                &pid,
                                &score.display().to_string(),
                                &bus,
                                plasticity,
                                carry,
                                gap_seconds,
                                out_wav.as_deref(),
                            )?;
                            print_json(&rep)
                        }
                        EcologyAction::Branch { src, dst, name } => {
                            let eco =
                                modular::ember::ecology::EmberEcology::branch(&src, &dst, name)?;
                            print_json(&eco.identity)
                        }
                        EcologyAction::Status { dir } => {
                            let eco = modular::ember::ecology::EmberEcology::open(&dir)?;
                            print_json(&serde_json::json!({
                                "schema_version": eco.schema_version,
                                "identity": eco.identity,
                                "founder_l2_distance": eco.founder_l2_distance(),
                                "plasticity": eco.plasticity,
                                "learner_adaptations_accepted": eco.learner.adaptations_accepted,
                                "learner_adaptations_rejected": eco.learner.adaptations_rejected,
                                "learner_note": eco.learner.last_adaptation_note,
                            }))
                        }
                        EcologyAction::Compare {
                            dir_a,
                            dir_b,
                            score,
                            carry,
                            max_seconds,
                            out,
                        } => {
                            let eco_a = modular::ember::ecology::EmberEcology::open(&dir_a)?;
                            let sc: Score = load_json(&score)?;
                            let bus = modular::ember::ecology::render_score_to_excitation_bus(
                                &sc,
                                eco_a.identity.sample_rate,
                                max_seconds,
                                None,
                            )?;
                            let rep = modular::ember::ecology::compare_ecologies_on_bus(
                                &dir_a, &dir_b, &bus, carry, &out,
                            )?;
                            print_json(&rep)
                        }
                        EcologyAction::Study {
                            out,
                            rate,
                            conditioning_seconds,
                            probe_seconds,
                            seed,
                        } => {
                            let rep = modular::ember::ecology::run_ecology_study(
                                &out,
                                rate,
                                conditioning_seconds,
                                probe_seconds,
                                seed,
                            )?;
                            print_json(&serde_json::json!({
                                "schema_version": rep.schema_version,
                                "out": out.display().to_string(),
                                "probe_digest": rep.probe_digest,
                                "e5_matches_e0_bit_for_bit": rep.e5_matches_e0_bit_for_bit,
                                "e1_vs_e2_response_difference_rms": rep.e1_vs_e2_response_difference_rms,
                                "e1_vs_e2_wet_difference_rms": rep.e1_vs_e2_wet_difference_rms,
                                "e1_vs_e2_effective_operator_delta_k": rep.e1_vs_e2_effective_operator_delta_k,
                                "e3_mean_shuffled_diff_from_e1_rms": rep.e3_mean_shuffled_diff_from_e1_rms,
                                "e4_mean_shuffled_diff_from_e2_rms": rep.e4_mean_shuffled_diff_from_e2_rms,
                                "e6_carryover_vs_e0_rms": rep.e6_carryover_vs_e0_rms,
                                "eco03_learner_adapt_accepted": rep.eco03_learner_adapt_accepted,
                                "eco03_learner_adapt_note": rep.eco03_learner_adapt_note,
                                "identity_retrieval": rep.identity_retrieval,
                            }))
                        }
                    },
                },
            }
        }
        Command::Desk {
            bundle,
            out,
            carve,
            space,
            scatter,
            chamber,
            no_binaural,
            target_peak,
        } => {
            let opts = DeskOptions {
                carve,
                space,
                scatter,
                chamber,
                binaural: !no_binaural,
                target_peak,
            };
            print_json(&desk::process_bundle(&bundle, &out, &opts)?)
        }
        Command::Afterglow {
            coda_answer,
            voices,
            out,
            seed,
            bars,
            root,
            style,
            listen_coupling,
            weirdness,
            sustain,
            space,
            desk,
            scatter,
            chamber,
            rate,
            no_binaural,
            no_stems,
        } => {
            let opts = AfterglowOptions {
                seed,
                bars,
                root: root.as_deref().map(parse_note).transpose()?,
                style,
                listen_coupling,
                weirdness,
                sustain,
                space,
                desk,
                scatter,
                chamber,
                binaural: !no_binaural,
                rate,
                write_stems: !no_stems,
            };
            print_json(&afterglow::generate_with_coda(
                &out,
                &opts,
                voices.seed(seed),
                coda_answer,
            )?)
        }
        Command::Crosstalk {
            band,
            recall_from,
            out,
            seed,
            bars,
            root,
            ensemble,
            competition,
            listen_coupling,
            weirdness,
            density,
            space,
            desk,
            scatter,
            chamber,
            rate,
            no_binaural,
            no_stems,
        } => {
            let opts = CrosstalkOptions {
                seed,
                bars,
                root: root.as_deref().map(parse_note).transpose()?,
                ensemble: resolve_ensemble(&ensemble, seed)?,
                competition,
                listen_coupling,
                weirdness,
                density,
                space,
                desk,
                scatter,
                chamber,
                binaural: !no_binaural,
                rate,
                write_stems: !no_stems,
            };
            let features = band.resolve(seed)?;
            let memory = recall_from.as_deref().map(Civilization::open).transpose()?;
            let trace = crosstalk::generate_with_band(&opts, &out, &features, memory.as_ref())?;
            print_json(&serde_json::json!({
                "schema": SCHEMA,
                "generator": "crosstalk",
                "ensemble": trace.options.ensemble,
                "seed": trace.options.seed,
                "bars": trace.options.bars,
                "root_midi": trace.root_midi,
                "tempo_bpm": trace.tempo_bpm,
                "rate": trace.desk.rate,
                "frames": trace.desk.frames,
                "raw_peak": trace.desk.raw_peak,
                "master_peak": trace.desk.master_peak,
                "master_rms": trace.desk.master_rms,
                "mono_sub_corr": trace.desk.mono_sub_corr,
                "avg_repulsion_deg": trace.desk.avg_repulsion_deg,
                "regime_sequence": trace.summary.regime_sequence,
                "lead_handoffs": trace.summary.lead_handoffs,
                "motif_thefts": trace.summary.motif_thefts,
                "off_grid_chord_changes": trace.summary.off_grid_chord_changes,
                "vacuum_drops": trace.summary.vacuum_drops,
                "chamber_adoptions": trace.summary.chamber_adoptions,
                "ghost_peak": trace.self_sample.peak,
                "ghost_rms": trace.self_sample.rms,
                "ghost_clouds": trace.self_sample.cloud_regions,
                "ghost_slices": trace.self_sample.hook_slices,
                "stem_count": if trace.options.write_stems { 16 } else { 0 },
            }))
        }
        Command::Civilization { action } => match action {
            CivilizationAction::Create {
                dir,
                name,
                ensemble,
                env,
                seed,
                rate,
            } => {
                let ensemble = resolve_ensemble(&ensemble, seed)?;
                let civ_name = name.unwrap_or_else(|| {
                    dir.file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("founder-civilization")
                        .to_string()
                });
                let civ = Civilization::create_founder(&dir, civ_name, ensemble, env, rate, seed)?;
                print_json(&serde_json::json!({
                    "schema_version": civ.schema_version,
                    "dir": dir.display().to_string(),
                    "lineage": civ.lineage,
                    "carry_policy": civ.fast.carry_policy,
                    "ember_founder_l2_distance": civ.ecology.founder_l2_distance(),
                    "affinity_founder_l2_rel": civ.affinity_founder_l2_rel(),
                    "trait_founder_l2_rel": civ.trait_founder_l2_rel(),
                    "max_lexicon_len": civ.max_lexicon_len(),
                }))
            }
            CivilizationAction::Perform {
                band,
                recall,
                dir,
                id,
                seed,
                bars,
                carry,
                plasticity,
                gap_s,
                no_stems,
                no_learn,
                idempotent,
            } => {
                let features = band.resolve(seed)?;
                let recall = recall.unwrap_or(band.full_band);
                let mut civ = Civilization::open(&dir)?;
                let performance_id = id.unwrap_or_else(|| {
                    format!("perf-{:04}-s{seed}", civ.lineage.performances_committed + 1)
                });
                let req = PerformanceRequest {
                    performance_id,
                    seed,
                    bars,
                    plasticity_mode: plasticity,
                    carry_policy: carry,
                    virtual_gap_seconds: gap_s,
                    update_meso_memory: !no_learn,
                    write_stems: !no_stems,
                    ecology_window_seconds: civilization::DEFAULT_ECOLOGY_WINDOW_SECONDS,
                    write_ember_wav: false,
                };
                if idempotent {
                    let entry = civ.perform_idempotent_with_band(&dir, &req, &features, recall)?;
                    print_json(&serde_json::json!({
                        "schema_version": civ.schema_version,
                        "dir": dir.display().to_string(),
                        "idempotent": true,
                        "lineage_id": civ.lineage.lineage_id,
                        "performances_committed": civ.lineage.performances_committed,
                        "checkpoint_digest": civ.lineage.checkpoint_digest,
                        "chronicle_entry": entry,
                    }))
                } else {
                    let outcome = civ.perform_with_band(Some(&dir), &req, &features, recall)?;
                    print_json(&serde_json::json!({
                        "schema_version": civ.schema_version,
                        "dir": dir.display().to_string(),
                        "idempotent": false,
                        "lineage_id": civ.lineage.lineage_id,
                        "performances_committed": civ.lineage.performances_committed,
                        "checkpoint_digest": civ.lineage.checkpoint_digest,
                        "bundle_dir": outcome.bundle_dir,
                        "chronicle_entry": outcome.chronicle_entry,
                        "effective_options": outcome.effective_options,
                        "audio_stats": outcome.audio_stats,
                        "ember_report": outcome.ember_report,
                    }))
                }
            }
            CivilizationAction::Branch {
                from,
                to,
                name,
                env,
                seed,
            } => {
                let target_env = match env {
                    Some(e) => e,
                    None => Civilization::open(&from)?.lineage.environment,
                };
                let branch_name = name.unwrap_or_else(|| {
                    to.file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("branch-civilization")
                        .to_string()
                });
                let civ = Civilization::branch(&from, &to, branch_name, target_env)?;
                print_json(&serde_json::json!({
                    "schema_version": civ.schema_version,
                    "from": from.display().to_string(),
                    "to": to.display().to_string(),
                    "requested_seed": seed,
                    "lineage": civ.lineage,
                    "carry_policy": civ.fast.carry_policy,
                    "ember_founder_l2_distance": civ.ecology.founder_l2_distance(),
                    "affinity_founder_l2_rel": civ.affinity_founder_l2_rel(),
                    "trait_founder_l2_rel": civ.trait_founder_l2_rel(),
                    "max_lexicon_len": civ.max_lexicon_len(),
                }))
            }
            CivilizationAction::Transmit {
                donor,
                receiver,
                rate,
                seed,
            } => {
                let donor_civ = Civilization::open(&donor)?;
                let mut receiver_civ = Civilization::open(&receiver)?;
                let report =
                    receiver_civ.receive_culture(Some(&receiver), &donor_civ, rate, seed)?;
                print_json(&report)
            }
            CivilizationAction::Compare { a, b } => {
                let civ_a = Civilization::open(&a)?;
                let civ_b = Civilization::open(&b)?;
                print_json(&civilization::compare_lineages(&civ_a, &civ_b)?)
            }
            CivilizationAction::Status { dir } => {
                let civ = Civilization::open(&dir)?;
                let chronicle = civilization::verify_chronicle(&dir)?;
                print_json(&serde_json::json!({
                    "schema_version": civ.schema_version,
                    "dir": dir.display().to_string(),
                    "lineage": civ.lineage,
                    "chronicle": chronicle,
                    "carry_policy": civ.fast.carry_policy,
                    "has_prior_performance": civ.fast.has_prior_performance,
                    "affinity_founder_l2_rel": civ.affinity_founder_l2_rel(),
                    "trait_founder_l2_rel": civ.trait_founder_l2_rel(),
                    "ember_founder_l2_distance": civ.ecology.founder_l2_distance(),
                    "max_lexicon_len": civ.max_lexicon_len(),
                    "consolidations_applied": civ.meso.consolidations_applied,
                    "cultural_transmissions_received": civ.meso.cultural_transmissions_received,
                    "musicians": civ.meso.musicians.iter().map(|m| serde_json::json!({
                        "musician": m.musician,
                        "lexicon_len": m.lexicon.entries.len(),
                        "lexicon_capacity": m.lexicon.capacity,
                        "preferred_transform": m.preferred_transform,
                        "performances_seen": m.performances_seen,
                    })).collect::<Vec<_>>(),
                }))
            }
            CivilizationAction::Study { out, seed, rate } => {
                print_json(&civilization::run_civilization_study(&out, seed, rate)?)
            }
        },
        Command::Orchestra { action } => match action {
            OrchestraAction::Render {
                out,
                seed,
                bars,
                root,
                tempo,
                rate,
                sethares,
                wasserstein,
                sabra,
                kuramoto,
                sabra_to_kuramoto,
                kuramoto_to_sethares,
                chamber_to_sethares,
                tension_to_wasserstein,
                anchor_strength,
                reynolds_drive,
                groove_grounding,
                no_coupling,
            } => {
                let root_midi = root.as_deref().map(parse_note).transpose()?.unwrap_or(50);
                let coupling = if no_coupling {
                    CouplingConfig::none()
                } else {
                    CouplingConfig {
                        sabra_to_kuramoto,
                        kuramoto_to_sethares,
                        chamber_to_sethares,
                        tension_to_wasserstein,
                    }
                };
                let mut opts = LivingMathOptions::cross_coupled_full(seed, rate, bars);
                opts.condition_name = if no_coupling {
                    "cli-uncoupled".to_string()
                } else {
                    "cli-living-orchestra".to_string()
                };
                opts.bpm = tempo;
                opts.root_midi = root_midi;
                opts.sethares_enabled = sethares;
                opts.morph_mode = if wasserstein {
                    MorphMode::WassersteinTransport
                } else {
                    MorphMode::LinearCrossfadeControl
                };
                opts.sabra_enabled = sabra;
                opts.kuramoto_enabled = kuramoto;
                opts.anchor_strength = anchor_strength;
                opts.base_reynolds_drive = reynolds_drive;
                opts.groove_grounding = groove_grounding;
                opts.coupling = coupling;
                opts.validate()?;
                let report = living_math::render_living_orchestra(&opts, &out)?;
                print_json(&serde_json::json!({
                    "schema": report.schema,
                    "engine": report.engine,
                    "condition_name": report.condition_name,
                    "out": out.display().to_string(),
                    "master_wav": out.join(&report.master_wav).display().to_string(),
                    "trace_json": out.join(&report.trace_json).display().to_string(),
                    "manifest_json": out.join("manifest.json").display().to_string(),
                    "seed": report.options.seed,
                    "bars": report.options.bars,
                    "bpm": report.options.bpm,
                    "root_midi": report.options.root_midi,
                    "rate": report.options.rate,
                    "frames": report.invariants.frames,
                    "duration_s": report.invariants.duration_s,
                    "peak": report.invariants.peak,
                    "rms_left": report.invariants.rms_left,
                    "rms_right": report.invariants.rms_right,
                    "clip_samples": report.invariants.clip_samples,
                    "all_finite": report.invariants.all_finite,
                    "spectral_centroid_hz": report.invariants.spectral_centroid_hz,
                    "kernels": {
                        "sethares": report.options.sethares_enabled,
                        "wasserstein": report.options.morph_mode == MorphMode::WassersteinTransport,
                        "sabra": report.options.sabra_enabled,
                        "kuramoto": report.options.kuramoto_enabled,
                    },
                    "coupling": report.options.coupling,
                    "coupling_disabled": no_coupling,
                    "summary": report.summary,
                    "reduced_order_caveat": report.reduced_order_caveat,
                }))
            }
            OrchestraAction::Ablation {
                out,
                seed,
                bars,
                rate,
            } => {
                let report =
                    living_math::run_living_math_ablation_with_bars(&out, seed, rate, bars)?;
                print_json(&serde_json::json!({
                    "schema": report.schema,
                    "engine": report.engine,
                    "out": out.display().to_string(),
                    "ablation_report_json": out.join("ablation-report.json").display().to_string(),
                    "seed": report.seed,
                    "rate": report.rate,
                    "bars": report.bars,
                    "reduced_order_caveat": report.reduced_order_caveat,
                    "conditions": report.conditions,
                    "cross_coupled_vs_controls": report.cross_coupled_vs_controls,
                }))
            }
        },
        Command::UnifiedGraph { action } => match action {
            UnifiedGraphAction::Demo {
                out,
                seed,
                rate,
                open_loop,
            } => {
                check_rate(rate)?;
                if let Some(out_dir) = &out {
                    require(
                        !out_dir.exists(),
                        format!(
                            "refusing to overwrite existing output directory: {}",
                            out_dir.display()
                        ),
                    )?;
                }
                let (spec, demo) = if open_loop {
                    let spec = unified_graph::build_vertical_slice_spec(seed, 0.0)?;
                    let mut compiled = spec
                        .compile(rate, seed)
                        .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
                    let num_blocks =
                        ((u64::from(rate) * 2) / u64::from(spec.block_frames)).max(16) as usize;
                    let (audio, telemetry) = compiled.render_blocks(num_blocks)?;
                    let demo = unified_graph::VerticalSliceDemoResult {
                        spec_digest: compiled.graph_digest().to_string(),
                        stages: compiled.stages().to_vec(),
                        audio,
                        telemetry,
                    };
                    (spec, demo)
                } else {
                    let demo = unified_graph::run_vertical_slice_demo(seed, rate)?;
                    let spec = unified_graph::build_vertical_slice_spec(seed, 0.85)?;
                    (spec, demo)
                };
                let report = serde_json::json!({
                    "schema": unified_graph::UNIFIED_GRAPH_SCHEMA,
                    "seed": seed,
                    "rate": rate,
                    "open_loop": open_loop,
                    "delay_gain": if open_loop { 0.0 } else { 0.85 },
                    "spec_digest": demo.spec_digest,
                    "stages": demo.stages,
                    "telemetry": demo.telemetry,
                    "out": out.as_ref().map(|p| p.display().to_string()),
                    "files": out.as_ref().map(|p| serde_json::json!({
                        "master_wav": p.join("master.wav").display().to_string(),
                        "graph_json": p.join("graph.json").display().to_string(),
                        "report_json": p.join("report.json").display().to_string(),
                    })),
                });
                if let Some(out_dir) = &out {
                    if let Some(parent) = out_dir.parent() {
                        if !parent.as_os_str().is_empty() {
                            std::fs::create_dir_all(parent)?;
                        }
                    }
                    std::fs::create_dir(out_dir)?;
                    let wav_path = out_dir.join("master.wav");
                    let mut wav = export::float_wav(&wav_path, rate)?;
                    export::samples(&mut wav, &demo.audio)?;
                    wav.finalize()?;
                    save_json(&out_dir.join("graph.json"), &spec)?;
                    save_json(&out_dir.join("report.json"), &report)?;
                }
                print_json(&report)
            }
            UnifiedGraphAction::Validate {
                spec_json,
                rate,
                seed,
            } => {
                let spec: UnifiedGraphSpec = load_json(&spec_json)?;
                match spec.compile(rate, seed) {
                    Ok(compiled) => print_json(&serde_json::json!({
                        "schema": unified_graph::UNIFIED_GRAPH_SCHEMA,
                        "valid": true,
                        "rate": rate,
                        "summary": compiled.summary(),
                        "diagnostics": Vec::<unified_graph::GraphDiagnostic>::new(),
                    })),
                    Err(err) => {
                        print_json(&serde_json::json!({
                            "schema": unified_graph::UNIFIED_GRAPH_SCHEMA,
                            "valid": false,
                            "rate": rate,
                            "diagnostics": err.diagnostics,
                        }))?;
                        Err(Box::new(err))
                    }
                }
            }
            UnifiedGraphAction::Inspect {
                spec_json,
                rate,
                seed,
                capability,
                from,
                to,
            } => {
                let spec: UnifiedGraphSpec = load_json(&spec_json)?;
                let compiled = spec
                    .compile(rate, seed)
                    .map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { Box::new(e) })?;
                let capability_query = capability
                    .as_deref()
                    .map(|cap_str| -> Result<_> {
                        let cap = parse_node_capability(cap_str)?;
                        Ok(serde_json::json!({
                            "capability": cap,
                            "matches": compiled.query_nodes_by_capability(cap),
                        }))
                    })
                    .transpose()?;
                let causal_paths = match (from.as_deref(), to.as_deref()) {
                    (Some(src), Some(dst)) => Some(serde_json::json!({
                        "from": src,
                        "to": dst,
                        "paths": compiled.trace_causal_paths(src, dst)?,
                    })),
                    _ => None,
                };
                let nodes: Vec<_> = compiled
                    .spec()
                    .nodes
                    .iter()
                    .map(|n| {
                        let desc = n.descriptor();
                        serde_json::json!({
                            "id": n.id,
                            "kind": desc.kind,
                            "state_ownership": desc.state_ownership,
                            "is_causal_delay": desc.is_causal_delay,
                            "capabilities": desc.capabilities,
                            "inputs": desc.inputs,
                            "outputs": desc.outputs,
                        })
                    })
                    .collect();
                print_json(&serde_json::json!({
                    "schema": unified_graph::UNIFIED_GRAPH_SCHEMA,
                    "name": compiled.spec().name,
                    "rate": compiled.sample_rate(),
                    "block_frames": compiled.spec().block_frames,
                    "bpm": compiled.spec().bpm,
                    "meter": compiled.spec().meter,
                    "graph_digest": compiled.graph_digest(),
                    "summary": compiled.summary(),
                    "stages": compiled.stages(),
                    "nodes": nodes,
                    "edge_count": compiled.spec().edges.len(),
                    "audio_output": compiled.spec().audio_output,
                    "capability_query": capability_query,
                    "causal_paths": causal_paths,
                }))
            }
        },
        Command::Genres => print_json(&music::genre_names().collect::<Vec<_>>()),
        Command::Instruments => print_json(&voices::KINDS.map(Instrument::preset).as_slice()),
    }
}

fn main() -> std::process::ExitCode {
    match run(Cli::parse()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("bangerlab: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
