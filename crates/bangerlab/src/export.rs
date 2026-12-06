//! Float WAV and Standard MIDI File type 1 export.
use crate::{
    dsp::Stereo,
    music::{Score, Track, PPQ},
    render::{self, Report, Sink},
    save_json, Result, SCHEMA,
};
use hound::{SampleFormat, WavSpec, WavWriter};
use serde::Serialize;
use std::{
    fs::{self, File, OpenOptions},
    io::{BufWriter, Write},
    path::Path,
};

pub type FloatWav = WavWriter<BufWriter<File>>;

pub fn float_wav(path: &Path, rate: u32) -> Result<FloatWav> {
    let file = OpenOptions::new().create_new(true).write(true).open(path)?;
    Ok(WavWriter::new(
        BufWriter::with_capacity(65_536, file),
        WavSpec {
            channels: 2,
            sample_rate: rate,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        },
    )?)
}

pub fn samples(writer: &mut FloatWav, frames: &[Stereo]) -> Result<()> {
    for &[left, right] in frames {
        writer.write_sample(left)?;
        writer.write_sample(right)?;
    }
    Ok(())
}

struct Files {
    stems: Vec<FloatWav>,
    raw: FloatWav,
    master: FloatWav,
}
impl Sink for Files {
    fn stem(&mut self, index: usize, data: &[Stereo]) -> Result<()> {
        if let Some(writer) = self.stems.get_mut(index) {
            samples(writer, data)?;
        }
        Ok(())
    }
    fn mix(&mut self, raw: &[Stereo], master: &[Stereo]) -> Result<()> {
        samples(&mut self.raw, raw)?;
        samples(&mut self.master, master)
    }
}

#[derive(Serialize)]
struct Manifest<'a> {
    schema: u32,
    engine: &'a str,
    seed: u64,
    score: &'a str,
    midi: &'a str,
    raw: &'a str,
    master: &'a str,
    stems: Vec<String>,
    midi_notes_rounded: usize,
    midi_same_pitch_gates_trimmed: usize,
    render: &'a Report,
}

pub fn bundle(path: &Path, score: &Score, opts: render::Options, stems: bool) -> Result<Report> {
    score.validate()?;
    fs::create_dir(path)?;
    let mut stem_paths = Vec::new();
    if stems {
        fs::create_dir(path.join("stems"))?;
        for (i, track) in score.tracks.iter().enumerate() {
            stem_paths.push(format!("stems/{:02}-{}.wav", i + 1, track.name));
        }
        if score.tracks.iter().any(|t| t.reverb > 0.0) {
            stem_paths.push(format!("stems/{:02}-reverb.wav", score.tracks.len() + 1));
        }
    }
    let mut files = Files {
        stems: stem_paths
            .iter()
            .map(|relative| float_wav(&path.join(relative), opts.rate))
            .collect::<Result<_>>()?,
        raw: float_wav(&path.join("raw.wav"), opts.rate)?,
        master: float_wav(&path.join("master.wav"), opts.rate)?,
    };
    let report = render::process(score, opts, &mut files)?;
    files.master.finalize()?;
    files.raw.finalize()?;
    for wav in files.stems {
        wav.finalize()?;
    }
    let stats = midi(&path.join("score.mid"), score)?;
    save_json(&path.join("score.json"), score)?;
    save_json(
        &path.join("manifest.json"),
        &Manifest {
            schema: SCHEMA,
            engine: env!("CARGO_PKG_VERSION"),
            seed: score.seed,
            score: "score.json",
            midi: "score.mid",
            raw: "raw.wav",
            master: "master.wav",
            stems: stem_paths,
            midi_notes_rounded: stats.rounded,
            midi_same_pitch_gates_trimmed: stats.trimmed,
            render: &report,
        },
    )?;
    Ok(report)
}

#[derive(Default)]
pub struct MidiReport {
    pub rounded: usize,
    pub trimmed: usize,
}

fn variable(bytes: &mut Vec<u8>, mut value: u32) {
    let mut scratch = [0u8; 4];
    let mut pos = 3;
    scratch[pos] = (value & 0x7f) as u8;
    while value >= 128 {
        value >>= 7;
        pos -= 1;
        scratch[pos] = (value & 0x7f) as u8 | 0x80;
    }
    bytes.extend_from_slice(&scratch[pos..]);
}

fn chunk(writer: &mut impl Write, bytes: &[u8]) -> Result<()> {
    writer.write_all(b"MTrk")?;
    writer.write_all(&(bytes.len() as u32).to_be_bytes())?;
    writer.write_all(bytes)?;
    Ok(())
}

fn end_track(bytes: &mut Vec<u8>, total: u32, last: u32) {
    variable(bytes, total - last);
    bytes.extend_from_slice(&[0xff, 0x2f, 0]);
}

fn track_events(
    track: &Track,
    channel: u8,
    port: u8,
    total: u32,
    report: &mut MidiReport,
) -> Vec<u8> {
    let mut bytes = vec![0, 0xff, 0x03];
    variable(&mut bytes, track.name.len() as u32);
    bytes.extend_from_slice(track.name.as_bytes());
    bytes.extend_from_slice(&[0, 0xff, 0x21, 1, port]);
    if !track.instrument.kind.percussion() {
        bytes.extend_from_slice(&[0, 0xc0 | channel, track.program]);
    }
    let mut events = Vec::with_capacity(track.notes.len() * 2);
    let mut next_start = [u32::MAX; 128];
    for n in track.notes.iter().rev() {
        let pitch = (f32::from(n.pitch.midi) + f32::from(n.pitch.cents) / 100.0)
            .round()
            .clamp(0.0, 127.0) as u8;
        report.rounded += usize::from(n.pitch.cents != 0);
        let end = (n.tick + n.duration).min(next_start[usize::from(pitch)]);
        if end != n.tick + n.duration {
            report.trimmed += 1;
        }
        if end > n.tick {
            events.push((n.tick, 1, pitch, n.velocity));
            events.push((end, 0, pitch, 0));
        }
        next_start[usize::from(pitch)] = n.tick;
    }
    events.sort_unstable();
    let mut last = 0;
    for (tick, on, pitch, velocity) in events {
        variable(&mut bytes, tick - last);
        bytes.extend_from_slice(&[
            if on == 1 {
                0x90 | channel
            } else {
                0x80 | channel
            },
            pitch,
            velocity,
        ]);
        last = tick;
    }
    end_track(&mut bytes, total, last);
    bytes
}

pub fn midi(path: &Path, score: &Score) -> Result<MidiReport> {
    score.validate()?;
    let mut file = BufWriter::new(OpenOptions::new().create_new(true).write(true).open(path)?);
    file.write_all(b"MThd\0\0\0\x06\0\x01")?;
    file.write_all(&((score.tracks.len() + 1) as u16).to_be_bytes())?;
    file.write_all(&(PPQ as u16).to_be_bytes())?;
    let total = score.total_ticks();
    let mut conductor = Vec::new();
    let mut previous_tick = 0;
    for (tick, point) in score.conductor() {
        variable(&mut conductor, tick - previous_tick);
        conductor.extend_from_slice(&[0xff, 0x51, 3]);
        conductor.extend_from_slice(&point.tempo_us.to_be_bytes()[1..]);
        conductor.extend_from_slice(&[
            0,
            0xff,
            0x58,
            4,
            point.meter[0],
            point.meter[1].trailing_zeros() as u8,
            24,
            8,
        ]);
        previous_tick = tick;
    }
    end_track(&mut conductor, total, previous_tick);
    chunk(&mut file, &conductor)?;

    let mut pitched = 0;
    let mut stats = MidiReport::default();
    for track in &score.tracks {
        let (channel, port) = if track.instrument.kind.percussion() {
            (9, 0)
        } else {
            let within = pitched % 15;
            let target = (within + u8::from(within >= 9), pitched / 15);
            pitched += 1;
            target
        };
        chunk(
            &mut file,
            &track_events(track, channel, port, total, &mut stats),
        )?;
    }
    file.flush()?;
    Ok(stats)
}
