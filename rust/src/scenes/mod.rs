pub mod countryside;
pub mod mars;

use godot::classes::CanvasLayer;
use godot::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneId {
    Countryside,
    Mars,
}

impl SceneId {
    pub const ALL: &'static [SceneId] = &[SceneId::Countryside, SceneId::Mars];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&id| id == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&id| id == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn props(self) -> SceneProps {
        match self {
            SceneId::Countryside => countryside::props(),
            SceneId::Mars => mars::props(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct SceneProps {
    pub id: SceneId,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub gravity_scale: f32,
    pub gravity_label: &'static str,
    pub terrain_friction: f32,
    pub terrain_bounce: f32,
    pub grip_label: &'static str,
    pub fuel_interval_px: f32,
    pub sky_color: Color,
    pub horizon_color: Color,
    pub accent_color: Color,
    pub hill_color: Color,
    pub sample_height: fn(f32) -> f32,
    pub build_backdrop: fn(&mut CanvasLayer),
}
