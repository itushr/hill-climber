use godot::classes::{CanvasLayer, ColorRect, Node2D, Polygon2D, control::LayoutPreset};
use godot::prelude::*;

use super::{SceneConfig, SceneDrawing, SceneId, ScenePhysics, disc_points};

/// Mars overrides only the physics & drawing properties that differ from `scenes/mod.rs` defaults.
pub fn config() -> SceneConfig {
    SceneConfig {
        id: SceneId::Mars,
        physics: ScenePhysics {
            gravity_scale: 0.38,
            terrain_friction: 0.78,
            terrain_bounce: 0.04,
            fuel_interval_px: 8400.0,
            sample_height,
            ..ScenePhysics::default()
        },
        drawing: SceneDrawing {
            build_backdrop,
            build_card_preview,
            ..SceneDrawing::default()
        },
    }
}

pub fn sample_height(x: f32) -> f32 {
    const BASE_Y: f32 = 340.0;

    if x < -180.0 {
        let back = (-180.0 - x) / 210.0;
        return BASE_Y - (back * back) * 280.0;
    }

    if x <= 300.0 {
        return BASE_Y;
    }

    let d = x - 300.0;
    let intro = (d / 600.0).clamp(0.0, 1.0);
    let smooth_intro = intro * intro * (3.0 - 2.0 * intro);
    let difficulty = 1.0 + (d / 14000.0).min(1.35);

    let basin = (d * 0.00145).sin() * 135.0 + (d * 0.00068).cos() * 90.0;
    let crater_lip = ((d * 0.0038).sin().abs() - 0.5) * 92.0;
    let rocky_ridge = (d * 0.0085 + 0.4).cos() * 26.0;
    let gravel = (d * 0.019).sin() * 7.5;

    BASE_Y + smooth_intro * difficulty * (basin + crater_lip + rocky_ridge + gravel)
}

pub fn build_backdrop(layer: &mut CanvasLayer) {
    let mut sky = ColorRect::new_alloc();
    sky.set_anchors_preset(LayoutPreset::FULL_RECT);
    sky.set_color(Color::from_rgba(0.84, 0.56, 0.42, 1.0));
    layer.add_child(&sky);

    for (height, alpha) in [
        (320.0, 0.08),
        (240.0, 0.10),
        (170.0, 0.13),
        (110.0, 0.16),
        (60.0, 0.18),
    ] {
        let mut band = ColorRect::new_alloc();
        band.set_anchors_preset(LayoutPreset::TOP_WIDE);
        band.set_position(Vector2::new(0.0, 0.0));
        band.set_size(Vector2::new(2400.0, height));
        band.set_color(Color::from_rgba(0.54, 0.28, 0.22, alpha));
        layer.add_child(&band);
    }

    for (top_offset, height, alpha) in [(-280.0, 300.0, 0.14), (-190.0, 210.0, 0.18)] {
        let mut haze = ColorRect::new_alloc();
        haze.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
        haze.set_position(Vector2::new(0.0, top_offset));
        haze.set_size(Vector2::new(2400.0, height));
        haze.set_color(Color::from_rgba(0.70, 0.39, 0.27, alpha));
        layer.add_child(&haze);
    }

    let mut decor = Node2D::new_alloc();
    decor.set_name("MarsBackdrop");

    for (sx, sy, sr) in [
        (130.0, 62.0, 2.2),
        (285.0, 94.0, 1.8),
        (460.0, 48.0, 2.5),
        (680.0, 74.0, 1.9),
        (815.0, 52.0, 2.0),
        (1060.0, 88.0, 2.3),
        (1240.0, 56.0, 1.7),
    ] {
        let mut star = Polygon2D::new_alloc();
        star.set_color(Color::from_rgba(0.98, 0.92, 0.85, 0.55));
        star.set_polygon(&disc_points(Vector2::new(sx, sy), sr, 8));
        decor.add_child(&star);
    }

    let mut phobos = Polygon2D::new_alloc();
    phobos.set_color(Color::from_rgba(0.93, 0.80, 0.70, 0.85));
    phobos.set_polygon(&disc_points(Vector2::new(880.0, 132.0), 40.0, 24));
    decor.add_child(&phobos);

    for (cx, cy, cr) in [(868.0, 124.0, 8.5), (894.0, 142.0, 6.0), (886.0, 116.0, 4.5)] {
        let mut crater = Polygon2D::new_alloc();
        crater.set_color(Color::from_rgba(0.78, 0.61, 0.50, 0.65));
        crater.set_polygon(&disc_points(Vector2::new(cx, cy), cr, 14));
        decor.add_child(&crater);
    }

    let mut deimos = Polygon2D::new_alloc();
    deimos.set_color(Color::from_rgba(0.96, 0.86, 0.78, 0.78));
    deimos.set_polygon(&disc_points(Vector2::new(985.0, 96.0), 14.0, 16));
    decor.add_child(&deimos);

    let mut mesas = Polygon2D::new_alloc();
    mesas.set_color(Color::from_rgba(0.50, 0.25, 0.19, 0.45));
    mesas.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-100.0, 900.0),
        Vector2::new(-100.0, 445.0),
        Vector2::new(110.0, 440.0),
        Vector2::new(190.0, 365.0),
        Vector2::new(350.0, 365.0),
        Vector2::new(425.0, 435.0),
        Vector2::new(660.0, 430.0),
        Vector2::new(745.0, 350.0),
        Vector2::new(965.0, 352.0),
        Vector2::new(1055.0, 428.0),
        Vector2::new(1360.0, 420.0),
        Vector2::new(1465.0, 362.0),
        Vector2::new(1690.0, 364.0),
        Vector2::new(1820.0, 430.0),
        Vector2::new(2200.0, 430.0),
        Vector2::new(2200.0, 900.0),
    ]));
    decor.add_child(&mesas);

    layer.add_child(&decor);
}

/// Miniature photograph preview of the Mars stage for the home screen card.
pub fn build_card_preview(parent: &mut Node2D, size: Vector2) {
    let mut sky = Polygon2D::new_alloc();
    sky.set_color(Color::from_rgba(0.84, 0.56, 0.42, 1.0));
    sky.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, 0.0),
        Vector2::new(size.x, 0.0),
        Vector2::new(size.x, size.y),
        Vector2::new(0.0, size.y),
    ]));
    parent.add_child(&sky);

    let mut upper = Polygon2D::new_alloc();
    upper.set_color(Color::from_rgba(0.56, 0.29, 0.23, 0.42));
    upper.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, 0.0),
        Vector2::new(size.x, 0.0),
        Vector2::new(size.x, size.y * 0.45),
        Vector2::new(0.0, size.y * 0.45),
    ]));
    parent.add_child(&upper);

    for (fx, fy) in [(0.18, 0.16), (0.44, 0.12), (0.62, 0.20), (0.88, 0.14)] {
        let mut star = Polygon2D::new_alloc();
        star.set_color(Color::from_rgba(0.98, 0.92, 0.85, 0.7));
        star.set_polygon(&disc_points(Vector2::new(size.x * fx, size.y * fy), 1.4, 6));
        parent.add_child(&star);
    }

    let phobos_center = Vector2::new(size.x * 0.72, size.y * 0.30);
    let mut phobos = Polygon2D::new_alloc();
    phobos.set_color(Color::from_rgba(0.93, 0.80, 0.70, 0.92));
    phobos.set_polygon(&disc_points(phobos_center, 14.0, 20));
    parent.add_child(&phobos);

    let mut crater = Polygon2D::new_alloc();
    crater.set_color(Color::from_rgba(0.76, 0.58, 0.48, 0.7));
    crater.set_polygon(&disc_points(phobos_center + Vector2::new(-4.0, -2.5), 3.4, 10));
    parent.add_child(&crater);

    let mut deimos = Polygon2D::new_alloc();
    deimos.set_color(Color::from_rgba(0.96, 0.86, 0.78, 0.85));
    deimos.set_polygon(&disc_points(Vector2::new(size.x * 0.86, size.y * 0.20), 5.0, 12));
    parent.add_child(&deimos);

    let mut mesa = Polygon2D::new_alloc();
    mesa.set_color(Color::from_rgba(0.52, 0.26, 0.20, 0.65));
    mesa.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, size.y),
        Vector2::new(0.0, size.y * 0.64),
        Vector2::new(size.x * 0.16, size.y * 0.64),
        Vector2::new(size.x * 0.24, size.y * 0.50),
        Vector2::new(size.x * 0.46, size.y * 0.50),
        Vector2::new(size.x * 0.55, size.y * 0.63),
        Vector2::new(size.x * 0.72, size.y * 0.63),
        Vector2::new(size.x * 0.80, size.y * 0.52),
        Vector2::new(size.x, size.y * 0.52),
        Vector2::new(size.x, size.y),
    ]));
    parent.add_child(&mesa);

    let mut crater_ridge = Polygon2D::new_alloc();
    crater_ridge.set_color(Color::BLACK);
    crater_ridge.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, size.y),
        Vector2::new(0.0, size.y * 0.72),
        Vector2::new(size.x * 0.18, size.y * 0.62),
        Vector2::new(size.x * 0.38, size.y * 0.78),
        Vector2::new(size.x * 0.62, size.y * 0.78),
        Vector2::new(size.x * 0.82, size.y * 0.60),
        Vector2::new(size.x, size.y * 0.69),
        Vector2::new(size.x, size.y),
    ]));
    parent.add_child(&crater_ridge);
}
