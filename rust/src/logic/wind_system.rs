use godot::classes::{Line2D, Node2D};
use godot::prelude::*;

const STREAKS_PER_BAND: usize = 7;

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
    gust_y: f32,
    visibility: f32,
    streaks: Vec<WindStreak>,
}

/// Manages altitude-specific wind bands for Helicopter flights over the Water stage.
/// Normally invisible (`alpha == 0`), subtly fading into view as wispy wind streaks only
/// when the helicopter reaches a band's altitude.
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

        // Advance PRNG each run so wind heights are randomized per flight.
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);

        // Generate 5 randomized wind altitude bands between y = +120 (low above waves) and y = -580.
        let slot_centers = [90.0_f32, -55.0, -205.0, -365.0, -525.0];
        for (idx, base_y) in slot_centers.iter().enumerate() {
            let jitter = (self.next_f32() - 0.5) * 65.0;
            let center_y = base_y + jitter;
            let half_height = 68.0 + self.next_f32() * 24.0;
            let dir_x = if (idx % 2 == 0) ^ (self.next_f32() > 0.5) {
                -1.0
            } else {
                1.0
            };
            let strength_x = 9_500.0 + self.next_f32() * 5_500.0;
            let gust_y = (self.next_f32() - 0.5) * 6_500.0;

            let mut streaks = Vec::with_capacity(STREAKS_PER_BAND);
            for s in 0..STREAKS_PER_BAND {
                let mut line = Line2D::new_alloc();
                line.set_name(&format!("WindStreak_{idx}_{s}"));
                line.set_width(1.6 + self.next_f32() * 1.1);
                // Completely invisible until helicopter approaches this band's height.
                line.set_default_color(Color::from_rgba(1.0, 1.0, 1.0, 0.0));
                self.root.add_child(&line);

                streaks.push(WindStreak {
                    line,
                    offset_x: (self.next_f32() - 0.5) * 1400.0,
                    offset_y: (self.next_f32() - 0.5) * (half_height * 1.65),
                    length: 85.0 + self.next_f32() * 115.0,
                    speed: 420.0 + self.next_f32() * 260.0,
                });
            }

            self.bands.push(WindBand {
                center_y,
                half_height,
                dir_x,
                strength_x,
                gust_y,
                visibility: 0.0,
                streaks,
            });
        }
    }

    pub fn first_band_height(&self) -> f32 {
        self.bands.first().map(|b| b.center_y).unwrap_or(90.0)
    }

    pub fn max_visibility(&self) -> f32 {
        self.bands
            .iter()
            .map(|b| b.visibility)
            .fold(0.0_f32, f32::max)
    }

    /// Updates wind band visibility & streak motion and returns `(wind_force, turbulence_torque)`
    /// acting on the helicopter at `heli_pos`.
    pub fn step(&mut self, dt: f32, heli_pos: Vector2) -> (Vector2, f32) {
        if !self.active {
            return (Vector2::ZERO, 0.0);
        }
        self.time += dt;

        let mut total_force = Vector2::ZERO;
        let mut total_torque = 0.0_f32;

        for (idx, band) in self.bands.iter_mut().enumerate() {
            let dy = (heli_pos.y - band.center_y).abs();
            let detect_radius = band.half_height * 1.35;
            let target_vis = if dy < detect_radius {
                let norm = 1.0 - (dy / detect_radius);
                norm * norm
            } else {
                0.0
            };

            let fade_speed = if target_vis > band.visibility { 5.0 } else { 3.2 };
            band.visibility += (target_vis - band.visibility) * (dt * fade_speed).clamp(0.0, 1.0);

            // Apply real aerodynamic gust when helicopter enters the wind layer.
            if dy < band.half_height {
                let proximity = 1.0 - (dy / band.half_height);
                let gust_pulse = 0.78 + 0.22 * (self.time * 2.8 + idx as f32 * 1.7).sin();
                total_force.x += band.dir_x * band.strength_x * proximity * gust_pulse;
                total_force.y += band.gust_y * proximity * gust_pulse;
                total_torque +=
                    band.dir_x * 22_000.0 * proximity * (self.time * 4.2 + idx as f32).cos();
            }

            // Keep streaks strictly invisible when away, subtly visible when at band height.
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
                    let wave_dip = (self.time * 5.0 + streak.offset_y * 0.06).sin() * 4.5;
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

        (total_force, total_torque)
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
