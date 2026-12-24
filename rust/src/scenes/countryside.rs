use godot::classes::{CanvasLayer, ColorRect, Node2D, Polygon2D, control::LayoutPreset};
use godot::prelude::*;

use super::{SceneConfig, SceneDrawing, SceneId, ScenePhysics, disc_points};

/// Countryside uses the baseline Earth physics & drawing defaults from `scenes/mod.rs`.
pub fn config() -> SceneConfig {
    SceneConfig {
        id: SceneId::Countryside,
        physics: ScenePhysics::default(),
        drawing: SceneDrawing::default(),
    }
}

pub fn sample_height(x: f32) -> f32 {
    const BASE_Y: f32 = 340.0;

    if x < -180.0 {
        let back = (-180.0 - x) / 220.0;
        return BASE_Y - (back * back) * 260.0;
    }

    if x <= 300.0 {
        return BASE_Y;
    }

    let d = x - 300.0;
    let intro = (d / 650.0).clamp(0.0, 1.0);
    let smooth_intro = intro * intro * (3.0 - 2.0 * intro);
    let difficulty = 1.0 + (d / 16000.0).min(1.4);

    let macro_hill = (d * 0.00175).sin() * 115.0 + (d * 0.00083).cos() * 75.0;
    let medium_hill = (d * 0.0046).sin() * 48.0 + (d * 0.0079 + 0.7).cos() * 24.0;
    let micro_bump = (d * 0.0155).sin() * 8.5;
    let climb_wave = -(d * 0.00042).sin().max(0.0) * 90.0;

    BASE_Y + smooth_intro * difficulty * (macro_hill + medium_hill + micro_bump + climb_wave)
}

pub fn build_backdrop(layer: &mut CanvasLayer) {
    let mut sky = ColorRect::new_alloc();
    sky.set_anchors_preset(LayoutPreset::FULL_RECT);
    sky.set_color(Color::from_rgba(0.92, 0.90, 0.86, 1.0));
    layer.add_child(&sky);

    let mut haze = ColorRect::new_alloc();
    haze.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
    haze.set_position(Vector2::new(0.0, -240.0));
    haze.set_size(Vector2::new(2400.0, 260.0));
    haze.set_color(Color::from_rgba(0.86, 0.83, 0.78, 0.55));
    layer.add_child(&haze);

    let mut decor = Node2D::new_alloc();
    decor.set_name("CountrysideBackdrop");

    let mut sun = Polygon2D::new_alloc();
    sun.set_color(Color::from_rgba(0.99, 0.98, 0.94, 0.85));
    sun.set_polygon(&disc_points(Vector2::new(920.0, 128.0), 54.0, 28));
    decor.add_child(&sun);

    let mut far_ridge = Polygon2D::new_alloc();
    far_ridge.set_color(Color::from_rgba(0.79, 0.77, 0.72, 0.45));
    far_ridge.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-100.0, 900.0),
        Vector2::new(-100.0, 440.0),
        Vector2::new(160.0, 395.0),
        Vector2::new(430.0, 425.0),
        Vector2::new(710.0, 360.0),
        Vector2::new(1020.0, 405.0),
        Vector2::new(1380.0, 355.0),
        Vector2::new(1780.0, 410.0),
        Vector2::new(2200.0, 385.0),
        Vector2::new(2200.0, 900.0),
    ]));
    decor.add_child(&far_ridge);

    layer.add_child(&decor);
}

/// Miniature photograph preview of the countryside stage for the home screen card.
pub fn build_card_preview(parent: &mut Node2D, size: Vector2) {
    let mut sky = Polygon2D::new_alloc();
    sky.set_color(Color::from_rgba(0.92, 0.90, 0.86, 1.0));
    sky.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, 0.0),
        Vector2::new(size.x, 0.0),
        Vector2::new(size.x, size.y),
        Vector2::new(0.0, size.y),
    ]));
    parent.add_child(&sky);

    let mut sun = Polygon2D::new_alloc();
    sun.set_color(Color::from_rgba(0.99, 0.98, 0.94, 0.95));
    sun.set_polygon(&disc_points(Vector2::new(size.x * 0.76, size.y * 0.28), 16.0, 20));
    parent.add_child(&sun);

    let mut far_hill = Polygon2D::new_alloc();
    far_hill.set_color(Color::from_rgba(0.76, 0.74, 0.69, 0.75));
    far_hill.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, size.y),
        Vector2::new(0.0, size.y * 0.62),
        Vector2::new(size.x * 0.28, size.y * 0.48),
        Vector2::new(size.x * 0.56, size.y * 0.58),
        Vector2::new(size.x * 0.84, size.y * 0.46),
        Vector2::new(size.x, size.y * 0.54),
        Vector2::new(size.x, size.y),
    ]));
    parent.add_child(&far_hill);

    let mut near_hill = Polygon2D::new_alloc();
    near_hill.set_color(Color::BLACK);
    near_hill.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, size.y),
        Vector2::new(0.0, size.y * 0.74),
        Vector2::new(size.x * 0.22, size.y * 0.62),
        Vector2::new(size.x * 0.48, size.y * 0.76),
        Vector2::new(size.x * 0.78, size.y * 0.56),
        Vector2::new(size.x, size.y * 0.68),
        Vector2::new(size.x, size.y),
    ]));
    parent.add_child(&near_hill);
}
