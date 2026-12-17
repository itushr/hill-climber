use std::collections::BTreeMap;

use godot::classes::{
    CollisionPolygon2D, Node2D, PhysicsMaterial, Polygon2D, StaticBody2D,
};
use godot::prelude::*;

pub const CHUNK_WIDTH: f32 = 1400.0;
const POINT_STEP: f32 = 28.0;
const CHUNK_BOTTOM_DEPTH: f32 = 1600.0;
const KEEP_AHEAD_CHUNKS: i32 = 3;
const KEEP_BEHIND_CHUNKS: i32 = 2;

/// Computes the world Y coordinate of the black hill surface at world X.
/// In Godot 2D, larger Y is lower on screen.
pub fn sample_height(x: f32) -> f32 {
    const BASE_Y: f32 = 340.0;

    // Gentle backstop ramp behind the starting line so the car cannot reverse off-world.
    if x < -180.0 {
        let back = (-180.0 - x) / 220.0;
        return BASE_Y - (back * back) * 260.0;
    }

    // Flat starting pad around x = 0..300.
    if x <= 300.0 {
        return BASE_Y;
    }

    let d = x - 300.0;
    // Smoothly ramp hill amplitude in from the starting flat.
    let intro = (d / 650.0).clamp(0.0, 1.0);
    let smooth_intro = intro * intro * (3.0 - 2.0 * intro);

    // Gradually increase hill steepness as the player climbs farther.
    let difficulty = 1.0 + (d / 16000.0).min(1.4);

    let macro_hill = (d * 0.00175).sin() * 115.0 + (d * 0.00083).cos() * 75.0;
    let medium_hill = (d * 0.0046).sin() * 48.0 + (d * 0.0079 + 0.7).cos() * 24.0;
    let micro_bump = (d * 0.0155).sin() * 8.5;

    // Slight overall upward climb trend mixed with valleys for exciting jumps.
    let climb_wave = -(d * 0.00042).sin().max(0.0) * 90.0;

    BASE_Y + smooth_intro * difficulty * (macro_hill + medium_hill + micro_bump + climb_wave)
}

/// Streams pure-black procedural hill chunks ahead of the car and cleans up old chunks behind.
pub struct HillTerrain {
    root: Gd<Node2D>,
    material: Gd<PhysicsMaterial>,
    chunks: BTreeMap<i32, Gd<StaticBody2D>>,
}

impl HillTerrain {
    pub fn new(parent: &mut Node2D) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("BlackHillTerrain");
        root.set_z_index(1);
        parent.add_child(&root);

        let mut material = PhysicsMaterial::new_gd();
        material.set_friction(1.0);
        material.set_bounce(0.0);

        let mut terrain = Self {
            root,
            material,
            chunks: BTreeMap::new(),
        };
        terrain.update_around(0.0);
        terrain
    }

    pub fn update_around(&mut self, focus_x: f32) {
        let center_chunk = (focus_x / CHUNK_WIDTH).floor() as i32;
        let min_chunk = (center_chunk - KEEP_BEHIND_CHUNKS).max(-1);
        let max_chunk = center_chunk + KEEP_AHEAD_CHUNKS;

        for idx in min_chunk..=max_chunk {
            if !self.chunks.contains_key(&idx) {
                let chunk = self.build_chunk(idx);
                self.root.add_child(&chunk);
                self.chunks.insert(idx, chunk);
            }
        }

        let stale_keys: Vec<i32> = self
            .chunks
            .keys()
            .copied()
            .filter(|&k| k < min_chunk || k > max_chunk + 1)
            .collect();

        for key in stale_keys {
            if let Some(mut node) = self.chunks.remove(&key) {
                node.queue_free();
            }
        }
    }

    pub fn reset(&mut self) {
        let keys: Vec<i32> = self.chunks.keys().copied().collect();
        for key in keys {
            if let Some(mut node) = self.chunks.remove(&key) {
                node.queue_free();
            }
        }
        self.update_around(0.0);
    }

    fn build_chunk(&self, chunk_index: i32) -> Gd<StaticBody2D> {
        let start_x = chunk_index as f32 * CHUNK_WIDTH;
        let steps = (CHUNK_WIDTH / POINT_STEP).round() as i32;

        let mut points = Vec::with_capacity((steps as usize) + 4);
        let mut max_y = f32::MIN;

        for i in 0..=steps {
            let x = start_x + (i as f32) * POINT_STEP;
            let y = sample_height(x);
            if y > max_y {
                max_y = y;
            }
            points.push(Vector2::new(x, y));
        }

        let bottom_y = max_y + CHUNK_BOTTOM_DEPTH;
        points.push(Vector2::new(start_x + CHUNK_WIDTH, bottom_y));
        points.push(Vector2::new(start_x, bottom_y));

        let packed = PackedVector2Array::from(points.as_slice());

        let mut body = StaticBody2D::new_alloc();
        body.set_name(&format!("HillChunk_{chunk_index}"));
        // Layer 1 = terrain
        body.set_collision_layer(1);
        body.set_collision_mask(0);
        body.set_physics_material_override(&self.material);

        let mut collider = CollisionPolygon2D::new_alloc();
        collider.set_polygon(&packed);
        body.add_child(&collider);

        // Pure black hill fill.
        let mut visual = Polygon2D::new_alloc();
        visual.set_color(Color::BLACK);
        visual.set_polygon(&packed);
        body.add_child(&visual);

        body
    }
}
