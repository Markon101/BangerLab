//! Onset-based ensemble dynamics. Gates and event order stay intact.
use super::{Score, Track, PPQ};
use crate::{dsp::Kind, require, Result};
use serde::Serialize;

#[derive(Default, Serialize)]
pub struct Changes {
    pub track: String,
    pub softer: usize,
    pub stronger: usize,
}

pub(super) fn player(track: &Track) -> bool {
    let kind = track.instrument.kind;
    !kind.percussion()
        && !matches!(
            kind,
            Kind::Bass
                | Kind::Reese
                | Kind::PulseBass
                | Kind::Rumble
                | Kind::TunedDrop
                | Kind::Swell
                | Kind::Riser
        )
}

// Keep the longest gate for each pitch, including overlapping unisons.
#[derive(Default)]
struct Activity {
    next: usize,
    held: std::collections::BTreeMap<i16, u32>,
    last: Option<u32>,
}
impl Activity {
    fn advance(&mut self, track: &Track, tick: u32) {
        self.held.retain(|_, end| *end > tick);
        while let Some(n) = track.notes.get(self.next).filter(|n| n.tick <= tick) {
            self.next += 1;
            self.last = Some(n.tick);
            let end = n.tick + n.duration;
            if end > tick {
                let key = i16::from(n.pitch.midi) * 100 + n.pitch.cents;
                let slot = self.held.entry(key).or_default();
                *slot = (*slot).max(end);
            }
        }
    }
    fn pressure(&self, pitch: i16, tick: u32) -> f32 {
        let Some(distance) = self.held.keys().map(|p| p.abs_diff(pitch)).min() else {
            return 0.0;
        };
        let overlap = (1.0 - f32::from(distance) / 1200.0).max(0.0);
        let attack = if self.last.is_some_and(|t| tick - t < PPQ / 8) {
            1.0
        } else {
            0.65
        };
        let density = 1.0 + 0.12 * (self.held.len() - 1).min(3) as f32;
        (overlap * attack * density).min(1.0)
    }
}

pub fn arrange(
    score: &Score,
    lead: &str,
    partner: &str,
    strength: f32,
) -> Result<(Score, Vec<Changes>)> {
    score.validate()?;
    require(
        (0.0..=1.0).contains(&strength),
        "ensemble strength must be in 0..=1",
    )?;
    let find = |name: &str| {
        score
            .tracks
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(name))
    };
    let (Some(front), Some(reply)) = (find(lead), find(partner)) else {
        return Err("unknown ensemble player".into());
    };
    require(
        front.name != reply.name
            && [front, reply]
                .iter()
                .all(|t| player(t) && !t.notes.is_empty() && t.gain > 0.0),
        "choose two distinct, nonempty pitched players with positive gain",
    )?;
    let mut out = score.clone();
    let mut report = Vec::new();
    for track in &mut out.tracks {
        if track.name == front.name || !player(track) {
            continue;
        }
        let answering = track.name == reply.name;
        let mut changes = Changes {
            track: track.name.clone(),
            ..Default::default()
        };
        let mut a = Activity::default();
        let mut b = Activity::default();
        for n in &mut track.notes {
            let pitch = i16::from(n.pitch.midi) * 100 + n.pitch.cents;
            if !answering && pitch < 4800 {
                continue;
            }
            a.advance(front, n.tick);
            b.advance(reply, n.tick);
            let lead_pressure = a.pressure(pitch, n.tick);
            let delta = if answering {
                if a.held.is_empty() && a.last.is_some() {
                    0.42
                } else {
                    -0.38 * lead_pressure
                }
            } else {
                let response = b.pressure(pitch, n.tick);
                -0.36 * lead_pressure.max(response)
            };
            let velocity = (f32::from(n.velocity) * (1.0 + strength * delta))
                .round()
                .clamp(1.0, 127.0) as u8;
            changes.softer += usize::from(velocity < n.velocity);
            changes.stronger += usize::from(velocity > n.velocity);
            n.velocity = velocity;
        }
        report.push(changes);
    }
    out.validate()?;
    Ok((out, report))
}
