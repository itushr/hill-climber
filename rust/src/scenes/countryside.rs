use std::f32::consts::TAU;

use godot::classes::{CanvasLayer, ColorRect, Node2D, Polygon2D, control::LayoutPreset};
use godot::prelude::*;

use super::{SceneId, SceneProps};

pub fn props() -> SceneProps {
    SceneProps {
        id: SceneId::Countryside,
        name: "COUNTRYSIDE",
        subtitle: "Rolling Earth Ridges",
        gravity_scale: 1.0,
        gravity_label: "1.00g",
        terrain_friction: 1.0,
        terrain_bounce: 0.0,
        grip_label: "HIGH",
        fuel_interval_px: 7600.0,
        sky_color: Color::from_rgba(0.92, 0.90, 0.86, 1.0),
        horizon_color: Color::from_rgba(0.86, 0.83, 0.78, 1.0),
        accent_color: Color::from_rgba(0.98, 0.96, 0.91, 0.9),
        hill_color: Color::BLACK,
        sample_height,
        build_backdrop,
    }
}

/// Computes the world Y coordinate of the countryside hill surface at world X.
/// In Godot 2D, larger Y is lower on screen.
pub fn sample_height(x: f32) -> f32 {
    const BASE_Y: f32 = 340.0;

    // Gentle backstop ramp behind the starting line so the vehicle cannot reverse off-world.
    if x < -180.0 {
        let back = (-180.0 - x) / 220.0;
        return BASE_Y - (back * back) * 260.0;
    }

    // Flat starting pad around x = 0..300.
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

    // Subtle soft lower horizon haze band.
    let mut haze = ColorRect::new_alloc();
    haze.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
    haze.set_position(Vector2::new(0.0, -240.0));
    haze.set_size(Vector2::new(2400.0, 260.0));
    haze.set_color(Color::from_rgba(0.86, 0.83, 0.78, 0.55));
    layer.add_child(&haze);

    // Soft pale daylight sun disc in the upper-right sky.
    let mut decor = Node2D::new_alloc();
    decor.set_name("CountrysideBackdrop");

    let mut sun = Polygon2D::new_alloc();
    sun.set_color(Color::from_rgba(0.99, 0.98, 0.94, 0.85));
    sun.set_polygon(&disc_points(Vector2::new(920.0, 128.0), 54.0, 28));
    decor.add_child(&sun);

    // Soft distant background ridge silhouette for depth.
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

fn disc_points(center: Vector2, radius: f32, segments: usize) -> PackedVector2Array {
    let mut pts = Vec::with_capacity(segments);
    for i in 0..segments {
        let a = (i as f32) * (TAU / segments as f32);
        pts.push(center + Vector2::new(a.cos(), a.sin()) * radius);
    }
    PackedVector2Array::from(pts.as_slice())
}
