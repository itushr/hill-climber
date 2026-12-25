use godot::classes::{Line2D, Node2D, Polygon2D};
use godot::prelude::*;

use crate::scenes::water::{sample_wave_height, sample_wave_slope};

const HALF_SPAN_X: f32 = 1750.0;
const WAVE_STEP_X: f32 = 24.0;
const WATER_DEPTH: f32 = 1800.0;

/// Renders live animated rolling black ocean waves and provides wave height/slope queries
/// for buoyancy, striking wave pushes, and sinking checks.
pub struct WaterSystem {
    root: Gd<Node2D>,
    back_wave: Gd<Polygon2D>,
    front_wave: Gd<Polygon2D>,
    foam_crest: Gd<Line2D>,
    time: f32,
    active: bool,
}

impl WaterSystem {
    pub fn new(parent: &mut Node2D) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("WaterWaves");
        root.set_z_index(3);
        root.set_visible(false);

        let mut back_wave = Polygon2D::new_alloc();
        back_wave.set_name("BackWaveLayer");
        back_wave.set_color(Color::from_rgba(0.18, 0.23, 0.27, 0.45));
        back_wave.set_z_index(-2);
        root.add_child(&back_wave);

        let mut front_wave = Polygon2D::new_alloc();
        front_wave.set_name("FrontWaveLayer");
        front_wave.set_color(Color::BLACK);
        front_wave.set_z_index(1);
        root.add_child(&front_wave);

        // Subtle crisp white foam rim tracing the top wave silhouette.
        let mut foam_crest = Line2D::new_alloc();
        foam_crest.set_name("WaveFoamCrest");
        foam_crest.set_default_color(Color::from_rgba(1.0, 1.0, 1.0, 0.36));
        foam_crest.set_width(3.0);
        foam_crest.set_z_index(2);
        root.add_child(&foam_crest);

        parent.add_child(&root);

        Self {
            root,
            back_wave,
            front_wave,
            foam_crest,
            time: 0.0,
            active: false,
        }
    }

    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        self.root.set_visible(active);
        if active {
            self.time = 0.0;
            self.rebuild_meshes(120.0);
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
        self.rebuild_meshes(focus_x);
    }

    fn rebuild_meshes(&mut self, focus_x: f32) {
        let start_x = ((focus_x - HALF_SPAN_X) / WAVE_STEP_X).floor() * WAVE_STEP_X;
        let end_x = ((focus_x + HALF_SPAN_X) / WAVE_STEP_X).ceil() * WAVE_STEP_X;
        let steps = ((end_x - start_x) / WAVE_STEP_X).round() as usize;

        let mut front_pts = Vec::with_capacity(steps + 4);
        let mut back_pts = Vec::with_capacity(steps + 4);
        let mut crest_pts = Vec::with_capacity(steps + 1);

        let mut max_y = 400.0_f32;
        for i in 0..=steps {
            let x = start_x + (i as f32) * WAVE_STEP_X;
            let y = sample_wave_height(x, self.time);
            let back_y = sample_wave_height(x + 190.0, self.time * 0.78 + 1.4) - 18.0;
            if y > max_y {
                max_y = y;
            }
            front_pts.push(Vector2::new(x, y));
            crest_pts.push(Vector2::new(x, y));
            back_pts.push(Vector2::new(x, back_y));
        }

        let bottom_y = max_y + WATER_DEPTH;
        front_pts.push(Vector2::new(end_x, bottom_y));
        front_pts.push(Vector2::new(start_x, bottom_y));
        back_pts.push(Vector2::new(end_x, bottom_y));
        back_pts.push(Vector2::new(start_x, bottom_y));

        self.front_wave
            .set_polygon(&PackedVector2Array::from(front_pts.as_slice()));
        self.back_wave
            .set_polygon(&PackedVector2Array::from(back_pts.as_slice()));
        self.foam_crest
            .set_points(&PackedVector2Array::from(crest_pts.as_slice()));
    }
}
