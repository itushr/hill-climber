use godot::classes::{Line2D, Node2D, Polygon2D};
use godot::prelude::*;

use super::{VehicleConfig, VehicleDrawing, VehicleId, VehiclePhysics, circle_points};

/// Bike overrides only the properties that differ from `VehiclePhysics::default()` / `VehicleDrawing::default()`.
pub fn config() -> VehicleConfig {
    VehicleConfig {
        id: VehicleId::Bike,
        physics: VehiclePhysics {
            chassis_mass: 13.5,
            wheel_mass: 2.4,
            wheel_radius: 22.0,
            rear_wheel_offset: Vector2::new(-42.0, 25.0),
            front_wheel_offset: Vector2::new(44.0, 25.0),
            center_of_mass: Vector2::new(-2.0, 5.0),
            head_sensor_offset: Vector2::new(-2.0, -40.0),
            head_sensor_radius: 11.0,
            spawn_clearance_y: 58.0,

            driver_anchor: Vector2::new(-10.0, -21.0),
            driver_head_offset: Vector2::new(8.0, -19.5),
            driver_head_radius: 9.2,
            driver_torso_radius: 6.5,
            driver_torso_height: 24.0,

            suspension_mount_y: 17.0,
            suspension_travel: 40.0,
            spring_rest_length: 23.0,
            spring_stiffness: 980.0,
            spring_damping: 19.0,

            drive_torque: 280_000.0,
            rear_drive_bias: 0.92,
            front_drive_bias: 0.08,
            brake_torque: 215_000.0,
            reverse_power_ratio: 0.35,
            engine_brake_torque: 10_000.0,
            max_wheel_omega: 64.0,
            reverse_omega_limit: -16.0,
            tire_friction: 2.15,
            tire_bounce: 0.02,

            air_pitch_gain: 250_000.0,
            air_pitch_max_torque: 700_000.0,
            max_air_omega: 5.4,
            ground_pitch_assist: 62_000.0,
            angular_damp_ground: 0.92,
            angular_damp_air: 0.32,

            fuel_capacity: 82.0,
            fuel_drain_idle: 1.45,
            fuel_drain_throttle: 3.5,

            build_chassis_collider,
            ..VehiclePhysics::default()
        },
        drawing: VehicleDrawing {
            rear_strut_anchor: Vector2::new(-12.0, 6.0),
            front_strut_anchor: Vector2::new(26.0, -16.0),
            wheel_spokes: 6,
            preview_scale: 0.86,
            build_chassis_visuals,
            build_driver_torso_visuals,
            build_driver_head_visuals,
            ..VehicleDrawing::default()
        },
    }
}

fn build_chassis_collider() -> PackedVector2Array {
    PackedVector2Array::from(&[
        Vector2::new(-48.0, -6.0),
        Vector2::new(-26.0, -14.0),
        Vector2::new(6.0, -20.0),
        Vector2::new(34.0, -18.0),
        Vector2::new(42.0, -2.0),
        Vector2::new(16.0, 14.0),
        Vector2::new(-24.0, 14.0),
    ])
}

fn build_chassis_visuals(parent: &mut Node2D, color: Color) {
    let mut frame = Polygon2D::new_alloc();
    frame.set_color(color);
    frame.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-22.0, 10.0),
        Vector2::new(-18.0, -6.0),
        Vector2::new(16.0, -12.0),
        Vector2::new(28.0, -6.0),
        Vector2::new(16.0, 12.0),
        Vector2::new(-12.0, 14.0),
    ]));
    parent.add_child(&frame);

    let mut fairing = Polygon2D::new_alloc();
    fairing.set_color(color);
    fairing.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-54.0, -10.0),
        Vector2::new(-32.0, -14.0),
        Vector2::new(-8.0, -10.0),
        Vector2::new(10.0, -20.0),
        Vector2::new(28.0, -18.0),
        Vector2::new(24.0, -8.0),
        Vector2::new(-28.0, -4.0),
        Vector2::new(-48.0, -4.0),
    ]));
    parent.add_child(&fairing);

    let mut front_fender = Polygon2D::new_alloc();
    front_fender.set_color(color);
    front_fender.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(26.0, -14.0),
        Vector2::new(46.0, -12.0),
        Vector2::new(56.0, -5.0),
        Vector2::new(42.0, -6.0),
        Vector2::new(26.0, -8.0),
    ]));
    parent.add_child(&front_fender);

    let mut exhaust = Line2D::new_alloc();
    exhaust.set_default_color(color);
    exhaust.set_width(5.5);
    exhaust.set_points(&PackedVector2Array::from(&[
        Vector2::new(-8.0, 8.0),
        Vector2::new(-44.0, -2.0),
    ]));
    parent.add_child(&exhaust);

    let mut handlebar = Line2D::new_alloc();
    handlebar.set_default_color(color);
    handlebar.set_width(4.5);
    handlebar.set_points(&PackedVector2Array::from(&[
        Vector2::new(25.0, -16.0),
        Vector2::new(20.0, -27.0),
        Vector2::new(14.0, -28.0),
    ]));
    parent.add_child(&handlebar);
}

/// Rider body, leg, and arms relative to `driver_anchor` (`(-10.0, -21.0)` in chassis space).
fn build_driver_torso_visuals(parent: &mut Node2D, color: Color) {
    let mut leg = Line2D::new_alloc();
    leg.set_default_color(color);
    leg.set_width(7.0);
    leg.set_points(&PackedVector2Array::from(&[
        Vector2::new(-6.0, 8.0),
        Vector2::new(12.0, 17.0),
        Vector2::new(5.0, 32.0),
    ]));
    parent.add_child(&leg);

    let mut torso = Polygon2D::new_alloc();
    torso.set_color(color);
    torso.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-11.0, 8.0),
        Vector2::new(-1.0, -12.0),
        Vector2::new(12.0, -10.0),
        Vector2::new(3.0, 11.0),
    ]));
    parent.add_child(&torso);

    let mut arm = Line2D::new_alloc();
    arm.set_default_color(color);
    arm.set_width(5.0);
    arm.set_points(&PackedVector2Array::from(&[
        Vector2::new(6.0, -9.0),
        Vector2::new(17.0, -4.0),
        Vector2::new(25.0, -6.0),
    ]));
    parent.add_child(&arm);
}

/// Motocross helmet with visor peak centered at local origin (`driver_anchor + driver_head_offset`).
fn build_driver_head_visuals(parent: &mut Node2D, color: Color) {
    let mut helmet = Polygon2D::new_alloc();
    helmet.set_color(color);
    helmet.set_polygon(&circle_points(Vector2::ZERO, 9.2, 16));
    parent.add_child(&helmet);

    let mut visor = Polygon2D::new_alloc();
    visor.set_color(color);
    visor.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(4.5, -5.5),
        Vector2::new(15.0, -2.5),
        Vector2::new(6.5, -1.0),
    ]));
    parent.add_child(&visor);
}
