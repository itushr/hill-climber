use godot::classes::{CanvasLayer, ColorRect, Node2D, Polygon2D, control::LayoutPreset};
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
/// Waves roll right-to-left (`+ speed * time`) so crests actively strike the bow.
pub fn sample_wave_height(x: f32, time: f32) -> f32 {
    // Gentle swell right at the start pad, ramping quickly into dramatic striking waves ahead.
    let progress = ((x - 80.0) / 1100.0).clamp(0.0, 1.0);
    let intensity = 0.42 + 0.58 * (progress * progress * (3.0 - 2.0 * progress));
    let distance_scale = 1.0 + ((x - 400.0).max(0.0) / 14000.0).min(0.65);

    // Primary ocean swell rolling toward the boat.
    let p1 = x * 0.0062 + time * 2.15;
    let swell_1 = p1.sin() * 42.0 - p1.cos().abs() * 14.0;

    // Steeper secondary striking wave front.
    let p2 = x * 0.0128 + time * 3.55 + 1.1;
    let swell_2 = p2.sin() * 24.0 - (p2.sin().max(0.0)).powf(2.0) * 18.0;

    // Fine choppy surface ripples.
    let chop = (x * 0.027 + time * 5.4).sin() * 7.5;

    WATER_BASE_Y + intensity * distance_scale * (swell_1 + swell_2 + chop)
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

    // Subtle distant sea swell silhouette.
    let mut far_sea = Polygon2D::new_alloc();
    far_sea.set_color(Color::from_rgba(0.64, 0.72, 0.78, 0.42));
    far_sea.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-100.0, 900.0),
        Vector2::new(-100.0, 445.0),
        Vector2::new(240.0, 430.0),
        Vector2::new(560.0, 448.0),
        Vector2::new(880.0, 428.0),
        Vector2::new(1240.0, 446.0),
        Vector2::new(1620.0, 430.0),
        Vector2::new(2200.0, 442.0),
        Vector2::new(2200.0, 900.0),
    ]));
    decor.add_child(&far_sea);

    layer.add_child(&decor);
}

/// Miniature photograph preview showing coastal sky, sun, and bold rolling black ocean waves.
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

    // Distant hazy wave swell.
    let mut back_wave = Polygon2D::new_alloc();
    back_wave.set_color(Color::from_rgba(0.56, 0.65, 0.72, 0.62));
    back_wave.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, size.y),
        Vector2::new(0.0, size.y * 0.60),
        Vector2::new(size.x * 0.20, size.y * 0.50),
        Vector2::new(size.x * 0.42, size.y * 0.62),
        Vector2::new(size.x * 0.66, size.y * 0.48),
        Vector2::new(size.x * 0.88, size.y * 0.60),
        Vector2::new(size.x, size.y * 0.54),
        Vector2::new(size.x, size.y),
    ]));
    parent.add_child(&back_wave);

    // Foreground pure-black crashing ocean waves.
    let mut front_wave = Polygon2D::new_alloc();
    front_wave.set_color(Color::BLACK);
    front_wave.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, size.y),
        Vector2::new(0.0, size.y * 0.74),
        Vector2::new(size.x * 0.14, size.y * 0.60),
        Vector2::new(size.x * 0.28, size.y * 0.76),
        Vector2::new(size.x * 0.46, size.y * 0.54),
        Vector2::new(size.x * 0.62, size.y * 0.74),
        Vector2::new(size.x * 0.80, size.y * 0.58),
        Vector2::new(size.x, size.y * 0.72),
        Vector2::new(size.x, size.y),
    ]));
    parent.add_child(&front_wave);
}
