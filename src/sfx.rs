//! Procedural retro sound effects synthesized in pure Rust (zero external audio files).

use std::num::NonZero;
use std::sync::Arc;
use std::time::Duration;

use bevy::audio::{AddAudioSource, ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;

const RATE: u32 = 44_100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxKind {
    Join,
    Countdown,
    Start,
    Alert,
    Boom,
    Fanfare,
    MenuTick,
    MenuConfirm,
}

#[derive(Asset, TypePath, Clone)]
pub struct SynthClip {
    samples: Arc<[f32]>,
}

pub struct SynthDecoder {
    samples: Arc<[f32]>,
    pos: usize,
}

impl Iterator for SynthDecoder {
    type Item = Sample;

    fn next(&mut self) -> Option<Self::Item> {
        let s = *self.samples.get(self.pos)?;
        self.pos += 1;
        Some(s)
    }
}

impl Source for SynthDecoder {
    fn current_span_len(&self) -> Option<usize> {
        Some(self.samples.len().saturating_sub(self.pos))
    }

    fn channels(&self) -> ChannelCount {
        NonZero::new(1).expect("1 is non-zero")
    }

    fn sample_rate(&self) -> SampleRate {
        NonZero::new(RATE).expect("RATE is non-zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(
            self.samples.len() as f32 / RATE as f32,
        ))
    }
}

impl Decodable for SynthClip {
    type Decoder = SynthDecoder;

    fn decoder(&self) -> Self::Decoder {
        SynthDecoder {
            samples: self.samples.clone(),
            pos: 0,
        }
    }
}

#[derive(Resource)]
pub struct SfxBank {
    join: Handle<SynthClip>,
    countdown: Handle<SynthClip>,
    start: Handle<SynthClip>,
    alert: Handle<SynthClip>,
    boom: Handle<SynthClip>,
    fanfare: Handle<SynthClip>,
    menu_tick: Handle<SynthClip>,
    menu_confirm: Handle<SynthClip>,
}

#[derive(Resource, Default)]
pub struct SfxQueue {
    pub pending: Vec<SfxKind>,
    pub muted: bool,
}

impl SfxQueue {
    pub fn play(&mut self, kind: SfxKind) {
        if !self.muted {
            self.pending.push(kind);
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        if self.muted {
            self.pending.clear();
        }
        self.muted
    }
}

pub fn register_sfx(app: &mut App) {
    app.add_audio_source::<SynthClip>()
        .init_resource::<SfxQueue>()
        .add_systems(Startup, build_sfx_bank)
        .add_systems(PostUpdate, play_queued_sfx);
}

fn build_sfx_bank(mut commands: Commands, mut clips: ResMut<Assets<SynthClip>>) {
    let bank = SfxBank {
        join: clips.add(SynthClip {
            samples: synth_notes(&[(523.25, 0.08), (659.25, 0.12)], 0.22).into(),
        }),
        countdown: clips.add(SynthClip {
            samples: synth_notes(&[(440.0, 0.09)], 0.20).into(),
        }),
        start: clips.add(SynthClip {
            samples: synth_notes(&[(523.25, 0.07), (659.25, 0.07), (783.99, 0.16)], 0.24).into(),
        }),
        alert: clips.add(SynthClip {
            samples: synth_notes(&[(311.13, 0.10), (233.08, 0.14)], 0.24).into(),
        }),
        boom: clips.add(SynthClip {
            samples: synth_boom(0.32, 0.30).into(),
        }),
        fanfare: clips.add(SynthClip {
            samples: synth_notes(
                &[
                    (523.25, 0.09),
                    (659.25, 0.09),
                    (783.99, 0.09),
                    (1046.50, 0.24),
                ],
                0.24,
            )
            .into(),
        }),
        menu_tick: clips.add(SynthClip {
            samples: synth_notes(&[(784.0, 0.032)], 0.14).into(),
        }),
        menu_confirm: clips.add(SynthClip {
            samples: synth_notes(&[(587.33, 0.05), (880.0, 0.09)], 0.18).into(),
        }),
    };
    commands.insert_resource(bank);
}

fn play_queued_sfx(
    mut commands: Commands,
    bank: Option<Res<SfxBank>>,
    mut queue: ResMut<SfxQueue>,
) {
    let Some(bank) = bank else {
        queue.pending.clear();
        return;
    };
    for kind in queue.pending.drain(..) {
        let handle = match kind {
            SfxKind::Join => bank.join.clone(),
            SfxKind::Countdown => bank.countdown.clone(),
            SfxKind::Start => bank.start.clone(),
            SfxKind::Alert => bank.alert.clone(),
            SfxKind::Boom => bank.boom.clone(),
            SfxKind::Fanfare => bank.fanfare.clone(),
            SfxKind::MenuTick => bank.menu_tick.clone(),
            SfxKind::MenuConfirm => bank.menu_confirm.clone(),
        };
        commands.spawn((AudioPlayer(handle), PlaybackSettings::DESPAWN));
    }
}

fn synth_notes(notes: &[(f32, f32)], volume: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for &(freq, dur) in notes {
        let count = (dur * RATE as f32) as usize;
        for i in 0..count {
            let t = i as f32 / RATE as f32;
            let env = (1.0 - (i as f32 / count as f32)).powf(0.6);
            // Soft square-ish wave (fundamental + 3rd harmonic)
            let phase = std::f32::consts::TAU * freq * t;
            let wave = (phase.sin() + 0.3 * (3.0 * phase).sin()) * 0.75;
            out.push(wave * env * volume);
        }
    }
    out
}

fn synth_boom(dur: f32, volume: f32) -> Vec<f32> {
    let count = (dur * RATE as f32) as usize;
    let mut out = Vec::with_capacity(count);
    let mut seed: u32 = 0x1234_5678;
    for i in 0..count {
        let progress = i as f32 / count as f32;
        let t = i as f32 / RATE as f32;
        let env = (1.0 - progress).powi(2);
        // Pitch-dropping bass thump + simple LCG noise crunch
        let freq = 130.0 * (1.0 - progress * 0.75);
        let thump = (std::f32::consts::TAU * freq * t).sin();
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((seed >> 16) as f32 / 32768.0) - 1.0;
        out.push((thump * 0.65 + noise * 0.35) * env * volume);
    }
    out
}
