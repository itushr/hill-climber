use std::f32::consts::TAU;

use godot::classes::{
    AudioServer, AudioStream, AudioStreamPlayer, AudioStreamWav, Node2D,
    audio_stream_wav::{Format, LoopMode},
    node::ProcessMode,
};
use godot::prelude::*;

use crate::vehicles::VehicleId;

const SAMPLE_RATE: i32 = 44_100;

/// Synthesizes and manages procedural game audio:
/// - Dynamic looping engine/acceleration sound (Buggy & Bike)
/// - Dynamic looping rhythmic rotor sound (Helicopter)
/// - Dynamic looping brake/tire friction sound
/// - Bright chime when a flip `+score` popup appears
/// - Two-stage mechanical camera shutter sound on Game Over
pub struct AudioSystem {
    shutter_player: Gd<AudioStreamPlayer>,
    flip_player: Gd<AudioStreamPlayer>,
    coin_player: Gd<AudioStreamPlayer>,
    splash_player: Gd<AudioStreamPlayer>,
    engine_player: Gd<AudioStreamPlayer>,
    rotor_player: Gd<AudioStreamPlayer>,
    brake_player: Gd<AudioStreamPlayer>,
    smoothed_rpm: f32,
    smoothed_brake: f32,
    muted: bool,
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

        let mut coin_player = AudioStreamPlayer::new_alloc();
        coin_player.set_name("CoinPickupAudioPlayer");
        coin_player.set_process_mode(ProcessMode::ALWAYS);
        coin_player.set_volume_db(-6.0);
        coin_player.set_stream(&synthesize_coin_clink().upcast::<AudioStream>());
        parent.add_child(&coin_player);

        let mut splash_player = AudioStreamPlayer::new_alloc();
        splash_player.set_name("OarSplashAudioPlayer");
        splash_player.set_process_mode(ProcessMode::ALWAYS);
        splash_player.set_volume_db(-7.0);
        splash_player.set_stream(&synthesize_oar_splash().upcast::<AudioStream>());
        parent.add_child(&splash_player);

        let mut engine_player = AudioStreamPlayer::new_alloc();
        engine_player.set_name("EngineAudioPlayer");
        engine_player.set_process_mode(ProcessMode::ALWAYS);
        engine_player.set_volume_db(-24.0);
        engine_player.set_stream(&synthesize_engine_loop().upcast::<AudioStream>());
        parent.add_child(&engine_player);

        let mut rotor_player = AudioStreamPlayer::new_alloc();
        rotor_player.set_name("RotorAudioPlayer");
        rotor_player.set_process_mode(ProcessMode::ALWAYS);
        rotor_player.set_volume_db(-24.0);
        rotor_player.set_stream(&synthesize_rotor_loop().upcast::<AudioStream>());
        parent.add_child(&rotor_player);

        let mut brake_player = AudioStreamPlayer::new_alloc();
        brake_player.set_name("BrakeAudioPlayer");
        brake_player.set_process_mode(ProcessMode::ALWAYS);
        brake_player.set_volume_db(-30.0);
        brake_player.set_stream(&synthesize_brake_loop().upcast::<AudioStream>());
        parent.add_child(&brake_player);

        Self {
            shutter_player,
            flip_player,
            coin_player,
            splash_player,
            engine_player,
            rotor_player,
            brake_player,
            smoothed_rpm: 0.0,
            smoothed_brake: 0.0,
            muted: false,
        }
    }

    pub fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        AudioServer::singleton().set_bus_mute(0, muted);
        if muted {
            self.stop_vehicle_loops();
        }
    }

    pub fn toggle_mute(&mut self) -> bool {
        let next = !self.muted;
        self.set_muted(next);
        next
    }

    pub fn play_shutter(&mut self) {
        if !self.muted {
            self.shutter_player.play();
        }
    }

    pub fn play_oar_splash(&mut self) {
        if !self.muted {
            self.splash_player.play();
        }
    }

    pub fn play_coin_pickup(&mut self, value: i32) {
        if self.muted {
            return;
        }
        let pitch = match value {
            10 => 1.0,
            20 => 1.08,
            50 => 1.18,
            _ => 1.30,
        };
        self.coin_player.set_pitch_scale(pitch);
        self.coin_player.play();
    }

    pub fn play_flip_score(&mut self, combo: i32) {
        if self.muted {
            return;
        }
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
        if self.rotor_player.is_playing() {
            self.rotor_player.stop();
        }
        if self.brake_player.is_playing() {
            self.brake_player.stop();
        }
    }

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
        vehicle_id: VehicleId,
    ) {
        if self.muted || vehicle_id == VehicleId::Boat {
            self.stop_vehicle_loops();
            return;
        }

        if vehicle_id == VehicleId::Helicopter {
            if self.engine_player.is_playing() {
                self.engine_player.stop();
            }
            if self.brake_player.is_playing() {
                self.brake_player.stop();
            }

            if crashed || !has_fuel {
                self.smoothed_rpm = (self.smoothed_rpm - dt * 1.8).max(0.0);
                if self.smoothed_rpm <= 0.02 {
                    if self.rotor_player.is_playing() {
                        self.rotor_player.stop();
                    }
                } else {
                    self.rotor_player
                        .set_volume_db(-26.0 + self.smoothed_rpm * 14.0);
                    self.rotor_player
                        .set_pitch_scale(0.55 + self.smoothed_rpm * 0.65);
                }
            } else {
                if !self.rotor_player.is_playing() {
                    self.rotor_player.play();
                }
                let target = if gas { 0.92 } else { 0.42 };
                self.smoothed_rpm += (target - self.smoothed_rpm) * (dt * 4.5).clamp(0.0, 1.0);
                self.rotor_player
                    .set_pitch_scale(0.78 + self.smoothed_rpm * 0.56);
                self.rotor_player
                    .set_volume_db(-16.0 + self.smoothed_rpm * 9.5);
            }
            return;
        }

        if self.rotor_player.is_playing() {
            self.rotor_player.stop();
        }

        let is_bike = vehicle_id == VehicleId::Bike;

        if crashed || !has_fuel {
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

/// Synthesizes a soft natural oar-dip water splash ("shwoosh!") for rowing strokes.
fn synthesize_oar_splash() -> Gd<AudioStreamWav> {
    let duration_sec = 0.24_f32;
    let total_samples = (SAMPLE_RATE as f32 * duration_sec) as usize;
    let mut bytes = Vec::with_capacity(total_samples * 2);

    let mut seed: u32 = 0x71D3_9A41;
    let mut lp1 = 0.0_f32;
    let mut lp2 = 0.0_f32;

    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = ((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0;

        lp1 += (white - lp1) * 0.16;
        lp2 += (lp1 - lp2) * 0.025;
        let water_noise = lp1 - lp2;

        let attack = (t / 0.045).min(1.0);
        let decay = (-t * 11.5).exp();
        let dip_thump = (TAU * 145.0 * t).sin() * (-t * 28.0).exp() * 0.22;
        let sample = ((water_noise * 1.85 + dip_thump) * attack * decay).clamp(-1.0, 1.0);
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

/// Synthesizes a seamless rhythmic helicopter rotor "whup-whup-whup" loop.
fn synthesize_rotor_loop() -> Gd<AudioStreamWav> {
    // 6 blade-pass pulses at 12 Hz => 0.5s seamless loop.
    let blade_hz = 12.0_f32;
    let total_samples = (SAMPLE_RATE as f32 * 0.5) as usize;
    let mut bytes = Vec::with_capacity(total_samples * 2);

    let mut seed: u32 = 0x3C6E_F372;
    let mut lp_wind = 0.0_f32;

    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let pulse = (0.5 - 0.5 * (TAU * blade_hz * t).cos()).powf(2.2);

        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = ((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
        lp_wind += (white - lp_wind) * 0.09;

        // Low-frequency rotor thump + turbine hum + blade air-slice whoosh.
        let thump = (TAU * 54.0 * t).sin() * 0.55 + (TAU * 108.0 * t).sin() * 0.25;
        let turbine = (TAU * 220.0 * t).sin() * 0.08;
        let sample = ((thump * (0.35 + 0.65 * pulse)) + lp_wind * (0.25 + 0.85 * pulse) + turbine)
            .clamp(-1.0, 1.0);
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

/// Synthesizes a seamless looping 4-stroke internal-combustion engine waveform.
fn synthesize_engine_loop() -> Gd<AudioStreamWav> {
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

        let firing = 0.82 + 0.18 * (phase * 0.5).sin();
        let h1 = phase.sin() * 0.50;
        let h2 = (phase * 2.0 + 0.4).sin() * 0.34;
        let h3 = (phase * 3.0 + 1.1).sin() * 0.22;
        let h4 = (phase * 4.0).sin() * 0.13;
        let h6 = (phase * 6.0 + 0.7).sin() * 0.07;

        let raw_engine = ((h1 + h2 + h3 + h4 + h6) * firing * 1.45).tanh();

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

    let mut raw = vec![0.0_f32; total_samples];
    for (i, slot) in raw.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let white = ((seed as f32) / (u32::MAX as f32)) * 2.0 - 1.0;

        lp1 += (white - lp1) * 0.28;
        lp2 += (lp1 - lp2) * 0.04;
        let band = lp1 - lp2;

        let squeal = (TAU * 1640.0 * t).sin() * 0.09 + (TAU * 2480.0 * t).sin() * 0.05;
        let mod_env = 0.85 + 0.15 * (TAU * 13.333 * t).sin();
        *slot = (band * 1.45 + squeal) * mod_env;
    }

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

        let n1 = if t < 0.14 {
            let env = (t / 0.005).min(1.0) * (-t * 22.0).exp();
            ((TAU * 659.25 * t).sin() * 0.65 + (TAU * 1318.5 * t).sin() * 0.30) * env
        } else {
            0.0
        };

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

/// Synthesizes a crisp, bright metallic coin clink sound as 16-bit mono PCM.
fn synthesize_coin_clink() -> Gd<AudioStreamWav> {
    let duration_sec = 0.14_f32;
    let total_samples = (SAMPLE_RATE as f32 * duration_sec) as usize;
    let mut bytes = Vec::with_capacity(total_samples * 2);

    for i in 0..total_samples {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env1 = (t / 0.002).min(1.0) * (-t * 28.0).exp();
        let p1 = ((TAU * 1318.5 * t).sin() * 0.60 + (TAU * 2637.0 * t).sin() * 0.25) * env1;

        let t2 = t - 0.032;
        let p2 = if t2 >= 0.0 {
            let env2 = (t2 / 0.002).min(1.0) * (-t2 * 22.0).exp();
            ((TAU * 1760.0 * t2).sin() * 0.65 + (TAU * 3520.0 * t2).sin() * 0.22) * env2
        } else {
            0.0
        };

        let sample = ((p1 + p2) * 0.68).clamp(-1.0, 1.0);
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
