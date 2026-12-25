pub mod cavern;
pub mod countryside;
pub mod mars;
pub mod water;

use std::f32::consts::TAU;

use godot::classes::{CanvasLayer, Node2D};
use godot::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneId {
    Countryside,
    Mars,
    Cavern,
    Water,
}

impl SceneId {
    pub const ALL: &'static [SceneId] = &[
        SceneId::Countryside,
        SceneId::Mars,
        SceneId::Cavern,
        SceneId::Water,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&id| id == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&id| id == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn config(self) -> SceneConfig {
        match self {
            SceneId::Countryside => countryside::config(),
            SceneId::Mars => mars::config(),
            SceneId::Cavern => cavern::config(),
            SceneId::Water => water::config(),
        }
    }
}

/// Complete scene definition split into physics behavior and visual drawing properties.
#[derive(Clone, Copy)]
pub struct SceneConfig {
    pub id: SceneId,
    pub physics: ScenePhysics,
    pub drawing: SceneDrawing,
}

/// All physics properties for a stage.
/// Individual scenes start from `ScenePhysics::default()` and override only what differs.
#[derive(Clone, Copy)]
pub struct ScenePhysics {
    pub gravity_scale: f32,
    pub terrain_friction: f32,
    pub terrain_bounce: f32,
    pub fuel_interval_px: f32,
    pub sample_height: fn(f32) -> f32,
    /// Optional overhead ceiling/obstacle surface Y at world X (smaller Y = higher on screen).
    pub sample_ceiling: Option<fn(f32) -> f32>,
    /// True when the playable surface is dynamic ocean water with traveling waves.
    pub is_water: bool,
}

impl Default for ScenePhysics {
    fn default() -> Self {
        Self {
            gravity_scale: 1.0,
            terrain_friction: 1.0,
            terrain_bounce: 0.0,
            fuel_interval_px: 7600.0,
            sample_height: countryside::sample_height,
            sample_ceiling: None,
            is_water: false,
        }
    }
}

/// All drawing/visual properties for a stage.
/// Individual scenes start from `SceneDrawing::default()` and override only what differs.
#[derive(Clone, Copy)]
pub struct SceneDrawing {
    pub hill_color: Color,
    pub build_backdrop: fn(&mut CanvasLayer),
    pub build_card_preview: fn(&mut Node2D, Vector2),
}

impl Default for SceneDrawing {
    fn default() -> Self {
        Self {
            hill_color: Color::BLACK,
            build_backdrop: countryside::build_backdrop,
            build_card_preview: countryside::build_card_preview,
        }
    }
}

pub fn disc_points(center: Vector2, radius: f32, segments: usize) -> PackedVector2Array {
    let mut pts = Vec::with_capacity(segments);
    for i in 0..segments {
        let a = (i as f32) * (TAU / segments as f32);
        pts.push(center + Vector2::new(a.cos(), a.sin()) * radius);
    }
    PackedVector2Array::from(pts.as_slice())
}
