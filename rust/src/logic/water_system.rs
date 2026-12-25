use godot::classes::{Node2D, Polygon2D};
use godot::prelude::*;

use crate::scenes::water::{sample_wave_height, sample_wave_slope};

const HALF_SPAN_X: f32 = 1750.0;
const WAVE_STEP_X: f32 = 24.0;
const WATER_DEPTH: f32 = 1800.0;

/// Single-layered bluish ocean wave surface matching the cool coastal slate-blue palette.
pub const WATER_COLOR: Color = Color::from_rgba(0.49, 0.58, 0.65, 0.88);

/// Renders a single-layered animated bluish ocean wave surface and provides wave
/// height/slope queries for buoyancy, striking waves, and drowning checks.
pub struct WaterSystem {
    root: Gd<Node2D>,
    wave_mesh: Gd<Polygon2D>,
    time: f32,
    active: bool,
}

impl WaterSystem {
    pub fn new(parent: &mut Node2D) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("WaterWaves");
        // Drawn slightly above vehicles with subtle translucency so floating hulls sit cleanly
        // on top of the waterline while submerged oars and sinking vehicles appear underwater.
        root.set_z_index(3);
        root.set_visible(false);

        let mut wave_mesh = Polygon2D::new_alloc();
        wave_mesh.set_name("WaterSurface");
        wave_mesh.set_color(WATER_COLOR);
        root.add_child(&wave_mesh);

        parent.add_child(&root);

        Self {
            root,
            wave_mesh,
            time: 0.0,
            active: false,
        }
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        self.root.set_visible(active);
        if active {
            self.time = 0.0;
            self.rebuild_mesh(120.0);
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn sample_height(&self, x: f32) -> f32 {
        sample_wave_height(x, self.time)
    }

    pub fn sample_slope(&self, x: f32) -> f32 {
        sample_wave_slope(x, self.time)
    }

    pub fn step(&mut self, dt: f32, focus_x: f32) {
        if !self.active {
            return;
        }
        self.time += dt;
        self.rebuild_mesh(focus_x);
    }

    fn rebuild_mesh(&mut self, focus_x: f32) {
        let start_x = ((focus_x - HALF_SPAN_X) / WAVE_STEP_X).floor() * WAVE_STEP_X;
        let end_x = ((focus_x + HALF_SPAN_X) / WAVE_STEP_X).ceil() * WAVE_STEP_X;
        let steps = ((end_x - start_x) / WAVE_STEP_X).round() as usize;

        let mut pts = Vec::with_capacity(steps + 4);
        let mut max_y = 400.0_f32;

        for i in 0..=steps {
            let x = start_x + (i as f32) * WAVE_STEP_X;
            let y = sample_wave_height(x, self.time);
            if y > max_y {
                max_y = y;
            }
            pts.push(Vector2::new(x, y));
        }

        let bottom_y = max_y + WATER_DEPTH;
        pts.push(Vector2::new(end_x, bottom_y));
        pts.push(Vector2::new(start_x, bottom_y));

        self.wave_mesh
            .set_polygon(&PackedVector2Array::from(pts.as_slice()));
    }
}
