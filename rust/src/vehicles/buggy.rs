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
            build_driver_torso_visuals,
            build_driver_head_visuals,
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
    cage.set_width(5.0);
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

    // Steering column extending from dashboard up to the driver's hands at (13.5, -15.5).
    let mut steering_column = Line2D::new_alloc();
    steering_column.set_default_color(color);
    steering_column.set_width(3.4);
    steering_column.set_points(&PackedVector2Array::from(&[
        Vector2::new(24.0, -8.5),
        Vector2::new(14.5, -15.5),
    ]));
    parent.add_child(&steering_column);

    // Angled steering wheel rim directly gripped by the driver's hands.
    let mut steering_wheel = Line2D::new_alloc();
    steering_wheel.set_default_color(color);
    steering_wheel.set_width(3.8);
    steering_wheel.set_points(&PackedVector2Array::from(&[
        Vector2::new(11.8, -19.5),
        Vector2::new(16.2, -11.5),
    ]));
    parent.add_child(&steering_wheel);
}

/// Full seated driver silhouette (torso, arm reaching steering wheel, and bent legs + boots
/// tucked inside the buggy cabin while seated, fully visible when detached).
/// Origin is `driver_anchor` (`(-4.0, -10.5)` in chassis space).
pub fn build_driver_torso_visuals(parent: &mut Node2D, color: Color) {
    let mut torso = Polygon2D::new_alloc();
    torso.set_color(color);
    torso.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-6.0, 7.5),
        Vector2::new(-5.0, -7.5),
        Vector2::new(4.0, -7.5),
        Vector2::new(6.5, 7.5),
    ]));
    parent.add_child(&torso);

    // Seated legs (thigh -> knee -> shin -> boot), hidden inside cabin until detached.
    let mut leg_back = Line2D::new_alloc();
    leg_back.set_default_color(color);
    leg_back.set_width(5.2);
    leg_back.set_points(&PackedVector2Array::from(&[
        Vector2::new(-1.0, 6.5),
        Vector2::new(11.5, 9.0),
        Vector2::new(16.0, 19.0),
        Vector2::new(21.0, 19.0),
    ]));
    parent.add_child(&leg_back);

    let mut leg_front = Line2D::new_alloc();
    leg_front.set_default_color(color);
    leg_front.set_width(5.4);
    leg_front.set_points(&PackedVector2Array::from(&[
        Vector2::new(2.0, 6.5),
        Vector2::new(14.5, 8.5),
        Vector2::new(19.5, 18.5),
        Vector2::new(24.5, 18.5),
    ]));
    parent.add_child(&leg_front);

    let mut arm = Line2D::new_alloc();
    arm.set_default_color(color);
    arm.set_width(3.8);
    arm.set_points(&PackedVector2Array::from(&[
        Vector2::new(2.0, -5.0),
        Vector2::new(10.5, -3.5),
        Vector2::new(17.8, -5.0),
    ]));
    parent.add_child(&arm);
}

/// Compact buggy driver helmet centered at local origin (`driver_anchor + driver_head_offset`).
pub fn build_driver_head_visuals(parent: &mut Node2D, color: Color) {
    let mut helmet = Polygon2D::new_alloc();
    helmet.set_color(color);
    helmet.set_polygon(&circle_points(Vector2::ZERO, 7.2, 16));
    parent.add_child(&helmet);
}
