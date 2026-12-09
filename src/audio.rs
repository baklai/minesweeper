//! Synthesised sound effects. All samples are generated once at start-up.

use rodio::{OutputStream, OutputStreamHandle, Sink, buffer::SamplesBuffer};
use std::f32::consts::TAU;

const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy)]
pub enum Sfx {
    Reveal,
    Flag,
    Explosion,
    Win,
}

const ALL_SFX: [Sfx; 4] = [Sfx::Reveal, Sfx::Flag, Sfx::Explosion, Sfx::Win];

fn tone(freq: f32, secs: f32, vol: f32) -> Vec<f32> {
    let n: usize = (SAMPLE_RATE as f32 * secs) as usize;
    (0..n)
        .map(|i| {
            let t: f32 = i as f32 / SAMPLE_RATE as f32;
            let env: f32 = (1.0 - i as f32 / n as f32).powi(2);
            let attack: f32 = (i as f32 / 200.0).min(1.0);
            (t * freq * TAU).sin() * vol * env * attack
        })
        .collect()
}

fn explosion() -> Vec<f32> {
    let n: usize = (SAMPLE_RATE as f32 * 0.9) as usize;
    let mut seed: u32 = 0x1234_5678;
    let mut lp: f32 = 0.0;
    (0..n)
        .map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise: f32 = (seed >> 8) as f32 / 8_388_608.0 - 1.0;
            lp += 0.15 * (noise - lp);
            let p: f32 = i as f32 / n as f32;
            let env: f32 = (1.0 - p).powi(3);
            let t: f32 = i as f32 / SAMPLE_RATE as f32;
            let boom: f32 = (t * 55.0 * TAU * (1.0 - p * 0.5)).sin();
            (lp * 1.8 + boom * 0.8) * env * 0.6
        })
        .collect()
}

fn samples_for(sfx: Sfx) -> Vec<f32> {
    match sfx {
        Sfx::Reveal => tone(900.0, 0.03, 0.25),
        Sfx::Flag => {
            let mut v: Vec<f32> = tone(500.0, 0.05, 0.3);
            v.extend(tone(700.0, 0.06, 0.3));
            v
        }
        Sfx::Explosion => explosion(),
        Sfx::Win => {
            let mut v: Vec<f32> = Vec::new();
            for (f, d) in [
                (523.25, 0.12),
                (659.25, 0.12),
                (783.99, 0.12),
                (1046.5, 0.4),
            ] {
                v.extend(tone(f, d, 0.3));
            }
            v
        }
    }
}

pub struct Sounds {
    stream: Option<(OutputStream, OutputStreamHandle)>,
    pub enabled: bool,
    buffers: Vec<SamplesBuffer<f32>>,
}

impl Sounds {
    pub fn new() -> Self {
        Self {
            stream: OutputStream::try_default().ok(),
            enabled: true,
            buffers: ALL_SFX
                .iter()
                .map(|&s| SamplesBuffer::new(1, SAMPLE_RATE, samples_for(s)))
                .collect(),
        }
    }

    pub fn play(&self, sfx: Sfx) {
        if !self.enabled {
            return;
        }
        let Some((_, handle)) = &self.stream else {
            return;
        };
        if let Ok(sink) = Sink::try_new(handle) {
            sink.append(self.buffers[sfx as usize].clone());
            sink.detach();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_has_audible_samples_within_range() {
        for sfx in ALL_SFX {
            let s = samples_for(sfx);
            assert!(!s.is_empty());
            assert!(s.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
            assert!(s.iter().any(|v| v.abs() > 0.01));
        }
    }

    #[test]
    fn sfx_discriminants_match_the_buffer_order() {
        for (i, sfx) in ALL_SFX.iter().enumerate() {
            assert_eq!(*sfx as usize, i);
        }
    }
}
