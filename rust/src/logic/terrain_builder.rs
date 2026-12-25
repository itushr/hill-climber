use std::collections::BTreeMap;

use godot::classes::{CollisionPolygon2D, Node2D, PhysicsMaterial, Polygon2D, StaticBody2D};
use godot::prelude::*;

use crate::scenes::SceneConfig;

pub const CHUNK_WIDTH: f32 = 1400.0;
const POINT_STEP: f32 = 28.0;
const CHUNK_BOTTOM_DEPTH: f32 = 1600.0;
const CHUNK_TOP_HEIGHT: f32 = 1600.0;
const KEEP_AHEAD_CHUNKS: i32 = 3;
const KEEP_BEHIND_CHUNKS: i32 = 2;

/// Streams procedural terrain chunks (floor and optional overhead ceiling/obstacles)
/// using the active scene's physics and drawing configs.
pub struct TerrainBuilder {
    root: Gd<Node2D>,
    material: Gd<PhysicsMaterial>,
    scene: SceneConfig,
    chunks: BTreeMap<i32, Gd<Node2D>>,
}

impl TerrainBuilder {
    pub fn new(parent: &mut Node2D, scene: SceneConfig) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name(&format!("Terrain_{:?}", scene.id));
        root.set_z_index(1);
        parent.add_child(&root);

        let mut material = PhysicsMaterial::new_gd();
        material.set_friction(scene.physics.terrain_friction);
        material.set_bounce(scene.physics.terrain_bounce);

        let mut terrain = Self {
            root,
            material,
            scene,
            chunks: BTreeMap::new(),
        };
        terrain.update_around(0.0);
        terrain
    }

    pub fn set_scene(&mut self, scene: SceneConfig) {
        self.scene = scene;
        self.material.set_friction(scene.physics.terrain_friction);
        self.material.set_bounce(scene.physics.terrain_bounce);
        self.reset();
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

    fn build_chunk(&self, chunk_index: i32) -> Gd<Node2D> {
        let mut container = Node2D::new_alloc();
        container.set_name(&format!("TerrainChunk_{chunk_index}"));

        // Water stages use dynamic waves (`WaterSystem`) rather than a solid surface floor.
        if self.scene.physics.is_water {
            return container;
        }

        let start_x = chunk_index as f32 * CHUNK_WIDTH;
        let steps = (CHUNK_WIDTH / POINT_STEP).round() as i32;

        // --- Floor terrain ---
        let mut floor_pts = Vec::with_capacity((steps as usize) + 4);
        let mut max_y = f32::MIN;
        for i in 0..=steps {
            let x = start_x + (i as f32) * POINT_STEP;
            let y = (self.scene.physics.sample_height)(x);
            if y > max_y {
                max_y = y;
            }
            floor_pts.push(Vector2::new(x, y));
        }
        let bottom_y = max_y + CHUNK_BOTTOM_DEPTH;
        floor_pts.push(Vector2::new(start_x + CHUNK_WIDTH, bottom_y));
        floor_pts.push(Vector2::new(start_x, bottom_y));
        let floor_body = self.make_static_polygon("Floor", &floor_pts);
        container.add_child(&floor_body);

        // --- Optional overhead ceiling / upper obstacles ---
        if let Some(sample_ceiling) = self.scene.physics.sample_ceiling {
            let mut ceil_pts = Vec::with_capacity((steps as usize) + 4);
            let mut min_y = f32::MAX;
            for i in 0..=steps {
                let x = start_x + (i as f32) * POINT_STEP;
                let y = sample_ceiling(x);
                if y < min_y {
                    min_y = y;
                }
                ceil_pts.push(Vector2::new(x, y));
            }
            let top_y = min_y - CHUNK_TOP_HEIGHT;
            // Close polygon cleanly above the ceiling line (CCW/CW consistent with Godot).
            ceil_pts.push(Vector2::new(start_x + CHUNK_WIDTH, top_y));
            ceil_pts.push(Vector2::new(start_x, top_y));
            let ceil_body = self.make_static_polygon("Ceiling", &ceil_pts);
            container.add_child(&ceil_body);
        }

        container
    }

    fn make_static_polygon(&self, name: &str, points: &[Vector2]) -> Gd<StaticBody2D> {
        let packed = PackedVector2Array::from(points);

        let mut body = StaticBody2D::new_alloc();
        body.set_name(name);
        body.set_collision_layer(1);
        body.set_collision_mask(0);
        body.set_physics_material_override(&self.material);

        let mut collider = CollisionPolygon2D::new_alloc();
        collider.set_polygon(&packed);
        body.add_child(&collider);

        let mut visual = Polygon2D::new_alloc();
        visual.set_color(self.scene.drawing.hill_color);
        visual.set_polygon(&packed);
        body.add_child(&visual);

        body
    }
}
