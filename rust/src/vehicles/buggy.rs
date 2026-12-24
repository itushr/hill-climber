use std::f32::consts::TAU;

use godot::classes::{Line2D, Polygon2D, RigidBody2D};
use godot::prelude::*;

use super::{VehicleDisplayStats, VehicleId, VehicleProps};

pub fn props() -> VehicleProps {
    VehicleProps {
        id: VehicleId::Buggy,
        name: "BUGGY",
        tagline: "4WD All-Terrain Cage",

        chassis_mass: 24.0,
        wheel_mass: 3.5,
        wheel_radius: 24.0,
        rear_wheel_offset: Vector2::new(-54.0, 26.0),
        front_wheel_offset: Vector2::new(54.0, 26.0),
        rear_strut_anchor: Vector2::new(-54.0, 6.0),
        front_strut_anchor: Vector2::new(54.0, 6.0),
        center_of_mass: Vector2::new(-3.0, 10.0),
        head_sensor_offset: Vector2::new(-5.0, -34.0),
        head_sensor_radius: 13.0,
        spawn_clearance_y: 62.0,

        suspension_mount_y: 18.0,
        suspension_travel: 42.0,
        spring_rest_length: 24.0,
        spring_stiffness: 1450.0,
        spring_damping: 28.0,

        drive_torque: 350_000.0,
        rear_drive_bias: 0.56,
        front_drive_bias: 0.44,
        brake_torque: 265_000.0,
        reverse_power_ratio: 0.45,
        engine_brake_torque: 14_000.0,
        max_wheel_omega: 52.0,
        reverse_omega_limit: -22.0,
        tire_friction: 1.9,
        tire_bounce: 0.03,

        air_flip_torque: 3_200_000.0,
        max_air_omega: 7.2,
        air_idle_damp_torque: 320_000.0,
        ground_pitch_assist: 90_000.0,
        angular_damp_ground: 1.15,
        angular_damp_air: 0.08,

        fuel_capacity: 100.0,
        fuel_drain_idle: 1.6,
        fuel_drain_throttle: 3.8,

        stats: VehicleDisplayStats {
            power: 0.72,
            brakes: 0.82,
            agility: 0.65,
        },
        build_chassis_collider,
        build_chassis_visuals,
        wheel_spokes: 5,
    }
}

fn build_chassis_collider() -> PackedVector2Array {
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

fn build_chassis_visuals(chassis: &mut Gd<RigidBody2D>) {
    // Pure-black off-road buggy body silhouette.
    let mut body = Polygon2D::new_alloc();
    body.set_color(Color::BLACK);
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
    chassis.add_child(&body);

    // Open roll-cage bars.
    let mut cage = Line2D::new_alloc();
    cage.set_default_color(Color::BLACK);
    cage.set_width(5.5);
    cage.set_points(&PackedVector2Array::from(&[
        Vector2::new(-34.0, -11.0),
        Vector2::new(-20.0, -33.0),
        Vector2::new(15.0, -33.0),
        Vector2::new(30.0, -11.0),
    ]));
    chassis.add_child(&cage);

    // Rear spoiler brace.
    let mut spoiler = Line2D::new_alloc();
    spoiler.set_default_color(Color::BLACK);
    spoiler.set_width(4.5);
    spoiler.set_points(&PackedVector2Array::from(&[
        Vector2::new(-66.0, -7.0),
        Vector2::new(-74.0, -18.0),
        Vector2::new(-58.0, -18.0),
    ]));
    chassis.add_child(&spoiler);

    // Driver torso silhouette inside cockpit.
    let mut torso = Polygon2D::new_alloc();
    torso.set_color(Color::BLACK);
    torso.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-14.0, -2.0),
        Vector2::new(-11.0, -22.0),
        Vector2::new(3.0, -22.0),
        Vector2::new(8.0, -2.0),
    ]));
    chassis.add_child(&torso);

    // Driver helmet silhouette.
    let mut helmet = Polygon2D::new_alloc();
    helmet.set_color(Color::BLACK);
    helmet.set_polygon(&circle_points(Vector2::new(-4.0, -31.0), 10.5, 16));
    chassis.add_child(&helmet);
}

fn circle_points(center: Vector2, radius: f32, segments: usize) -> PackedVector2Array {
    let mut pts = Vec::with_capacity(segments);
    for i in 0..segments {
        let a = (i as f32) * (TAU / segments as f32);
        pts.push(center + Vector2::new(a.cos(), a.sin()) * radius);
    }
    PackedVector2Array::from(pts.as_slice())
}
