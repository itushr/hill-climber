use godot::classes::{CanvasLayer, ColorRect, Node2D, Polygon2D, control::LayoutPreset};
use godot::prelude::*;

use super::{SceneConfig, SceneDrawing, SceneId, ScenePhysics};

/// Cavern corridor stage with both lower hills/mounds and overhead hanging obstacles.
/// Playable by Helicopter as well as Buggy and Bike.
pub fn config() -> SceneConfig {
    SceneConfig {
        id: SceneId::Cavern,
        physics: ScenePhysics {
            gravity_scale: 0.92,
            terrain_friction: 0.95,
            fuel_interval_px: 7200.0,
            sample_height,
            sample_ceiling: Some(sample_ceiling),
            ..ScenePhysics::default()
        },
        drawing: SceneDrawing {
            build_backdrop,
            build_card_preview,
            ..SceneDrawing::default()
        },
    }
}

/// Lower floor surface with rising rock mounds and valleys (driveable by wheeled vehicles too).
pub fn sample_height(x: f32) -> f32 {
    const BASE_Y: f32 = 340.0;

    if x < -180.0 {
        let back = (-180.0 - x) / 220.0;
        return BASE_Y - (back * back) * 240.0;
    }

    if x <= 320.0 {
        return BASE_Y;
    }

    let d = x - 320.0;
    let intro = (d / 550.0).clamp(0.0, 1.0);
    let smooth_intro = intro * intro * (3.0 - 2.0 * intro);
    let difficulty = 1.0 + (d / 18000.0).min(0.65);

    // Broad canyon weave + pronounced lower pillar-like mounds.
    let corridor_wave = (d * 0.0014).sin() * 115.0 + (d * 0.00062).cos() * 65.0;
    let lower_obstacle = ((d * 0.0044).sin().max(0.0)).powf(2.0) * -105.0;
    let rock_detail = (d * 0.0115).sin() * 14.0;

    BASE_Y + smooth_intro * (corridor_wave + difficulty * lower_obstacle + rock_detail)
}

/// Overhead ceiling with hanging rock formations/stalactite obstacles.
/// Guaranteed safe clearance above `sample_height(x)` so both flying and wheeled vehicles fit.
pub fn sample_ceiling(x: f32) -> f32 {
    let floor_y = sample_height(x);

    if x <= 320.0 {
        return floor_y - 520.0;
    }

    let d = x - 320.0;
    let intro = (d / 650.0).clamp(0.0, 1.0);
    let smooth_intro = intro * intro * (3.0 - 2.0 * intro);
    let difficulty = 1.0 + (d / 20000.0).min(0.45);

    // Base corridor height narrows gradually as distance increases.
    let base_gap = (470.0 - smooth_intro * 115.0).max(320.0);

    // Hanging upper obstacles offset in phase from the lower mounds so the path weaves up & down.
    let stalactite_wave = ((d * 0.0044 + 2.55).sin().max(0.0)).powf(2.0) * 145.0 * difficulty;
    let jagged_hang = ((d * 0.0092 + 0.8).sin().max(0.0)).powf(1.8) * 58.0;

    let raw_ceiling = floor_y - base_gap + smooth_intro * (stalactite_wave + jagged_hang);
    // Guarantee minimum vertical clearance of 205 px so every vehicle can pass cleanly.
    raw_ceiling.min(floor_y - 205.0)
}

pub fn build_backdrop(layer: &mut CanvasLayer) {
    // Cool misty slate-blue cavern atmosphere so black top & bottom rocks stand out sharply.
    let mut sky = ColorRect::new_alloc();
    sky.set_anchors_preset(LayoutPreset::FULL_RECT);
    sky.set_color(Color::from_rgba(0.76, 0.81, 0.85, 1.0));
    layer.add_child(&sky);

    // Soft deeper twilight shadow bands near top and bottom edges.
    for (height, alpha) in [(260.0, 0.10), (160.0, 0.14), (80.0, 0.18)] {
        let mut top_band = ColorRect::new_alloc();
        top_band.set_anchors_preset(LayoutPreset::TOP_WIDE);
        top_band.set_position(Vector2::new(0.0, 0.0));
        top_band.set_size(Vector2::new(2400.0, height));
        top_band.set_color(Color::from_rgba(0.36, 0.43, 0.50, alpha));
        layer.add_child(&top_band);
    }

    let mut decor = Node2D::new_alloc();
    decor.set_name("CavernBackdrop");

    // Distant hazy background cave ceiling stalactites.
    let mut far_top = Polygon2D::new_alloc();
    far_top.set_color(Color::from_rgba(0.55, 0.62, 0.68, 0.42));
    far_top.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-100.0, -200.0),
        Vector2::new(-100.0, 145.0),
        Vector2::new(180.0, 195.0),
        Vector2::new(310.0, 125.0),
        Vector2::new(560.0, 220.0),
        Vector2::new(720.0, 130.0),
        Vector2::new(1020.0, 205.0),
        Vector2::new(1240.0, 118.0),
        Vector2::new(1540.0, 190.0),
        Vector2::new(2200.0, 140.0),
        Vector2::new(2200.0, -200.0),
    ]));
    decor.add_child(&far_top);

    // Distant hazy background lower canyon spires.
    let mut far_bot = Polygon2D::new_alloc();
    far_bot.set_color(Color::from_rgba(0.55, 0.62, 0.68, 0.42));
    far_bot.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-100.0, 900.0),
        Vector2::new(-100.0, 470.0),
        Vector2::new(220.0, 410.0),
        Vector2::new(420.0, 475.0),
        Vector2::new(690.0, 395.0),
        Vector2::new(920.0, 465.0),
        Vector2::new(1190.0, 385.0),
        Vector2::new(1480.0, 455.0),
        Vector2::new(2200.0, 420.0),
        Vector2::new(2200.0, 900.0),
    ]));
    decor.add_child(&far_bot);

    layer.add_child(&decor);
}

/// Miniature photograph preview showing both overhead hanging obstacles and bottom rocky hills.
pub fn build_card_preview(parent: &mut Node2D, size: Vector2) {
    let mut sky = Polygon2D::new_alloc();
    sky.set_color(Color::from_rgba(0.76, 0.81, 0.85, 1.0));
    sky.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, 0.0),
        Vector2::new(size.x, 0.0),
        Vector2::new(size.x, size.y),
        Vector2::new(0.0, size.y),
    ]));
    parent.add_child(&sky);

    // Background hazy columns.
    let mut haze_top = Polygon2D::new_alloc();
    haze_top.set_color(Color::from_rgba(0.54, 0.61, 0.68, 0.55));
    haze_top.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, 0.0),
        Vector2::new(size.x, 0.0),
        Vector2::new(size.x, size.y * 0.28),
        Vector2::new(size.x * 0.72, size.y * 0.42),
        Vector2::new(size.x * 0.48, size.y * 0.24),
        Vector2::new(size.x * 0.22, size.y * 0.36),
        Vector2::new(0.0, size.y * 0.22),
    ]));
    parent.add_child(&haze_top);

    // Foreground pure-black upper hanging stalactites / obstacles.
    let mut upper_rocks = Polygon2D::new_alloc();
    upper_rocks.set_color(Color::BLACK);
    upper_rocks.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, 0.0),
        Vector2::new(size.x, 0.0),
        Vector2::new(size.x, size.y * 0.24),
        Vector2::new(size.x * 0.82, size.y * 0.16),
        Vector2::new(size.x * 0.64, size.y * 0.44),
        Vector2::new(size.x * 0.48, size.y * 0.18),
        Vector2::new(size.x * 0.28, size.y * 0.38),
        Vector2::new(size.x * 0.12, size.y * 0.16),
        Vector2::new(0.0, size.y * 0.26),
    ]));
    parent.add_child(&upper_rocks);

    // Foreground pure-black lower rising obstacles.
    let mut lower_rocks = Polygon2D::new_alloc();
    lower_rocks.set_color(Color::BLACK);
    lower_rocks.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, size.y),
        Vector2::new(0.0, size.y * 0.76),
        Vector2::new(size.x * 0.16, size.y * 0.68),
        Vector2::new(size.x * 0.40, size.y * 0.56),
        Vector2::new(size.x * 0.56, size.y * 0.78),
        Vector2::new(size.x * 0.80, size.y * 0.60),
        Vector2::new(size.x, size.y * 0.74),
        Vector2::new(size.x, size.y),
    ]));
    parent.add_child(&lower_rocks);
}
