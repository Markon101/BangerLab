//! Bounded track rendering and a canonical mix order.
use crate::{
    check_rate,
    dsp::{
        analog_brass_voice_bytes, cascade_voice_bytes, concert_grand_voice_bytes,
        flue_organ_voice_bytes, grand_piano_voice_bytes, hyper_glass_voice_bytes, pan,
        prism_pluck_voice_bytes, pulse_bass_voice_bytes, reese_voice_bytes, smooth,
        spectral_pad_voice_bytes, wave_packet_voice_bytes, AirShelf, Chorus, HallReverb, Kind,
        MasterGlue, PianoBoard, PingPongDelay, Reverb, Stereo, TrackHpf, Voice,
    },
    music::{ControlTarget, RoomMode, Score, Track, PPQ},
    neural::{FitReport, Model, WaveBank},
    require,
    rng::derive,
    Result,
};
use serde::Serialize;
use std::{mem::size_of, sync::mpsc::sync_channel, thread};

const SLAB: usize = 8192;
const TAIL_SECONDS: usize = 6;
const MAX_VOICES_PER_TRACK: usize = 128;

#[derive(Clone, Copy)]
pub struct Options {
    pub rate: u32,
    pub threads: usize,
    pub memory_mib: usize,
    pub slab: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            rate: 48_000,
            threads: 2,
            memory_mib: 96,
            slab: SLAB,
        }
    }
}

#[derive(Serialize, Debug)]
pub struct Report {
    pub rate: u32,
    pub frames: usize,
    pub requested_threads: usize,
    pub active_threads: usize,
    pub slab_frames: usize,
    pub estimated_engine_memory_bytes: usize,
    pub raw_peak: f32,
    pub master_peak: f32,
    pub neural: Option<FitReport>,
}

struct Event {
    start: usize,
    gate: usize,
    pitch_hz: f32,
    velocity: u8,
    glide_cents: i16,
    glide_ms: u16,
    seed: u64,
}

struct TrackState<'a> {
    track: &'a Track,
    events: Vec<Event>,
    voices: Vec<Voice>,
    next: usize,
    rate: u32,
    gain: Stereo,
    ring: Vec<Stereo>,
    cursor: usize,
    tap: usize,
    kicks: &'a [usize],
    kick: usize,
    tone_lane: Vec<(usize, f32)>,
    motion_lane: Vec<(usize, f32)>,
    gain_lane: Vec<(usize, f32)>,
    tone_buf: Vec<f32>,
    motion_buf: Vec<f32>,
    hpf: Option<TrackHpf>,
    chorus: Option<Chorus>,
    delay_fx: Option<PingPongDelay>,
    air_shelf: Option<AirShelf>,
    piano_board: Option<PianoBoard>,
}

fn delays(score: &Score, rate: u32) -> (usize, usize) {
    (
        score.frame(PPQ * 3 / 4, rate),
        score.frame(PPQ * 5 / 4, rate),
    )
}

fn playable(rate: u32, kind: Kind, hz: f32) -> bool {
    kind.percussion() || hz < rate as f32 * 0.45
}

fn preflight(score: &Score, opt: Options) -> Result<(usize, usize)> {
    score.validate()?;
    check_rate(opt.rate)?;
    require(
        (1..=64).contains(&opt.threads)
            && (4..=1024).contains(&opt.memory_mib)
            && (128..=65_536).contains(&opt.slab),
        "expected 1..=64 threads, 4..=1024 MiB and 128..=65536 slab frames",
    )?;
    let frames = score.frame(score.total_ticks(), opt.rate) + opt.rate as usize * TAIL_SECONDS;
    // One RIFF data chunk uses a 32-bit size, plus container headers.
    require(
        frames < (u32::MAX as usize - 128) / size_of::<Stereo>(),
        "score exceeds WAV RIFF size limit",
    )?;
    let (_, tap) = delays(score, opt.rate);
    let mut bytes = (score.tracks.len() + 2) * opt.slab * size_of::<Stereo>();
    bytes += score.tracks.len() * MAX_VOICES_PER_TRACK * size_of::<Voice>();
    // Includes wavetable bank, FFT work arrays, and bounded per-track WAV writer buffers.
    if score
        .tracks
        .iter()
        .any(|track| track.instrument.kind == Kind::Orbit)
    {
        // Shared polygon tables and FFT setup scratch.
        bytes += 1024 * 1024;
    }
    if score.tracks.iter().any(|track| track.reverb > 0.0) {
        let rev_bytes = BusReverb::new(score, opt.rate).memory_bytes();
        bytes += rev_bytes + 2 * opt.slab * size_of::<Stereo>() + 65_536;
    }
    bytes += 2 * 1024 * 1024 + score.tracks.len() * 65_536;
    for track in &score.tracks {
        bytes += track.notes.len() * (size_of::<Event>() + size_of::<usize>());
        bytes += track.automation.len() * size_of::<(usize, f32)>();
        if track
            .automation
            .iter()
            .any(|p| matches!(p.target, ControlTarget::Tone | ControlTarget::Motion))
        {
            bytes += 2 * opt.slab * size_of::<f32>();
        }
        if track.space > 0.0 {
            bytes += tap * size_of::<Stereo>();
        }
        if track.chorus > 0.0 {
            bytes += Chorus::new(opt.rate, track.chorus).memory_bytes();
        }
        if track.delay > 0.0 {
            bytes += PingPongDelay::new(opt.rate, score.tempo_us, track.delay).memory_bytes();
        }
        // Half-open voice intervals. Ends sort before starts at equal frame positions.
        let mut endpoints = Vec::with_capacity(track.notes.len() * 2);
        let tail = (track.instrument.release_s * opt.rate as f32).ceil() as usize;
        for note in &track.notes {
            let hz = note.pitch.hz();
            if !playable(opt.rate, track.instrument.kind, hz) {
                continue;
            }
            let start = score.frame(note.tick, opt.rate);
            let gate = score
                .frame(note.tick + note.duration, opt.rate)
                .max(start + 1);
            let guide = match track.instrument.kind {
                Kind::Waveguide => (opt.rate as f32 / hz + 2.0) as isize * 4,
                Kind::Cascade => cascade_voice_bytes() as isize,
                Kind::Reese => reese_voice_bytes() as isize,
                Kind::SpectralPad => spectral_pad_voice_bytes() as isize,
                Kind::WavePacket => wave_packet_voice_bytes() as isize,
                Kind::AnalogBrass => analog_brass_voice_bytes() as isize,
                Kind::PulseBass => pulse_bass_voice_bytes() as isize,
                Kind::HyperGlass => hyper_glass_voice_bytes() as isize,
                Kind::PrismPluck => prism_pluck_voice_bytes() as isize,
                Kind::GrandPiano => grand_piano_voice_bytes() as isize,
                Kind::ConcertGrand => concert_grand_voice_bytes() as isize,
                Kind::FlueOrgan => flue_organ_voice_bytes(opt.rate, hz) as isize,
                _ => 0,
            };
            endpoints.extend([(start, 1, guide), (gate + tail, -1, -guide)]);
        }
        endpoints.sort_unstable();
        let (mut poly, mut memory, mut peak_memory) = (0, 0, 0);
        bytes += endpoints.capacity() * size_of::<(usize, i32, isize)>();
        for (_, voices, storage) in endpoints {
            poly += voices;
            memory += storage;
            peak_memory = peak_memory.max(memory);
            require(
                poly <= MAX_VOICES_PER_TRACK as i32,
                "track exceeds 128 simultaneous voices including releases",
            )?;
        }
        bytes += peak_memory as usize;
    }
    require(
        bytes <= opt.memory_mib * 1024 * 1024,
        format!(
            "engine needs about {:.1} MiB for buffers and voice state",
            bytes as f64 / 1_048_576.0
        ),
    )?;
    Ok((frames, bytes))
}

fn eval_lane(cursor: &mut usize, lane: &[(usize, f32)], frame: usize, fallback: f32) -> f32 {
    if lane.is_empty() {
        return fallback;
    }
    // Each slab visits frames in order. Consume all points rounded to this frame.
    while *cursor < lane.len() && lane[*cursor].0 <= frame {
        *cursor += 1;
    }
    let idx = *cursor;
    if idx == 0 {
        lane[0].1
    } else if idx == lane.len() {
        lane[idx - 1].1
    } else {
        let (f0, v0) = lane[idx - 1];
        let (f1, v1) = lane[idx];
        if f1 <= f0 {
            v1
        } else {
            let t = (frame - f0) as f32 / (f1 - f0) as f32;
            v0 + (v1 - v0) * t
        }
    }
}

impl<'a> TrackState<'a> {
    fn new(score: &'a Score, index: usize, rate: u32, kicks: &'a [usize]) -> Self {
        let track = &score.tracks[index];
        let events = track
            .notes
            .iter()
            .enumerate()
            .filter_map(|(event, note)| {
                let start = score.frame(note.tick, rate);
                let gate = score.frame(note.tick + note.duration, rate).max(start + 1);
                let pitch_hz = note.pitch.hz();
                playable(rate, track.instrument.kind, pitch_hz).then(|| Event {
                    start,
                    gate,
                    pitch_hz,
                    velocity: note.velocity,
                    glide_cents: note.glide_cents,
                    glide_ms: note.glide_ms,
                    seed: derive(score.seed, &[0x564f4943, index as u64, event as u64]),
                })
            })
            .collect();
        let mut tone_lane = Vec::new();
        let mut motion_lane = Vec::new();
        let mut gain_lane = Vec::new();
        for point in &track.automation {
            let entry = (score.frame(point.tick, rate), point.value);
            match point.target {
                ControlTarget::Tone => tone_lane.push(entry),
                ControlTarget::Motion => motion_lane.push(entry),
                ControlTarget::Gain => gain_lane.push(entry),
            }
        }
        let (tap, delay) = delays(score, rate);
        Self {
            track,
            events,
            voices: Vec::with_capacity(MAX_VOICES_PER_TRACK),
            next: 0,
            rate,
            gain: pan(track.gain, track.pan),
            ring: vec![[0.0; 2]; if track.space > 0.0 { delay } else { 0 }],
            cursor: 0,
            tap,
            kicks,
            kick: 0,
            tone_lane,
            motion_lane,
            gain_lane,
            tone_buf: Vec::new(),
            motion_buf: Vec::new(),
            hpf: (track.hpf_hz > 0.0).then(|| TrackHpf::new(track.hpf_hz, rate)),
            chorus: (track.chorus > 0.0).then(|| Chorus::new(rate, track.chorus)),
            delay_fx: (track.delay > 0.0)
                .then(|| PingPongDelay::new(rate, score.tempo_us, track.delay)),
            air_shelf: (track.air > 0.0).then(|| AirShelf::new(rate, track.air)),
            piano_board: (track.instrument.kind == Kind::ConcertGrand).then(|| {
                PianoBoard::new(
                    rate,
                    track.instrument.piano_model.unwrap_or_default().soundboard,
                )
            }),
        }
    }

    fn process(&mut self, start: usize, out: &mut [Stereo], bank: Option<&WaveBank>) {
        out.fill([0.0; 2]);
        let has_controls = !self.tone_lane.is_empty() || !self.motion_lane.is_empty();
        if has_controls {
            let len = out.len();
            if self.tone_buf.len() < len {
                self.tone_buf.resize(len, 0.0);
                self.motion_buf.resize(len, 0.0);
            }
            let mut tone = self.tone_lane.partition_point(|p| p.0 < start);
            let mut motion = self.motion_lane.partition_point(|p| p.0 < start);
            for i in 0..len {
                let frame = start + i;
                self.tone_buf[i] = eval_lane(
                    &mut tone,
                    &self.tone_lane,
                    frame,
                    self.track.instrument.tone,
                );
                self.motion_buf[i] = eval_lane(
                    &mut motion,
                    &self.motion_lane,
                    frame,
                    self.track.instrument.motion,
                );
            }
        }
        let controls = has_controls.then(|| {
            let len = out.len();
            (&self.tone_buf[..len], &self.motion_buf[..len])
        });
        for voice in &mut self.voices {
            voice.render_controlled(start, out, self.gain, bank, controls);
        }
        let stop = start + out.len();
        self.voices.retain(|voice| voice.end > stop);
        for event in &self.events[self.next..] {
            if event.start >= stop {
                break;
            }
            self.next += 1;
            let mut voice = Voice::new(
                self.track.instrument,
                self.rate,
                event.pitch_hz,
                event.start,
                event.gate,
                event.velocity,
                event.seed,
            )
            .with_glide(event.glide_cents, event.glide_ms);
            voice.render_controlled(start, out, self.gain, bank, controls);
            if voice.end > stop {
                self.voices.push(voice);
            }
        }
        if let Some(board) = &mut self.piano_board {
            for sample in out.iter_mut() {
                board.process(sample);
            }
        }
        let len = self.ring.len();
        let mut kick = self.kick;
        let duck = self.track.duck;
        let drive = self.track.drive;
        let space = self.track.space;
        let mut gain_cursor = self.gain_lane.partition_point(|p| p.0 < start);
        let has_gain = !self.gain_lane.is_empty();
        let inv_attack = 1.0 / (self.rate as f32 * 0.005);
        let inv_recovery = 1.0 / (self.rate as f32 * 0.265);
        let drive_pre = 1.0 + 4.5 * drive;
        let drive_norm = 1.0 / drive_pre.tanh();
        let drive_trim = 1.0 - 0.18 * drive;
        for (i, sample) in out.iter_mut().enumerate() {
            let frame = start + i;
            if has_gain {
                let g = eval_lane(&mut gain_cursor, &self.gain_lane, frame, 1.0);
                sample[0] *= g;
                sample[1] *= g;
            }
            if duck > 0.0 {
                while kick < self.kicks.len() && self.kicks[kick] <= frame {
                    kick += 1;
                }
                if kick > 0 {
                    let age = (frame - self.kicks[kick - 1]) as f32;
                    let envelope = smooth(age * inv_attack) * (1.0 - smooth(age * inv_recovery));
                    let gain = 1.0 - duck * envelope;
                    sample[0] *= gain;
                    sample[1] *= gain;
                }
            }
            if let Some(hpf) = &mut self.hpf {
                hpf.process(sample);
            }
            if drive > 0.0 {
                for ch in sample.iter_mut() {
                    let x = *ch;
                    let sat = (x * drive_pre + 0.12 * drive * x * x).tanh() * drive_norm;
                    *ch = (x + drive * (sat - x)) * drive_trim;
                }
            }
            if let Some(chorus) = &mut self.chorus {
                chorus.process(sample);
            }
            if let Some(delay_fx) = &mut self.delay_fx {
                delay_fx.process(sample);
            }
            if let Some(air_shelf) = &mut self.air_shelf {
                air_shelf.process(sample);
            }
            if len > 0 {
                let first = if self.cursor >= self.tap {
                    self.cursor - self.tap
                } else {
                    self.cursor + len - self.tap
                };
                let a = self.ring[first];
                let b = self.ring[self.cursor];
                self.ring[self.cursor] = *sample;
                sample[0] += space * (0.31 * a[1] + 0.17 * b[0]);
                sample[1] += space * (0.31 * a[0] + 0.17 * b[1]);
                self.cursor += 1;
                if self.cursor == len {
                    self.cursor = 0;
                }
            }
        }
        self.kick = kick;
    }
}

pub trait Sink {
    fn stem(&mut self, _index: usize, _data: &[Stereo]) -> Result<()> {
        Ok(())
    }
    fn mix(&mut self, raw: &[Stereo], master: &[Stereo]) -> Result<()>;
}

enum ReverbKernel {
    Standard(Reverb),
    Hall(HallReverb),
}

struct BusReverb {
    kernel: ReverbKernel,
    pre_delay: Vec<Stereo>,
    cursor: usize,
}

impl BusReverb {
    fn new(score: &Score, rate: u32) -> Self {
        let kernel = match score.room {
            Some(room) => match room.mode {
                RoomMode::Standard => ReverbKernel::Standard(Reverb::with_shape(
                    rate,
                    room.decay_s,
                    room.damping_hz,
                    room.low_cut_hz,
                )),
                RoomMode::Hall => ReverbKernel::Hall(HallReverb::with_shape(
                    rate,
                    room.decay_s,
                    room.damping_hz,
                    room.low_cut_hz,
                )),
            },
            None if score.master_glue => ReverbKernel::Hall(HallReverb::new(rate)),
            None => ReverbKernel::Standard(Reverb::new(rate)),
        };
        let ms = score.room.map_or(0, |room| u32::from(room.pre_delay_ms));
        let frames = (rate * ms + 500) / 1000;
        Self {
            kernel,
            pre_delay: vec![[0.0; 2]; frames as usize],
            cursor: 0,
        }
    }

    fn memory_bytes(&self) -> usize {
        let kernel_bytes = match &self.kernel {
            ReverbKernel::Standard(r) => r.memory_bytes(),
            ReverbKernel::Hall(r) => r.memory_bytes(),
        };
        kernel_bytes + self.pre_delay.len() * size_of::<Stereo>()
    }

    fn process(&mut self, input: &mut [Stereo], out: &mut [Stereo]) {
        if !self.pre_delay.is_empty() {
            for sample in input.iter_mut() {
                std::mem::swap(sample, &mut self.pre_delay[self.cursor]);
                self.cursor += 1;
                if self.cursor == self.pre_delay.len() {
                    self.cursor = 0;
                }
            }
        }
        match &mut self.kernel {
            ReverbKernel::Standard(r) => r.process(input, out),
            ReverbKernel::Hall(r) => r.process(input, out),
        }
    }
}

struct Mixer<'a, S> {
    sink: &'a mut S,
    raw: Vec<Stereo>,
    master: Vec<Stereo>,
    reverb_sends: Vec<f32>,
    reverb: Option<BusReverb>,
    reverb_send: Vec<Stereo>,
    reverb_out: Vec<Stereo>,
    master_glue: Option<MasterGlue>,
    raw_peak: f32,
    master_peak: f32,
    frames: usize,
    fade: usize,
}

fn master_sample(x: f32) -> f32 {
    let magnitude = x.abs();
    let excess = (magnitude - 0.80).max(0.0);
    if excess == 0.0 {
        x
    } else {
        (0.80 + excess / (1.0 + excess * 5.5)).copysign(x)
    }
}

impl<S: Sink> Mixer<'_, S> {
    fn add(&mut self, index: usize, start: usize, data: &mut [Stereo]) -> Result<()> {
        let send = self.reverb_sends[index];
        for (i, (raw, sample)) in self.raw.iter_mut().zip(data.iter_mut()).enumerate() {
            if send > 0.0 {
                self.reverb_send[i][0] += sample[0] * send;
                self.reverb_send[i][1] += sample[1] * send;
            }
            let left = self.frames - (start + i) - 1;
            if left < self.fade {
                let gain = left as f32 / self.fade as f32;
                sample[0] *= gain;
                sample[1] *= gain;
            }
            raw[0] += sample[0];
            raw[1] += sample[1];
        }
        self.sink.stem(index, data)
    }

    fn finish_reverb(&mut self, count: usize, start: usize, len: usize) -> Result<()> {
        if let Some(reverb) = &mut self.reverb {
            reverb.process(&mut self.reverb_send[..len], &mut self.reverb_out[..len]);
            for (i, (raw, sample)) in self.raw[..len]
                .iter_mut()
                .zip(&mut self.reverb_out[..len])
                .enumerate()
            {
                let left = self.frames - (start + i) - 1;
                if left < self.fade {
                    let gain = left as f32 / self.fade as f32;
                    sample[0] *= gain;
                    sample[1] *= gain;
                }
                raw[0] += sample[0];
                raw[1] += sample[1];
            }
            self.sink.stem(count, &self.reverb_out[..len])?;
            self.reverb_send[..len].fill([0.0; 2]);
        }
        Ok(())
    }

    fn write(&mut self, start: usize, len: usize) -> Result<()> {
        for (i, (raw, master)) in self.raw[..len].iter().zip(&mut self.master).enumerate() {
            let glued = match &mut self.master_glue {
                Some(glue) => {
                    let mut glued = glue.process(*raw);
                    let left = self.frames - (start + i) - 1;
                    if left < self.fade {
                        let gain = left as f32 / self.fade as f32;
                        glued[0] *= gain;
                        glued[1] *= gain;
                    }
                    glued
                }
                None => *raw,
            };
            for ch in 0..2 {
                require(
                    raw[ch].is_finite() && glued[ch].is_finite(),
                    "nonfinite mix sample",
                )?;
                self.raw_peak = self.raw_peak.max(raw[ch].abs());
                master[ch] = master_sample(glued[ch]);
                self.master_peak = self.master_peak.max(master[ch].abs());
            }
        }
        self.sink.mix(&self.raw[..len], &self.master[..len])?;
        self.raw[..len].fill([0.0; 2]);
        Ok(())
    }
}

pub fn process(score: &Score, opt: Options, sink: &mut impl Sink) -> Result<Report> {
    let (frames, bytes) = preflight(score, opt)?;
    let count = score.tracks.len();
    let worker_count = opt.threads.min(count);
    let mut kicks: Vec<_> = score
        .tracks
        .iter()
        .filter(|t| {
            matches!(
                t.instrument.kind,
                Kind::Kick | Kind::PunchKick | Kind::SubBoom | Kind::TunedDrop
            )
        })
        .flat_map(|t| t.notes.iter().map(|n| score.frame(n.tick, opt.rate)))
        .collect();
    kicks.sort_unstable();
    kicks.dedup();
    let (bank, neural) = if score
        .tracks
        .iter()
        .any(|t| t.instrument.kind == Kind::Neural)
    {
        let (model, report) = Model::fit(score.seed);
        (Some(WaveBank::bake(&model, opt.rate)), Some(report))
    } else {
        (None, None)
    };
    let bank_ref = bank.as_ref();
    let has_reverb = score.tracks.iter().any(|t| t.reverb > 0.0);
    let mut mixer = Mixer {
        sink,
        raw: vec![[0.0; 2]; opt.slab],
        master: vec![[0.0; 2]; opt.slab],
        reverb_sends: score.tracks.iter().map(|t| t.reverb).collect(),
        reverb: has_reverb.then(|| BusReverb::new(score, opt.rate)),
        reverb_send: if has_reverb {
            vec![[0.0; 2]; opt.slab]
        } else {
            Vec::new()
        },
        reverb_out: if has_reverb {
            vec![[0.0; 2]; opt.slab]
        } else {
            Vec::new()
        },
        master_glue: score.master_glue.then(|| MasterGlue::new(opt.rate)),
        raw_peak: 0.0,
        master_peak: 0.0,
        frames,
        fade: opt.rate as usize / 10,
    };
    if worker_count == 1 {
        let mut states: Vec<_> = (0..count)
            .map(|index| TrackState::new(score, index, opt.rate, &kicks))
            .collect();
        let mut stem = vec![[0.0; 2]; opt.slab];
        for start in (0..frames).step_by(opt.slab) {
            let len = (frames - start).min(opt.slab);
            for (idx, state) in states.iter_mut().enumerate() {
                state.process(start, &mut stem[..len], bank_ref);
                mixer.add(idx, start, &mut stem[..len])?;
            }
            mixer.finish_reverb(count, start, len)?;
            mixer.write(start, len)?;
        }
    } else {
        thread::scope(|scope| -> Result<()> {
            let mut workers = Vec::new();
            let kicks = &kicks;
            for worker in 0..worker_count {
                let first = worker * count / worker_count;
                let stop = (worker + 1) * count / worker_count;
                let (send, receive) = sync_channel::<Vec<Vec<Stereo>>>(0);
                let (recycle, recycled) = sync_channel(0);
                thread::Builder::new()
                    .name(format!("bangerlab-track-{worker}"))
                    .spawn_scoped(scope, move || {
                        let mut states: Vec<_> = (first..stop)
                            .map(|idx| TrackState::new(score, idx, opt.rate, kicks))
                            .collect();
                        let mut rows = vec![vec![[0.0; 2]; opt.slab]; stop - first];
                        for start in (0..frames).step_by(opt.slab) {
                            let len = (frames - start).min(opt.slab);
                            for (state, row) in states.iter_mut().zip(&mut rows) {
                                state.process(start, &mut row[..len], bank_ref);
                            }
                            if send.send(rows).is_err() {
                                break;
                            }
                            let Ok(returned) = recycled.recv() else { break };
                            rows = returned;
                        }
                    })?;
                workers.push((first, receive, recycle));
            }
            for start in (0..frames).step_by(opt.slab) {
                let len = (frames - start).min(opt.slab);
                for (first, receive, recycle) in &workers {
                    let mut rows = receive.recv()?;
                    for (offset, row) in rows.iter_mut().enumerate() {
                        mixer.add(first + offset, start, &mut row[..len])?;
                    }
                    recycle.send(rows)?;
                }
                mixer.finish_reverb(count, start, len)?;
                mixer.write(start, len)?;
            }
            Ok(())
        })?;
    }
    Ok(Report {
        rate: opt.rate,
        frames,
        requested_threads: opt.threads,
        active_threads: worker_count,
        slab_frames: opt.slab,
        estimated_engine_memory_bytes: bytes,
        raw_peak: mixer.raw_peak,
        master_peak: mixer.master_peak,
        neural,
    })
}

#[test]
fn lane_cursor_matches_random_access() {
    let points = [(2, 0.1f32), (9, 0.7), (9, 0.2), (23, 0.9)];
    for start in 0..30 {
        let mut cursor = points.partition_point(|p| p.0 < start);
        for frame in start..32 {
            let idx = points.partition_point(|p| p.0 <= frame);
            let expected = match idx {
                0 => points[0].1,
                4 => points[3].1,
                _ => {
                    let (a, x) = points[idx - 1];
                    let (b, y) = points[idx];
                    x + (y - x) * ((frame - a) as f32 / (b - a) as f32)
                }
            };
            assert_eq!(
                eval_lane(&mut cursor, &points, frame, 0.0).to_bits(),
                expected.to_bits()
            );
        }
    }
}

#[test]
fn preflight_and_render_hyper_glass_and_prism_pluck() {
    use crate::music::{Note, Pitch};
    let make_track = |name: &str, kind: Kind, midi: u8| Track {
        name: name.into(),
        instrument: crate::dsp::Instrument::preset(kind),
        program: 81,
        gain: 0.55,
        pan: 0.0,
        space: 0.0,
        duck: 0.0,
        drive: 0.0,
        reverb: 0.0,
        hpf_hz: 0.0,
        chorus: 0.0,
        delay: 0.0,
        air: 0.0,
        notes: vec![Note {
            tick: 0,
            duration: PPQ,
            pitch: Pitch { midi, cents: 0 },
            velocity: 108,
            glide_cents: 0,
            glide_ms: 0,
        }],
        automation: vec![],
    };
    let score = Score {
        schema: crate::SCHEMA,
        seed: 2026,
        bars: 1,
        tempo_us: 500_000,
        meter: [4, 4],
        timing: vec![],
        genre: crate::music::Genre {
            schema: crate::SCHEMA,
            name: "afterglow-test".into(),
            bpm: 120.0,
            darkness: 0.4,
            density: 0.5,
            swing: 0.0,
            tension: 0.4,
            drive: 0.3,
            space: 0.5,
            motif: 0.6,
        },
        creativity: 0.5,
        root_midi: 57,
        motif: vec![0, 3, 7, 10],
        phrases: vec![],
        sections: vec![crate::music::Section {
            start_bar: 0,
            bars: 1,
            kind: crate::music::SectionKind::Theme,
        }],
        harmony: vec![],
        master_glue: false,
        room: None,
        tracks: vec![
            make_track("glass", Kind::HyperGlass, 60),
            make_track("pluck", Kind::PrismPluck, 72),
        ],
    };
    struct Collect(Vec<Stereo>);
    impl Sink for Collect {
        fn mix(&mut self, _raw: &[Stereo], master: &[Stereo]) -> Result<()> {
            self.0.extend_from_slice(master);
            Ok(())
        }
    }
    let mut s1 = Collect(Vec::new());
    let mut s2 = Collect(Vec::new());
    let r1 = process(&score, Options { rate: 48_000, threads: 1, ..Options::default() }, &mut s1).unwrap();
    let r2 = process(&score, Options { rate: 48_000, threads: 2, ..Options::default() }, &mut s2).unwrap();
    assert!(r1.master_peak > 0.05 && r1.master_peak < 1.0);
    assert_eq!(s1.0.len(), s2.0.len());
    assert_eq!(*s1.0.last().unwrap(), [0.0, 0.0]);
    for (a, b) in s1.0.iter().zip(s2.0.iter()) {
        assert_eq!(a[0].to_bits(), b[0].to_bits());
        assert_eq!(a[1].to_bits(), b[1].to_bits());
    }
    assert_eq!(r1.estimated_engine_memory_bytes, r2.estimated_engine_memory_bytes);
}
