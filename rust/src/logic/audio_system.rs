use std::f32::consts::TAU;

use godot::classes::{
    AudioStream, AudioStreamPlayer, AudioStreamWav, Node2D,
    audio_stream_wav::{Format, LoopMode},
    node::ProcessMode,
};
use godot::prelude::*;

const SAMPLE_RATE: i32 = 44_100;

/// Synthesizes and manages procedural game audio:
/// - Dynamic looping engine/acceleration sound (pitch & volume track RPM and throttle)
/// - Dynamic looping brake/tire friction sound
/// - Bright chime when a flip `+score` popup appears
/// - Two-stage mechanical camera shutter sound on Game Over
pub struct AudioSystem {
    shutter_player: Gd<AudioStreamPlayer>,
    flip_player: Gd<AudioStreamPlayer>,
    engine_player: Gd<AudioStreamPlayer>,
    brake_player: Gd<AudioStreamPlayer>,
    smoothed_rpm: f32,
    smoothed_brake: f32,
}

impl AudioSystem {
    pub fn new(parent: &mut Node2D) -> Self {
        let mut shutter_player = AudioStreamPlayer::new_alloc();
        shutter_player.set_name("ShutterAudioPlayer");
        shutter_player.set_process_mode(ProcessMode::ALWAYS);
        shutter_player.set_stream(&synthesize_camera_shutter().upcast::<AudioStream>());
        parent.add_child(&shutter_player);

        let mut flip_player = AudioStreamPlayer::new_alloc();
        flip_player.set_name("FlipScoreAudioPlayer");
        flip_player.set_process_mode(ProcessMode::ALWAYS);
        flip_player.set_volume_db(-4.0);
        flip_player.set_stream(&synthesize_flip_chime().upcast::<AudioStream>());
        parent.add_child(&flip_player);

        let mut engine_player = AudioStreamPlayer::new_alloc();
        engine_player.set_name("EngineAudioPlayer");
        engine_player.set_process_mode(ProcessMode::ALWAYS);
        engine_player.set_volume_db(-24.0);
        engine_player.set_stream(&synthesize_engine_loop().upcast::<AudioStream>());
        parent.add_child(&engine_player);

        let mut brake_player = AudioStreamPlayer::new_alloc();
        brake_player.set_name("BrakeAudioPlayer");
        brake_player.set_process_mode(ProcessMode::ALWAYS);
        brake_player.set_volume_db(-30.0);
        brake_player.set_stream(&synthesize_brake_loop().upcast::<AudioStream>());
        parent.add_child(&brake_player);

        Self {
            shutter_player,
            flip_player,
            engine_player,
            brake_player,
            smoothed_rpm: 0.0,
            smoothed_brake: 0.0,
        }
    }

    pub fn play_shutter(&mut self) {
        self.shutter_player.play();
    }

    pub fn play_flip_score(&mut self, combo: i32) {
        let pitch = (1.0 + (combo.saturating_sub(1) as f32) * 0.12).min(1.65);
        self.flip_player.set_pitch_scale(pitch);
        self.flip_player.play();
    }

    pub fn stop_vehicle_loops(&mut self) {
        self.smoothed_rpm = 0.0;
        self.smoothed_brake = 0.0;
        if self.engine_player.is_playing() {
            self.engine_player.stop();
        }
        if self.brake_player.is_playing() {
            self.brake_player.stop();
        }
    }

    /// Updates continuous engine acceleration and braking audio smoothly each physics frame.
    #[allow(clippy::too_many_arguments)]
    pub fn update_drive_audio(
        &mut self,
        dt: f32,
        gas: bool,
        brake: bool,
        has_fuel: bool,
        crashed: bool,
        airborne: bool,
        forward_speed: f32,
        wheel_speed_ratio: f32,
        is_bike: bool,
    ) {
        if crashed || !has_fuel {
            // Smoothly wind engine down when out of fuel or crashed.
            self.smoothed_rpm = (self.smoothed_rpm - dt * 2.5).max(0.0);
            if self.smoothed_rpm <= 0.02 {
                if self.engine_player.is_playing() {
                    self.engine_player.stop();
                }
            } else {
                self.engine_player
                    .set_volume_db(-28.0 + self.smoothed_rpm * 14.0);
                self.engine_player
                    .set_pitch_scale(0.65 + self.smoothed_rpm * 0.9);
            }
        } else {
            if !self.engine_player.is_playing() {
                self.engine_player.play();
            }

            let speed_load = wheel_speed_ratio.clamp(0.0, 1.0);
            let target_rpm = if gas {
                (0.42 + speed_load * 0.58 + if airborne { 0.12 } else { 0.0 }).clamp(0.0, 1.0)
            } else if brake && forward_speed < -10.0 {
                (0.28 + speed_load * 0.35).clamp(0.0, 0.8)
            } else {
                (0.08 + speed_load * 0.25).clamp(0.0, 0.5)
            };

            let rate = if target_rpm > self.smoothed_rpm { 6.5 } else { 3.8 };
            self.smoothed_rpm += (target_rpm - self.smoothed_rpm) * (dt * rate).clamp(0.0, 1.0);

            let (base_pitch, pitch_span) = if is_bike { (1.08, 1.55) } else { (0.76, 1.32) };
            let pitch = base_pitch + self.smoothed_rpm * pitch_span;
            let throttle_boost = if gas { 4.5 } else { 0.0 };
            let vol_db = (-21.0 + self.smoothed_rpm * 11.5 + throttle_boost).clamp(-24.0, -5.0);

            self.engine_player.set_pitch_scale(pitch);
            self.engine_player.set_volume_db(vol_db);
        }

        // Brake / tire scrub sound when braking while rolling forward on terrain.
        let active_braking = !crashed && brake && !airborne && forward_speed > 32.0;
        let target_brake = if active_braking {
            ((forward_speed - 32.0) / 360.0).clamp(0.2, 1.0)
        } else {
            0.0
        };
        let brake_rate = if target_brake > self.smoothed_brake {
            14.0
        } else {
            10.0
        };
        self.smoothed_brake +=
            (target_brake - self.smoothed_brake) * (dt * brake_rate).clamp(0.0, 1.0);

        if self.smoothed_brake > 0.03 {
            if !self.brake_player.is_playing() {
                self.brake_player.play();
            }
            let brake_vol = -28.0 + self.smoothed_brake * 18.0;
            let brake_pitch = 0.85 + self.smoothed_brake * 0.35;
            self.brake_player.set_volume_db(brake_vol);
            self.brake_player.set_pitch_scale(brake_pitch);
        } else if self.brake_player.is_playing() {
            self.brake_player.stop();
        }
    }
}

/// Synthesizes a seamless looping 4-stroke internal-combustion engine waveform.
fn synthesize_engine_loop() -> Gd<AudioStreamWav> {
    // 24 cycles of 42 Hz => exact integer samples for a click-free seamless loop (~0.571s).
    let base_freq = 42.0_f32;
    let cycles = 24.0_f32;
    let total_samples = ((SAMPLE_RATE as f32) * (cycles / base_freq)).round() as usize;
    let exact_freq = (cycles * SAMPLE_RATE as f32) / (total_samples as f32);

    let mut bytes = Vec::with_capacity(total_samples * 2);
    let mut seed: u32 = 0x517C_C1B7;
    let mut lp_noise = 0.0_f32;

    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let phase = TAU * exact_freq * t;

        // Warm 4-stroke harmonic stack with subtle cylinder firing modulation.
        let firing = 0.82 + 0.18 * (phase * 0.5).sin();
        let h1 = phase.sin() * 0.50;
        let h2 = (phase * 2.0 + 0.4).sin() * 0.34;
        let h3 = (phase * 3.0 + 1.1).sin() * 0.22;
        let h4 = (phase * 4.0).sin() * 0.13;
        let h6 = (phase * 6.0 + 0.7).sin() * 0.07;

        // Soft saturation gives authentic exhaust growl without harsh digital clipping.
        let raw_engine = ((h1 + h2 + h3 + h4 + h6) * firing * 1.45).tanh();

        // Low-pass filtered mechanical intake/exhaust rumble.
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = ((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
        lp_noise += (white - lp_noise) * 0.06;

        let sample = (raw_engine * 0.76 + lp_noise * 0.24).clamp(-1.0, 1.0);
        let pcm = (sample * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }

    let mut wav = AudioStreamWav::new_gd();
    wav.set_format(Format::FORMAT_16_BITS);
    wav.set_mix_rate(SAMPLE_RATE);
    wav.set_stereo(false);
    wav.set_loop_mode(LoopMode::FORWARD);
    wav.set_loop_begin(0);
    wav.set_loop_end(total_samples as i32);
    wav.set_data(&PackedByteArray::from(bytes.as_slice()));
    wav
}

/// Synthesizes a seamless looping gritty tire-scrub & brake-pad friction sound.
fn synthesize_brake_loop() -> Gd<AudioStreamWav> {
    let total_samples = (SAMPLE_RATE as f32 * 0.45) as usize;
    let mut bytes = Vec::with_capacity(total_samples * 2);

    let mut seed: u32 = 0x9E37_79B9;
    let mut lp1 = 0.0_f32;
    let mut lp2 = 0.0_f32;

    // Precompute crossfade-friendly gritty band-pass friction noise + subtle disc resonance.
    let mut raw = vec![0.0_f32; total_samples];
    for (i, slot) in raw.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = ((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0;

        // Band-pass gravel/tire scrub between ~350 Hz and ~2600 Hz.
        lp1 += (white - lp1) * 0.28;
        lp2 += (lp1 - lp2) * 0.04;
        let band = lp1 - lp2;

        // Subtle muted disc-brake squeal texture (integer cycles across 0.45s).
        let squeal = (TAU * 1640.0 * t).sin() * 0.09 + (TAU * 2480.0 * t).sin() * 0.05;
        let mod_env = 0.85 + 0.15 * (TAU * 13.333 * t).sin();
        *slot = (band * 1.45 + squeal) * mod_env;
    }

    // Short crossfade at loop boundary so the loop is seamless.
    let fade_len = 512.min(total_samples / 4);
    for i in 0..fade_len {
        let a = i as f32 / fade_len as f32;
        let tail_idx = total_samples - fade_len + i;
        raw[tail_idx] = raw[tail_idx] * (1.0 - a) + raw[i] * a;
    }

    for sample in raw {
        let pcm = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }

    let mut wav = AudioStreamWav::new_gd();
    wav.set_format(Format::FORMAT_16_BITS);
    wav.set_mix_rate(SAMPLE_RATE);
    wav.set_stereo(false);
    wav.set_loop_mode(LoopMode::FORWARD);
    wav.set_loop_begin(0);
    wav.set_loop_end(total_samples as i32);
    wav.set_data(&PackedByteArray::from(bytes.as_slice()));
    wav
}

/// Synthesizes a bright, crisp two-note ascending chime for flip `+score` popups.
fn synthesize_flip_chime() -> Gd<AudioStreamWav> {
    let duration_sec = 0.26_f32;
    let total_samples = (SAMPLE_RATE as f32 * duration_sec) as usize;
    let mut bytes = Vec::with_capacity(total_samples * 2);

    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;

        // Note 1: E5 (659.25 Hz) crisp bell attack
        let n1 = if t < 0.14 {
            let env = (t / 0.005).min(1.0) * (-t * 22.0).exp();
            ((TAU * 659.25 * t).sin() * 0.65 + (TAU * 1318.5 * t).sin() * 0.30) * env
        } else {
            0.0
        };

        // Note 2: B5 (987.77 Hz) shimmering follow-up at 0.055s
        let t2 = t - 0.055;
        let n2 = if t2 >= 0.0 {
            let env = (t2 / 0.005).min(1.0) * (-t2 * 16.0).exp();
            ((TAU * 987.77 * t2).sin() * 0.65
                + (TAU * 1975.5 * t2).sin() * 0.28
                + (TAU * 2963.3 * t2).sin() * 0.10)
                * env
        } else {
            0.0
        };

        let sample = ((n1 + n2) * 0.72).clamp(-1.0, 1.0);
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

/// Synthesizes a crisp two-stage mechanical DSLR shutter sound ("ka-chik!") as 16-bit mono PCM.
fn synthesize_camera_shutter() -> Gd<AudioStreamWav> {
    let duration_sec = 0.16_f32;
    let total_samples = (SAMPLE_RATE as f32 * duration_sec) as usize;
    let mut bytes = Vec::with_capacity(total_samples * 2);

    let mut seed: u32 = 0xA341_316C;
    let mut prev_noise = 0.0_f32;

    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;

        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = ((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
        let crisp = white - 0.65 * prev_noise;
        prev_noise = white;

        let env1 = (-t * 115.0).exp();
        let body1 = (TAU * 920.0 * t).sin() * (-t * 160.0).exp() * 0.45
            + (TAU * 2450.0 * t).sin() * (-t * 210.0).exp() * 0.25;
        let click1 = (crisp * 0.72 + body1) * env1;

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
