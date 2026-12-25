use std::f32::consts::TAU;

use godot::classes::{
    AudioStream, AudioStreamPlayer, AudioStreamWav, Node2D, audio_stream_wav::Format,
    node::ProcessMode,
};
use godot::prelude::*;

const SAMPLE_RATE: i32 = 44_100;

/// Synthesizes and plays lightweight procedural game audio effects (no external audio assets).
pub struct AudioSystem {
    shutter_player: Gd<AudioStreamPlayer>,
}

impl AudioSystem {
    pub fn new(parent: &mut Node2D) -> Self {
        let mut player = AudioStreamPlayer::new_alloc();
        player.set_name("ShutterAudioPlayer");
        player.set_process_mode(ProcessMode::ALWAYS);

        let stream = synthesize_camera_shutter();
        player.set_stream(&stream.upcast::<AudioStream>());
        parent.add_child(&player);

        Self {
            shutter_player: player,
        }
    }

    pub fn play_shutter(&mut self) {
        self.shutter_player.play();
    }
}

/// Synthesizes a crisp two-stage mechanical DSLR shutter sound ("ka-chik!") as 16-bit mono PCM.
fn synthesize_camera_shutter() -> Gd<AudioStreamWav> {
    let duration_sec = 0.16_f32;
    let total_samples = (SAMPLE_RATE as f32 * duration_sec) as usize;
    let mut bytes = Vec::with_capacity(total_samples * 2);

    // Deterministic xorshift PRNG for crisp band-shaped noise bursts.
    let mut seed: u32 = 0xA341_316C;
    let mut prev_noise = 0.0_f32;

    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;

        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = ((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
        // High-pass emphasis for mechanical metallic crispness.
        let crisp = white - 0.65 * prev_noise;
        prev_noise = white;

        // Stage 1 (0.000s): mirror slap + first curtain snap.
        let env1 = (-t * 115.0).exp();
        let body1 = (TAU * 920.0 * t).sin() * (-t * 160.0).exp() * 0.45
            + (TAU * 2450.0 * t).sin() * (-t * 210.0).exp() * 0.25;
        let click1 = (crisp * 0.72 + body1) * env1;

        // Stage 2 (0.062s): second curtain close ("chik!").
        let t2 = t - 0.062;
        let click2 = if t2 >= 0.0 {
            let env2 = (-t2 * 145.0).exp();
            let body2 = (TAU * 1380.0 * t2).sin() * (-t2 * 190.0).exp() * 0.40
                + (TAU * 3600.0 * t2).sin() * (-t2 * 260.0).exp() * 0.30;
            (crisp * 0.85 + body2) * env2
        } else {
            0.0
        };

        let sample = ((click1 + click2) * 0.85).clamp(-1.0, 1.0);
        let pcm = (sample * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }

    let mut wav = AudioStreamWav::new_gd();
    wav.set_format(Format::FORMAT_16_BITS);
    wav.set_mix_rate(SAMPLE_RATE);
    wav.set_stereo(false);
    wav.set_data(&PackedByteArray::from(bytes.as_slice()));
    wav
}
