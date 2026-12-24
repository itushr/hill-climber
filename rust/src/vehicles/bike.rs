use std::f32::consts::TAU;

use godot::classes::{Line2D, Polygon2D, RigidBody2D};
use godot::prelude::*;

use super::{VehicleDisplayStats, VehicleId, VehicleProps};

pub fn props() -> VehicleProps {
    VehicleProps {
        id: VehicleId::Bike,
        name: "BIKE",
        tagline: "Lightweight Motocross RWD",

        chassis_mass: 13.5,
        wheel_mass: 2.4,
        wheel_radius: 22.0,
        rear_wheel_offset: Vector2::new(-42.0, 25.0),
        front_wheel_offset: Vector2::new(44.0, 25.0),
        rear_strut_anchor: Vector2::new(-12.0, 6.0),
        front_strut_anchor: Vector2::new(26.0, -16.0),
        center_of_mass: Vector2::new(-2.0, 5.0),
        head_sensor_offset: Vector2::new(-2.0, -40.0),
        head_sensor_radius: 12.0,
        spawn_clearance_y: 58.0,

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

        air_flip_torque: 2_100_000.0,
        max_air_omega: 8.4,
        air_idle_damp_torque: 210_000.0,
        ground_pitch_assist: 85_000.0,
        angular_damp_ground: 0.90,
        angular_damp_air: 0.06,

        fuel_capacity: 82.0,
        fuel_drain_idle: 1.45,
        fuel_drain_throttle: 3.5,

        stats: VehicleDisplayStats {
            power: 0.88,
            brakes: 0.72,
            agility: 0.95,
        },
        build_chassis_collider,
        build_chassis_visuals,
        wheel_spokes: 6,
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

fn build_chassis_visuals(chassis: &mut Gd<RigidBody2D>) {
    // Engine block & main motocross frame core.
    let mut frame = Polygon2D::new_alloc();
    frame.set_color(Color::BLACK);
    frame.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-22.0, 10.0),
        Vector2::new(-18.0, -6.0),
        Vector2::new(16.0, -12.0),
        Vector2::new(28.0, -6.0),
        Vector2::new(16.0, 12.0),
        Vector2::new(-12.0, 14.0),
    ]));
    chassis.add_child(&frame);

    // Sculpted dirt-bike seat, tank, and kicked-up rear tail fender.
    let mut fairing = Polygon2D::new_alloc();
    fairing.set_color(Color::BLACK);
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
    chassis.add_child(&fairing);

    // High front motocross mudguard & number plate.
    let mut front_fender = Polygon2D::new_alloc();
    front_fender.set_color(Color::BLACK);
    front_fender.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(26.0, -14.0),
        Vector2::new(46.0, -12.0),
        Vector2::new(56.0, -5.0),
        Vector2::new(42.0, -6.0),
        Vector2::new(26.0, -8.0),
    ]));
    chassis.add_child(&front_fender);

    // Exhaust silencer angled up along the tail.
    let mut exhaust = Line2D::new_alloc();
    exhaust.set_default_color(Color::BLACK);
    exhaust.set_width(5.5);
    exhaust.set_points(&PackedVector2Array::from(&[
        Vector2::new(-8.0, 8.0),
        Vector2::new(-44.0, -2.0),
    ]));
    chassis.add_child(&exhaust);

    // Handlebar stem and grips.
    let mut handlebar = Line2D::new_alloc();
    handlebar.set_default_color(Color::BLACK);
    handlebar.set_width(4.5);
    handlebar.set_points(&PackedVector2Array::from(&[
        Vector2::new(25.0, -16.0),
        Vector2::new(20.0, -27.0),
        Vector2::new(14.0, -28.0),
    ]));
    chassis.add_child(&handlebar);

    // Rider lower body & leg reaching footpeg.
    let mut leg = Line2D::new_alloc();
    leg.set_default_color(Color::BLACK);
    leg.set_width(7.5);
    leg.set_points(&PackedVector2Array::from(&[
        Vector2::new(-16.0, -13.0),
        Vector2::new(2.0, -4.0),
        Vector2::new(-5.0, 12.0),
    ]));
    chassis.add_child(&leg);

    // Forward-leaning rider torso.
    let mut torso = Polygon2D::new_alloc();
    torso.set_color(Color::BLACK);
    torso.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-22.0, -13.0),
        Vector2::new(-11.0, -34.0),
        Vector2::new(3.0, -32.0),
        Vector2::new(-7.0, -10.0),
    ]));
    chassis.add_child(&torso);

    // Rider arm gripping handlebars.
    let mut arm = Line2D::new_alloc();
    arm.set_default_color(Color::BLACK);
    arm.set_width(5.5);
    arm.set_points(&PackedVector2Array::from(&[
        Vector2::new(-4.0, -31.0),
        Vector2::new(7.0, -25.0),
        Vector2::new(16.0, -27.0),
    ]));
    chassis.add_child(&arm);

    // Motocross helmet with visor peak.
    let mut helmet = Polygon2D::new_alloc();
    helmet.set_color(Color::BLACK);
    helmet.set_polygon(&circle_points(Vector2::new(-2.0, -41.0), 10.0, 16));
    chassis.add_child(&helmet);

    let mut visor = Polygon2D::new_alloc();
    visor.set_color(Color::BLACK);
    visor.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(3.0, -47.0),
        Vector2::new(14.0, -44.0),
        Vector2::new(5.0, -42.0),
    ]));
    chassis.add_child(&visor);
}

fn circle_points(center: Vector2, radius: f32, segments: usize) -> PackedVector2Array {
    let mut pts = Vec::with_capacity(segments);
    for i in 0..segments {
        let a = (i as f32) * (TAU / segments as f32);
        pts.push(center + Vector2::new(a.cos(), a.sin()) * radius);
    }
    PackedVector2Array::from(pts.as_slice())
}
