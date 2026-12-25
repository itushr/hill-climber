use std::f32::consts::TAU;

use godot::classes::{Line2D, Node2D};
use godot::prelude::*;

const STREAKS_PER_BAND: usize = 8;
const STREAK_WAVE_POINTS: usize = 12;
/// Higher randomized wind altitude range above the live water level (`water_y - [MIN..MAX]`)
/// so the helicopter has comfortable room to fly above the waves before entering wind bands.
const WIND_HEIGHT_MIN: f32 = 290.0;
const WIND_HEIGHT_MAX: f32 = 740.0;

struct WindStreak {
    line: Gd<Line2D>,
    offset_x: f32,
    offset_y: f32,
    length: f32,
    speed: f32,
    wave_amp: f32,
    wave_freq: f32,
    phase: f32,
}

struct WindBand {
    /// Height above current water surface (`world_y = current_water_y - height_above_water`).
    height_above_water: f32,
    half_height: f32,
    /// Live wind force direction angle in radians (0 = +X, PI/2 = +Y downward, PI = -X, etc.).
    wind_angle: f32,
    target_angle: f32,
    retarget_timer: f32,
    strength: f32,
    visibility: f32,
    was_inside: bool,
    streaks: Vec<WindStreak>,
}

/// Manages hazardous altitude-specific wind bands for Helicopter flights over Water.
/// - Altitude is calculated relative to the current water level (`water_y - random_offset`).
/// - Wind direction changes randomly over time (pushing down, sideways, diagonally, and twisting
///   the helicopter so holding accelerator blindly can drive you straight into the water).
/// - Completely invisible away from that altitude; subtly visible when the helicopter reaches it.
pub struct WindSystem {
    root: Gd<Node2D>,
    bands: Vec<WindBand>,
    active: bool,
    rng_state: u64,
    time: f32,
}

impl WindSystem {
    pub fn new(parent: &mut Node2D) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("AltitudeWindBands");
        root.set_z_index(4);
        root.set_visible(false);
        parent.add_child(&root);

        Self {
            root,
            bands: Vec::new(),
            active: false,
            rng_state: 0x9E37_79B9_7F4A_7C15,
            time: 0.0,
        }
    }

    pub fn configure(&mut self, active: bool) {
        self.clear_bands();
        self.active = active;
        self.root.set_visible(active);
        self.time = 0.0;

        if !active {
            return;
        }

        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);

        // 4 randomized wind bands distributed across [WIND_HEIGHT_MIN..WIND_HEIGHT_MAX] above water.
        let band_count = 4usize;
        let span = WIND_HEIGHT_MAX - WIND_HEIGHT_MIN;
        let slot = span / (band_count as f32);

        for idx in 0..band_count {
            let slot_base = WIND_HEIGHT_MIN + (idx as f32) * slot;
            let height_above_water = slot_base + (0.15 + self.next_f32() * 0.70) * slot;
            let half_height = 68.0 + self.next_f32() * 22.0;

            let initial_angle = self.pick_turbulent_angle();
            let target_angle = self.pick_turbulent_angle();
            let strength = 26_000.0 + self.next_f32() * 14_000.0;

            let mut streaks = Vec::with_capacity(STREAKS_PER_BAND);
            for s in 0..STREAKS_PER_BAND {
                let mut line = Line2D::new_alloc();
                line.set_name(&format!("WindStreak_{idx}_{s}"));
                line.set_width(1.8 + self.next_f32() * 1.1);
                line.set_default_color(Color::from_rgba(0.32, 0.42, 0.50, 0.0));
                self.root.add_child(&line);

                streaks.push(WindStreak {
                    line,
                    offset_x: (self.next_f32() - 0.5) * 1400.0,
                    offset_y: (self.next_f32() - 0.5) * (half_height * 1.65),
                    length: 115.0 + self.next_f32() * 135.0,
                    speed: 360.0 + self.next_f32() * 240.0,
                    wave_amp: 4.5 + self.next_f32() * 4.5,
                    wave_freq: 0.028 + self.next_f32() * 0.016,
                    phase: self.next_f32() * TAU,
                });
            }

            let retarget_timer = 0.9 + self.next_f32() * 1.3;
            self.bands.push(WindBand {
                height_above_water,
                half_height,
                wind_angle: initial_angle,
                target_angle,
                retarget_timer,
                strength,
                visibility: 0.0,
                was_inside: false,
                streaks,
            });
        }
    }

    pub fn first_band_height(&self, water_y: f32) -> f32 {
        self.bands
            .first()
            .map(|b| water_y - b.height_above_water)
            .unwrap_or(water_y - WIND_HEIGHT_MIN)
    }

    pub fn max_visibility(&self) -> f32 {
        self.bands
            .iter()
            .map(|b| b.visibility)
            .fold(0.0_f32, f32::max)
    }

    /// Updates wind bands relative to `current_water_y`, shifts wind directions randomly,
    /// updates subtle streak visuals, and returns `(wind_force, wind_impulse, turbulence_torque)`.
    pub fn step(
        &mut self,
        dt: f32,
        heli_pos: Vector2,
        heli_vel: Vector2,
        current_water_y: f32,
    ) -> (Vector2, Vector2, f32) {
        if !self.active {
            return (Vector2::ZERO, Vector2::ZERO, 0.0);
        }
        self.time += dt;

        let mut total_force = Vector2::ZERO;
        let mut total_impulse = Vector2::ZERO;
        let mut total_torque = 0.0_f32;

        let speed = heli_vel.length();
        let impact_factor = 1.0 + (speed / 230.0).clamp(0.0, 2.2);

        // Altitude above the current water level (`+` = higher in the sky).
        // As the helicopter climbs higher through and above the wind layer, downward air pressure
        // increases steadily so the helicopter can never get stuck above the air level!
        let altitude_above_water = (current_water_y - heli_pos.y).max(0.0);
        if altitude_above_water > WIND_HEIGHT_MIN {
            let excess_alt = altitude_above_water - WIND_HEIGHT_MIN;
            let altitude_down_push =
                (excess_alt * 52.0 + excess_alt * excess_alt * 0.11).min(85_000.0);
            total_force.y += altitude_down_push;
        }

        // Pre-draw random retarget angles cleanly outside the mutable borrow of `self.bands`.
        let mut next_angles: Vec<Option<(f32, f32)>> = Vec::with_capacity(self.bands.len());
        for idx in 0..self.bands.len() {
            if self.bands[idx].retarget_timer - dt <= 0.0 {
                let a = self.pick_turbulent_angle();
                let next_t = 0.85 + self.next_f32() * 1.45;
                next_angles.push(Some((a, next_t)));
            } else {
                next_angles.push(None);
            }
        }

        let band_count = self.bands.len();
        for (idx, band) in self.bands.iter_mut().enumerate() {
            // Randomly change wind direction over time!
            if let Some((new_angle, new_timer)) = next_angles[idx] {
                band.target_angle = new_angle;
                band.retarget_timer = new_timer;
            } else {
                band.retarget_timer -= dt;
            }

            let angle_diff = wrap_angle(band.target_angle - band.wind_angle);
            band.wind_angle = (band.wind_angle + angle_diff * (dt * 2.4).clamp(0.0, 1.0)) % TAU;

            let wind_dir = Vector2::new(band.wind_angle.cos(), band.wind_angle.sin());
            let center_y = current_water_y - band.height_above_water;

            let dy = (heli_pos.y - center_y).abs();
            let detect_radius = band.half_height * 1.35;
            // Also keep the highest band subtly visible if the helicopter climbs above all bands
            // so the player visually sees the high-altitude downdraft air pushing them back down.
            let is_top_band = idx + 1 == band_count;
            let target_vis = if dy < detect_radius {
                let norm = 1.0 - (dy / detect_radius);
                norm * norm
            } else if is_top_band && heli_pos.y < center_y {
                ((altitude_above_water - band.height_above_water) / 140.0).clamp(0.25, 0.85)
            } else {
                0.0
            };

            let fade_speed = if target_vis > band.visibility { 5.5 } else { 3.2 };
            band.visibility += (target_vis - band.visibility) * (dt * fade_speed).clamp(0.0, 1.0);

            let inside = dy < band.half_height;
            if inside {
                let proximity = (1.0 - (dy / band.half_height)).powf(0.65);
                let gust_pulse = 0.75 + 0.45 * (self.time * 5.6 + idx as f32 * 1.7).sin();

                // Multi-directional shifting wind force (pushes down, back, forward, diagonally!).
                let force_vec = wind_dir * (band.strength * proximity * gust_pulse * impact_factor);
                total_force += force_vec;

                // Strong rotational shear whips nose pitch unpredictably: keeping accelerator mashed
                // while pitched steeply drives the helicopter down into the water!
                let swirl = (self.time * 6.4 + idx as f32 * 2.1).sin();
                let torque_dir = if wind_dir.x.abs() > 0.2 {
                    wind_dir.x.signum()
                } else {
                    1.0
                };
                total_torque +=
                    (torque_dir * 165_000.0 + swirl * 135_000.0) * proximity * impact_factor;

                if !band.was_inside {
                    let slap = (0.6 + speed / 250.0).clamp(0.6, 2.5);
                    total_impulse += wind_dir * (2_600.0 * slap);
                }
            }
            band.was_inside = inside;

            // Visually ALWAYS show horizontal, softly wavy flowing air ribbons regardless of
            // instantaneous physics force direction so it reads naturally as flowing air.
            let alpha = (band.visibility * 0.44).clamp(0.0, 0.44);
            let streak_col = Color::from_rgba(0.32, 0.42, 0.50, alpha);
            let flow_sign = if wind_dir.x.abs() > 0.15 {
                wind_dir.x.signum()
            } else {
                -1.0
            };
            let visual_band_y = if is_top_band && heli_pos.y < center_y {
                heli_pos.y
            } else {
                center_y
            };
            for streak in &mut band.streaks {
                streak.offset_x += flow_sign * streak.speed * dt;

                if streak.offset_x > 760.0 {
                    streak.offset_x -= 1520.0;
                } else if streak.offset_x < -760.0 {
                    streak.offset_x += 1520.0;
                }

                streak.line.set_default_color(streak_col);
                if alpha > 0.005 {
                    let start_x = heli_pos.x + streak.offset_x;
                    let base_y = visual_band_y + streak.offset_y;
                    let mut pts = Vec::with_capacity(STREAK_WAVE_POINTS);
                    for i in 0..STREAK_WAVE_POINTS {
                        let frac = (i as f32) / ((STREAK_WAVE_POINTS - 1) as f32);
                        let dx = frac * streak.length;
                        // Taper wave amplitude gently toward the ends for an airy ribbon feel.
                        let envelope = (frac * std::f32::consts::PI).sin();
                        let wave_y = (dx * streak.wave_freq - self.time * 5.2 * flow_sign + streak.phase)
                            .sin()
                            * streak.wave_amp
                            * (0.45 + 0.55 * envelope);
                        pts.push(Vector2::new(start_x + dx, base_y + wave_y));
                    }
                    streak
                        .line
                        .set_points(&PackedVector2Array::from(pts.as_slice()));
                }
            }
        }

        (total_force, total_impulse, total_torque)
    }

    /// Picks a random wind direction spanning headwinds, tailwinds, downward gusts, and swirling angles.
    fn pick_turbulent_angle(&mut self) -> f32 {
        // Full 360-degree random direction biased slightly toward downward/horizontal shear (+Y = down).
        let r = self.next_f32();
        if r < 0.72 {
            // Downward/diagonal/horizontal shear across [0 .. PI] (forward-down, straight-down, back-down)
            self.next_f32() * std::f32::consts::PI
        } else {
            // Sudden upward/crosswind reversal across [PI .. TAU]
            std::f32::consts::PI + self.next_f32() * std::f32::consts::PI
        }
    }

    fn clear_bands(&mut self) {
        for band in self.bands.drain(..) {
            for mut streak in band.streaks {
                streak.line.queue_free();
            }
        }
    }

    fn next_f32(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        let bits = ((self.rng_state >> 40) as u32) & 0x00FF_FFFF;
        (bits as f32) / (0x0100_0000 as f32)
    }
}

fn wrap_angle(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= TAU;
    }
    while a < -std::f32::consts::PI {
        a += TAU;
    }
    a
}
