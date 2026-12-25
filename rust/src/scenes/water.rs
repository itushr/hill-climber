use std::f32::consts::TAU;

use godot::classes::{CanvasLayer, ColorRect, Line2D, Node2D, Polygon2D, control::LayoutPreset};
use godot::prelude::*;

use super::{SceneConfig, SceneDrawing, SceneId, ScenePhysics, disc_points};

pub const WATER_BASE_Y: f32 = 340.0;

/// Ocean wave stage: dynamic striking black waves where the Boat floats and rows forward,
/// wheeled vehicles sink, and Helicopter can lift off before sinking to face high-altitude winds.
pub fn config() -> SceneConfig {
    SceneConfig {
        id: SceneId::Water,
        physics: ScenePhysics {
            gravity_scale: 0.95,
            fuel_interval_px: 5200.0,
            sample_height: sample_calm_surface,
            is_water: true,
            ..ScenePhysics::default()
        },
        drawing: SceneDrawing {
            build_backdrop,
            build_card_preview,
            ..SceneDrawing::default()
        },
    }
}

/// Static baseline surface height used for spawning before wave motion begins.
pub fn sample_calm_surface(_x: f32) -> f32 {
    WATER_BASE_Y
}

/// Dynamic ocean wave height Y at world X and elapsed time (seconds).
/// Smooth, rhythmic rolling swells create predictable wave ramps that launch the boat
/// into the air at speed so the player can level their landing with skill.
pub fn sample_wave_height(x: f32, time: f32) -> f32 {
    let progress = ((x - 100.0) / 850.0).clamp(0.0, 1.0);
    let intensity = 0.35 + 0.65 * (progress * progress * (3.0 - 2.0 * progress));
    let distance_scale = 1.0 + ((x - 400.0).max(0.0) / 16000.0).min(0.55);

    // Primary smooth ocean swell rolling toward the boat.
    let p1 = x * 0.0058 + time * 1.95;
    let swell_1 = p1.sin() * 52.0;

    // Secondary rhythmic wave crest giving clean launch lips.
    let p2 = x * 0.0112 + time * 2.95 + 0.9;
    let swell_2 = p2.sin() * 24.0;

    WATER_BASE_Y + intensity * distance_scale * (swell_1 + swell_2)
}

/// Approximate spatial wave slope (dy / dx) at world X and time.
pub fn sample_wave_slope(x: f32, time: f32) -> f32 {
    let eps = 8.0;
    (sample_wave_height(x + eps, time) - sample_wave_height(x - eps, time)) / (2.0 * eps)
}

pub fn build_backdrop(layer: &mut CanvasLayer) {
    // Crisp overcast coastal daylight sky so black waves and black vehicles pop sharply.
    let mut sky = ColorRect::new_alloc();
    sky.set_anchors_preset(LayoutPreset::FULL_RECT);
    sky.set_color(Color::from_rgba(0.84, 0.89, 0.92, 1.0));
    layer.add_child(&sky);

    // Subtle upper atmospheric depth bands.
    for (height, alpha) in [(260.0, 0.08), (150.0, 0.11), (75.0, 0.14)] {
        let mut band = ColorRect::new_alloc();
        band.set_anchors_preset(LayoutPreset::TOP_WIDE);
        band.set_position(Vector2::new(0.0, 0.0));
        band.set_size(Vector2::new(2400.0, height));
        band.set_color(Color::from_rgba(0.56, 0.67, 0.76, alpha));
        layer.add_child(&band);
    }

    // Soft coastal mist along lower horizon.
    let mut mist = ColorRect::new_alloc();
    mist.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
    mist.set_position(Vector2::new(0.0, -260.0));
    mist.set_size(Vector2::new(2400.0, 280.0));
    mist.set_color(Color::from_rgba(0.93, 0.96, 0.98, 0.42));
    layer.add_child(&mist);

    let mut decor = Node2D::new_alloc();
    decor.set_name("WaterBackdrop");

    // Pale overcast coastal sun.
    let mut sun = Polygon2D::new_alloc();
    sun.set_color(Color::from_rgba(0.99, 0.99, 0.97, 0.88));
    sun.set_polygon(&disc_points(Vector2::new(910.0, 126.0), 46.0, 26));
    decor.add_child(&sun);

    layer.add_child(&decor);
}

/// Miniature photograph preview showing coastal sky, sun, and single-layered bluish ocean waves.
pub fn build_card_preview(parent: &mut Node2D, size: Vector2) {
    let mut sky = Polygon2D::new_alloc();
    sky.set_color(Color::from_rgba(0.84, 0.89, 0.92, 1.0));
    sky.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, 0.0),
        Vector2::new(size.x, 0.0),
        Vector2::new(size.x, size.y),
        Vector2::new(0.0, size.y),
    ]));
    parent.add_child(&sky);

    let mut sun = Polygon2D::new_alloc();
    sun.set_color(Color::from_rgba(0.99, 0.99, 0.97, 0.92));
    sun.set_polygon(&disc_points(
        Vector2::new(size.x * 0.76, size.y * 0.26),
        14.0,
        20,
    ));
    parent.add_child(&sun);

    // Smooth rolling bluish ocean waves (sinusoidal swells, not pointed mountains).
    let samples = 44usize;
    let base_y = size.y * 0.64;
    let mut wave_pts = Vec::with_capacity(samples + 3);
    let mut crest_pts = Vec::with_capacity(samples + 1);
    wave_pts.push(Vector2::new(0.0, size.y));
    for i in 0..=samples {
        let frac = (i as f32) / (samples as f32);
        let x = frac * size.x;
        let swell = (frac * TAU * 1.85 + 0.55).sin() * 8.5
            + (frac * TAU * 3.70 + 1.35).sin() * 2.4;
        let y = base_y + swell;
        wave_pts.push(Vector2::new(x, y));
        crest_pts.push(Vector2::new(x, y));
    }
    wave_pts.push(Vector2::new(size.x, size.y));

    let mut wave = Polygon2D::new_alloc();
    wave.set_color(Color::from_rgba(0.49, 0.58, 0.65, 1.0));
    wave.set_polygon(&PackedVector2Array::from(wave_pts.as_slice()));
    parent.add_child(&wave);

    // Subtle light crest shimmer along the smooth wave surface + gentle surface ripples.
    let mut crest = Line2D::new_alloc();
    crest.set_default_color(Color::from_rgba(0.88, 0.93, 0.96, 0.70));
    crest.set_width(1.8);
    crest.set_points(&PackedVector2Array::from(crest_pts.as_slice()));
    parent.add_child(&crest);

    for (rx0, rx1, ry) in [
        (0.14_f32, 0.36_f32, 0.80_f32),
        (0.54_f32, 0.82_f32, 0.86_f32),
        (0.26_f32, 0.46_f32, 0.91_f32),
    ] {
        let mut ripple = Line2D::new_alloc();
        ripple.set_default_color(Color::from_rgba(0.84, 0.90, 0.94, 0.38));
        ripple.set_width(1.5);
        let mut rpts = Vec::with_capacity(9);
        for j in 0..=8 {
            let f = (j as f32) / 8.0;
            let x = size.x * (rx0 + (rx1 - rx0) * f);
            let y = size.y * ry + (f * std::f32::consts::PI * 2.0).sin() * 1.6;
            rpts.push(Vector2::new(x, y));
        }
        ripple.set_points(&PackedVector2Array::from(rpts.as_slice()));
        parent.add_child(&ripple);
    }
}
