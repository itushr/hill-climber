use godot::classes::{Line2D, Node2D, Polygon2D};
use godot::prelude::*;

use super::{VehicleConfig, VehicleDrawing, VehicleId, VehiclePhysics, circle_points};

/// Buggy uses the baseline physics & drawing defaults from `vehicles/mod.rs`.
pub fn config() -> VehicleConfig {
    VehicleConfig {
        id: VehicleId::Buggy,
        physics: VehiclePhysics {
            build_chassis_collider,
            ..VehiclePhysics::default()
        },
        drawing: VehicleDrawing {
            build_chassis_visuals,
            ..VehicleDrawing::default()
        },
    }
}

pub fn build_chassis_collider() -> PackedVector2Array {
    PackedVector2Array::from(&[
        Vector2::new(-68.0, 10.0),
        Vector2::new(-64.0, -8.0),
        Vector2::new(-42.0, -14.0),
        Vector2::new(-22.0, -28.0),
        Vector2::new(14.0, -28.0),
        Vector2::new(34.0, -12.0),
        Vector2::new(66.0, -4.0),
        Vector2::new(72.0, 10.0),
        Vector2::new(56.0, 18.0),
        Vector2::new(-56.0, 18.0),
    ])
}

pub fn build_chassis_visuals(parent: &mut Node2D, color: Color) {
    let mut body = Polygon2D::new_alloc();
    body.set_color(color);
    body.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-70.0, 12.0),
        Vector2::new(-65.0, -7.0),
        Vector2::new(-44.0, -13.0),
        Vector2::new(-28.0, -13.0),
        Vector2::new(-20.0, -3.0),
        Vector2::new(18.0, -3.0),
        Vector2::new(26.0, -13.0),
        Vector2::new(66.0, -5.0),
        Vector2::new(74.0, 9.0),
        Vector2::new(68.0, 18.0),
        Vector2::new(30.0, 18.0),
        Vector2::new(22.0, 11.0),
        Vector2::new(-24.0, 11.0),
        Vector2::new(-32.0, 18.0),
        Vector2::new(-66.0, 18.0),
    ]));
    parent.add_child(&body);

    let mut cage = Line2D::new_alloc();
    cage.set_default_color(color);
    cage.set_width(5.5);
    cage.set_points(&PackedVector2Array::from(&[
        Vector2::new(-34.0, -11.0),
        Vector2::new(-20.0, -33.0),
        Vector2::new(15.0, -33.0),
        Vector2::new(30.0, -11.0),
    ]));
    parent.add_child(&cage);

    let mut spoiler = Line2D::new_alloc();
    spoiler.set_default_color(color);
    spoiler.set_width(4.5);
    spoiler.set_points(&PackedVector2Array::from(&[
        Vector2::new(-66.0, -7.0),
        Vector2::new(-74.0, -18.0),
        Vector2::new(-58.0, -18.0),
    ]));
    parent.add_child(&spoiler);

    let mut torso = Polygon2D::new_alloc();
    torso.set_color(color);
    torso.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-14.0, -2.0),
        Vector2::new(-11.0, -22.0),
        Vector2::new(3.0, -22.0),
        Vector2::new(8.0, -2.0),
    ]));
    parent.add_child(&torso);

    let mut helmet = Polygon2D::new_alloc();
    helmet.set_color(color);
    helmet.set_polygon(&circle_points(Vector2::new(-4.0, -31.0), 10.5, 16));
    parent.add_child(&helmet);
}
