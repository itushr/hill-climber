use godot::classes::{Line2D, Node2D, Polygon2D};
use godot::prelude::*;

use super::{
    VehicleConfig, VehicleDrawing, VehicleId, VehicleMode, VehiclePhysics, circle_points,
};

/// Rowboat overrides only boat-specific buoyancy, rowing, and silhouette properties.
/// Allowed in all scenes; on dry land the rower rows but the boat stays stranded in place.
pub fn config() -> VehicleConfig {
    VehicleConfig {
        id: VehicleId::Boat,
        physics: VehiclePhysics {
            mode: VehicleMode::Boat,
            chassis_mass: 18.0,
            center_of_mass: Vector2::new(0.0, 10.0),
            head_sensor_offset: Vector2::new(-10.0, -34.0),
            head_sensor_radius: 9.0,
            spawn_clearance_y: 26.0,

            driver_anchor: Vector2::new(-10.0, -10.0),
            driver_head_offset: Vector2::new(0.0, -19.0),
            driver_head_radius: 7.4,
            driver_torso_radius: 5.8,
            driver_torso_height: 19.0,

            boat_buoyancy_k: 920.0,
            boat_row_force: 35_000.0,
            boat_back_force: 16_000.0,
            boat_stroke_speed: 6.0,

            fuel_capacity: 100.0,
            fuel_drain_idle: 1.2,
            fuel_drain_throttle: 3.1,

            build_chassis_collider,
            ..VehiclePhysics::default()
        },
        drawing: VehicleDrawing {
            preview_scale: 0.90,
            preview_offset: Vector2::new(0.0, -2.0),
            build_chassis_visuals,
            build_driver_torso_visuals,
            build_driver_head_visuals,
            ..VehicleDrawing::default()
        },
    }
}

fn build_chassis_collider() -> PackedVector2Array {
    PackedVector2Array::from(&[
        Vector2::new(-64.0, -5.0),
        Vector2::new(56.0, -5.0),
        Vector2::new(72.0, -11.0),
        Vector2::new(54.0, 16.0),
        Vector2::new(-46.0, 18.0),
    ])
}

/// Pure-black expedition rowboat hull silhouette with upswept pointed bow, stern, and oarlock.
fn build_chassis_visuals(parent: &mut Node2D, color: Color) {
    let mut hull = Polygon2D::new_alloc();
    hull.set_color(color);
    hull.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-66.0, -8.0),
        Vector2::new(-56.0, -4.0),
        Vector2::new(54.0, -4.0),
        Vector2::new(74.0, -13.0),
        Vector2::new(66.0, 6.0),
        Vector2::new(48.0, 17.0),
        Vector2::new(-46.0, 18.0),
        Vector2::new(-60.0, 8.0),
    ]));
    parent.add_child(&hull);

    // Small raised oarlock post on the gunwale.
    let mut oarlock = Line2D::new_alloc();
    oarlock.set_default_color(color);
    oarlock.set_width(3.6);
    oarlock.set_points(&PackedVector2Array::from(&[
        Vector2::new(8.0, -4.0),
        Vector2::new(8.0, -9.0),
    ]));
    parent.add_child(&oarlock);
}

/// Full seated rower body at `driver_anchor = (-10.0, -10.0)` (torso + seated legs/boots
/// tucked inside the boat hull while seated, fully visible when detached on capsize/drown).
pub fn build_driver_torso_visuals(parent: &mut Node2D, color: Color) {
    let mut torso = Polygon2D::new_alloc();
    torso.set_color(color);
    torso.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-6.5, 6.0),
        Vector2::new(-5.5, -12.5),
        Vector2::new(4.5, -12.5),
        Vector2::new(7.0, 6.0),
    ]));
    parent.add_child(&torso);

    // Seated rower legs tucked inside the boat hull, fully visible when ejected.
    let mut leg_back = Line2D::new_alloc();
    leg_back.set_default_color(color);
    leg_back.set_width(5.2);
    leg_back.set_points(&PackedVector2Array::from(&[
        Vector2::new(-1.0, 5.5),
        Vector2::new(12.0, 9.5),
        Vector2::new(20.0, 17.0),
        Vector2::new(24.5, 15.5),
    ]));
    parent.add_child(&leg_back);

    let mut leg_front = Line2D::new_alloc();
    leg_front.set_default_color(color);
    leg_front.set_width(5.4);
    leg_front.set_points(&PackedVector2Array::from(&[
        Vector2::new(2.5, 5.5),
        Vector2::new(15.0, 9.0),
        Vector2::new(23.5, 16.5),
        Vector2::new(28.0, 15.0),
    ]));
    parent.add_child(&leg_front);
}

/// Rower head/cap centered at `driver_anchor + driver_head_offset`.
pub fn build_driver_head_visuals(parent: &mut Node2D, color: Color) {
    let mut head = Polygon2D::new_alloc();
    head.set_color(color);
    head.set_polygon(&circle_points(Vector2::ZERO, 7.4, 16));
    parent.add_child(&head);

    // Crisp cap brim facing forward (right).
    let mut brim = Polygon2D::new_alloc();
    brim.set_color(color);
    brim.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(3.0, -4.5),
        Vector2::new(11.5, -2.5),
        Vector2::new(4.5, -1.0),
    ]));
    parent.add_child(&brim);
}

/// Static arm & dipped oar pose used on the Home Screen photograph card.
pub fn build_static_preview_oar(parent: &mut Node2D, color: Color) {
    let mut arm = Line2D::new_alloc();
    arm.set_default_color(color);
    arm.set_width(4.0);
    arm.set_points(&PackedVector2Array::from(&[
        Vector2::new(-8.0, -19.0),
        Vector2::new(2.0, -14.0),
        Vector2::new(12.0, -17.0),
    ]));
    parent.add_child(&arm);

    let mut shaft = Line2D::new_alloc();
    shaft.set_default_color(color);
    shaft.set_width(3.4);
    shaft.set_points(&PackedVector2Array::from(&[
        Vector2::new(14.0, -18.5),
        Vector2::new(-18.0, 22.0),
    ]));
    parent.add_child(&shaft);

    let mut blade = Polygon2D::new_alloc();
    blade.set_color(color);
    blade.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-12.0, 14.0),
        Vector2::new(-24.0, 29.0),
        Vector2::new(-17.0, 32.0),
        Vector2::new(-8.0, 17.0),
    ]));
    parent.add_child(&blade);
}
