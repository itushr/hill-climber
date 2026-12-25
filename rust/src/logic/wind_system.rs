use godot::classes::{Line2D, Node2D};
use godot::prelude::*;

const STREAKS_PER_BAND: usize = 8;

struct WindStreak {
    line: Gd<Line2D>,
    offset_x: f32,
    offset_y: f32,
    length: f32,
    speed: f32,
}

struct WindBand {
    center_y: f32,
    half_height: f32,
    dir_x: f32,
    strength_x: f32,
    downdraft_y: f32,
    visibility: f32,
    was_inside: bool,
    streaks: Vec<WindStreak>,
}

/// Manages hazardous altitude-specific wind bands for Helicopter flights over Water.
/// - Completely invisible (`alpha == 0`) when the helicopter is away from a band's altitude.
/// - Subtly visible as streaming wind ribbons when the helicopter reaches that height.
/// - Fierce turbulence, strong horizontal shear, and downdrafts scaled by how hard the
///   helicopter hits the band — capable of forcing the helicopter down into the water.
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

        // 5 randomized wind shear bands spanning low-above-waves up to high altitude.
        let slot_centers = [135.0_f32, 10.0, -125.0, -270.0, -420.0];
        for (idx, base_y) in slot_centers.iter().enumerate() {
            let jitter = (self.next_f32() - 0.5) * 60.0;
            let center_y = base_y + jitter;
            let half_height = 66.0 + self.next_f32() * 26.0;
            let dir_x = if (idx % 2 == 0) ^ (self.next_f32() > 0.45) {
                -1.0
            } else {
                1.0
            };
            // Strong horizontal shear that genuinely challenges the helicopter's cyclic thrust.
            let strength_x = 22_000.0 + self.next_f32() * 14_000.0;
            // Heavy downdraft bias (+Y is downward in Godot 2D) so hard hits can force a plunge!
            let downdraft_y = 14_000.0 + self.next_f32() * 16_000.0;

            let mut streaks = Vec::with_capacity(STREAKS_PER_BAND);
            for s in 0..STREAKS_PER_BAND {
                let mut line = Line2D::new_alloc();
                line.set_name(&format!("WindStreak_{idx}_{s}"));
                line.set_width(1.8 + self.next_f32() * 1.2);
                line.set_default_color(Color::from_rgba(0.32, 0.42, 0.50, 0.0));
                self.root.add_child(&line);

                streaks.push(WindStreak {
                    line,
                    offset_x: (self.next_f32() - 0.5) * 1400.0,
                    offset_y: (self.next_f32() - 0.5) * (half_height * 1.65),
                    length: 95.0 + self.next_f32() * 130.0,
                    speed: 580.0 + self.next_f32() * 340.0,
                });
            }

            self.bands.push(WindBand {
                center_y,
                half_height,
                dir_x,
                strength_x,
                downdraft_y,
                visibility: 0.0,
                was_inside: false,
                streaks,
            });
        }
    }

    pub fn first_band_height(&self) -> f32 {
        self.bands.first().map(|b| b.center_y).unwrap_or(135.0)
    }

    pub fn max_visibility(&self) -> f32 {
        self.bands
            .iter()
            .map(|b| b.visibility)
            .fold(0.0_f32, f32::max)
    }

    /// Updates wind band visibility & streak motion and returns `(wind_force, wind_impulse, turbulence_torque)`.
    /// Entry impact and turbulence scale directly with how hard the helicopter hits the wind band.
    pub fn step(&mut self, dt: f32, heli_pos: Vector2, heli_vel: Vector2) -> (Vector2, Vector2, f32) {
        if !self.active {
            return (Vector2::ZERO, Vector2::ZERO, 0.0);
        }
        self.time += dt;

        let mut total_force = Vector2::ZERO;
        let mut total_impulse = Vector2::ZERO;
        let mut total_torque = 0.0_f32;

        // Impact severity scales up sharply when slamming into a wind layer at high speed.
        let speed = heli_vel.length();
        let impact_factor = 1.0 + (speed / 240.0).clamp(0.0, 2.2);

        for (idx, band) in self.bands.iter_mut().enumerate() {
            let dy = (heli_pos.y - band.center_y).abs();
            let detect_radius = band.half_height * 1.35;
            let target_vis = if dy < detect_radius {
                let norm = 1.0 - (dy / detect_radius);
                norm * norm
            } else {
                0.0
            };

            let fade_speed = if target_vis > band.visibility { 5.5 } else { 3.2 };
            band.visibility += (target_vis - band.visibility) * (dt * fade_speed).clamp(0.0, 1.0);

            let inside = dy < band.half_height;
            if inside {
                let proximity = (1.0 - (dy / band.half_height)).powf(0.65);
                let gust_wave = 0.75 + 0.45 * (self.time * 5.2 + idx as f32 * 1.9).sin();
                let microburst = (self.time * 8.4 + idx as f32 * 2.7).sin();

                // Fierce horizontal shear + punishing downdraft microbursts that can push heli into water.
                let fx = band.dir_x * band.strength_x * proximity * gust_wave * impact_factor;
                let fy = band.downdraft_y
                    * proximity
                    * (0.65 + 0.65 * microburst.max(-0.25))
                    * impact_factor;

                total_force.x += fx;
                total_force.y += fy;

                // Violent destabilizing pitch torque that fights the helicopter's stabilizer.
                let torque_dir = (self.time * 6.8 + idx as f32 * 1.3).cos();
                total_torque +=
                    (band.dir_x * 135_000.0 + torque_dir * 95_000.0) * proximity * impact_factor;

                // Sudden aerodynamic slap impulse on initial entry into the wind shear!
                if !band.was_inside {
                    let slap_scale = (0.55 + speed / 260.0).clamp(0.55, 2.4);
                    total_impulse.x += band.dir_x * 2_200.0 * slap_scale;
                    total_impulse.y += 2_600.0 * slap_scale;
                }
            }
            band.was_inside = inside;

            // Invisible away from altitude; subtly visible when helicopter reaches this band.
            let alpha = (band.visibility * 0.48).clamp(0.0, 0.48);
            let streak_col = Color::from_rgba(0.32, 0.42, 0.50, alpha);
            for streak in &mut band.streaks {
                streak.offset_x += band.dir_x * streak.speed * dt;
                if streak.offset_x > 760.0 {
                    streak.offset_x -= 1520.0;
                } else if streak.offset_x < -760.0 {
                    streak.offset_x += 1520.0;
                }

                streak.line.set_default_color(streak_col);
                if alpha > 0.005 {
                    let x0 = heli_pos.x + streak.offset_x;
                    let y0 = band.center_y + streak.offset_y;
                    let wave_dip = (self.time * 6.5 + streak.offset_y * 0.06).sin() * 5.0;
                    let x_mid = x0 + band.dir_x * streak.length * 0.5;
                    let x1 = x0 + band.dir_x * streak.length;
                    streak.line.set_points(&PackedVector2Array::from(&[
                        Vector2::new(x0, y0),
                        Vector2::new(x_mid, y0 + wave_dip),
                        Vector2::new(x1, y0),
                    ]));
                }
            }
        }

        (total_force, total_impulse, total_torque)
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
