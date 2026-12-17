use std::f32::consts::{PI, TAU};

use godot::classes::{
    Area2D, CircleShape2D, CollisionPolygon2D, CollisionShape2D, DampedSpringJoint2D,
    GrooveJoint2D, Line2D, Node2D, PhysicsMaterial, Polygon2D, RigidBody2D,
    rigid_body_2d::CenterOfMassMode,
};
use godot::prelude::*;

const WHEEL_RADIUS: f32 = 24.0;
const WHEEL_OFFSET_X: f32 = 54.0;
const WHEEL_OFFSET_Y: f32 = 26.0;
const SUSPENSION_MOUNT_OFFSET_Y: f32 = 18.0;
const GROOVE_LENGTH: f32 = 42.0;
const SPRING_REST_LENGTH: f32 = 24.0;
const SPRING_STIFFNESS: f32 = 1450.0;
const SPRING_DAMPING: f32 = 28.0;

const CHASSIS_MASS: f32 = 24.0;
const WHEEL_MASS: f32 = 3.5;

const MAX_WHEEL_OMEGA: f32 = 52.0;
const DRIVE_TORQUE: f32 = 340000.0;
const BRAKE_TORQUE: f32 = 260000.0;
const REVERSE_OMEGA_LIMIT: f32 = -22.0;
const ENGINE_BRAKE_TORQUE: f32 = 14000.0;
const AIR_PITCH_TORQUE: f32 = 115000.0;
const GROUND_PITCH_ASSIST: f32 = 30000.0;

#[derive(Default, Clone, Copy)]
pub struct CarInput {
    pub gas: bool,
    pub brake: bool,
}

#[derive(Default, Clone, Copy)]
pub struct CarStepEvents {
    pub crashed_now: bool,
    pub backflips: i32,
    pub frontflips: i32,
    pub air_bonus: f32,
}

pub struct HillCar {
    root: Gd<Node2D>,
    chassis: Gd<RigidBody2D>,
    rear_wheel: Gd<RigidBody2D>,
    front_wheel: Gd<RigidBody2D>,
    head_sensor: Gd<Area2D>,
    rear_strut: Gd<Line2D>,
    front_strut: Gd<Line2D>,
    crashed: bool,
    airborne_time: f32,
    air_rotation_accum: f32,
    prev_chassis_angle: f32,
    pending_flips: i32,
    pending_frontflips: i32,
}

impl HillCar {
    pub fn spawn(parent: &mut Node2D, spawn_pos: Vector2) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name("BlackHillCar");
        root.set_z_index(2);
        parent.add_child(&root);

        let mut tire_material = PhysicsMaterial::new_gd();
        tire_material.set_friction(1.9);
        tire_material.set_bounce(0.03);

        let mut chassis_material = PhysicsMaterial::new_gd();
        chassis_material.set_friction(0.45);
        chassis_material.set_bounce(0.05);

        // --- Chassis ---
        let mut chassis = RigidBody2D::new_alloc();
        chassis.set_name("Chassis");
        chassis.set_position(spawn_pos);
        chassis.set_mass(CHASSIS_MASS);
        chassis.set_angular_damp(1.35);
        chassis.set_linear_damp(0.04);
        chassis.set_center_of_mass_mode(CenterOfMassMode::CUSTOM);
        chassis.set_center_of_mass(Vector2::new(-3.0, 10.0));
        chassis.set_physics_material_override(&chassis_material);
        // Layer 2 = car, Mask 1 = terrain only (wheels never collide with chassis)
        chassis.set_collision_layer(2);
        chassis.set_collision_mask(1);

        let hull_points = PackedVector2Array::from(&[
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
        ]);

        let mut chassis_collider = CollisionPolygon2D::new_alloc();
        chassis_collider.set_polygon(&hull_points);
        chassis.add_child(&chassis_collider);

        Self::build_chassis_visuals(&mut chassis);

        // --- Driver head / roll-cage crash sensor ---
        let mut head_sensor = Area2D::new_alloc();
        head_sensor.set_name("HeadCrashSensor");
        head_sensor.set_position(Vector2::new(-5.0, -34.0));
        head_sensor.set_collision_layer(4);
        head_sensor.set_collision_mask(1);

        let mut head_shape = CircleShape2D::new_gd();
        head_shape.set_radius(13.0);
        let mut head_collider = CollisionShape2D::new_alloc();
        head_collider.set_shape(&head_shape);
        head_sensor.add_child(&head_collider);
        chassis.add_child(&head_sensor);

        root.add_child(&chassis);

        // --- Wheels ---
        let rear_pos = spawn_pos + Vector2::new(-WHEEL_OFFSET_X, WHEEL_OFFSET_Y);
        let front_pos = spawn_pos + Vector2::new(WHEEL_OFFSET_X, WHEEL_OFFSET_Y);

        let rear_wheel = Self::create_wheel("RearWheel", rear_pos, &tire_material);
        let front_wheel = Self::create_wheel("FrontWheel", front_pos, &tire_material);

        root.add_child(&rear_wheel);
        root.add_child(&front_wheel);

        // --- Suspension joints ---
        Self::attach_suspension(&mut root, &chassis, &rear_wheel, -WHEEL_OFFSET_X);
        Self::attach_suspension(&mut root, &chassis, &front_wheel, WHEEL_OFFSET_X);

        // --- Dynamic black suspension struts ---
        let rear_strut = Self::create_strut("RearStrut", &mut root);
        let front_strut = Self::create_strut("FrontStrut", &mut root);

        let mut car = Self {
            root,
            chassis,
            rear_wheel,
            front_wheel,
            head_sensor,
            rear_strut,
            front_strut,
            crashed: false,
            airborne_time: 0.0,
            air_rotation_accum: 0.0,
            prev_chassis_angle: 0.0,
            pending_flips: 0,
            pending_frontflips: 0,
        };
        car.update_strut_visuals();
        car
    }

    pub fn despawn(mut self) {
        self.root.queue_free();
    }

    pub fn chassis_position(&self) -> Vector2 {
        self.chassis.get_global_position()
    }

    pub fn linear_velocity(&self) -> Vector2 {
        self.chassis.get_linear_velocity()
    }

    pub fn speed_kmh(&self) -> f32 {
        // 50 px ≈ 1 meter -> px/s * (3.6 / 50.0) = km/h
        self.chassis.get_linear_velocity().x.abs() * (3.6 / 50.0)
    }

    pub fn is_airborne(&self) -> bool {
        self.rear_wheel.get_contact_count() == 0 && self.front_wheel.get_contact_count() == 0
    }

    pub fn physics_step(&mut self, delta: f32, input: CarInput, has_fuel: bool) -> CarStepEvents {
        self.update_strut_visuals();

        let mut events = CarStepEvents::default();

        if !self.crashed && self.head_sensor.has_overlapping_bodies() {
            self.crashed = true;
            events.crashed_now = true;
        }

        let rear_grounded = self.rear_wheel.get_contact_count() > 0;
        let front_grounded = self.front_wheel.get_contact_count() > 0;
        let airborne = !rear_grounded && !front_grounded;

        // Track air time and full 360-degree flips.
        let angle = self.chassis.get_rotation();
        let angle_delta = wrap_angle_delta(angle - self.prev_chassis_angle);
        self.prev_chassis_angle = angle;

        if airborne && !self.crashed {
            self.airborne_time += delta;
            self.air_rotation_accum += angle_delta;

            while self.air_rotation_accum <= -TAU * 0.88 {
                self.air_rotation_accum += TAU;
                self.pending_flips += 1;
            }
            while self.air_rotation_accum >= TAU * 0.88 {
                self.air_rotation_accum -= TAU;
                self.pending_frontflips += 1;
            }
        } else {
            if !self.crashed {
                if self.pending_flips > 0 {
                    events.backflips = self.pending_flips;
                }
                if self.pending_frontflips > 0 {
                    events.frontflips = self.pending_frontflips;
                }
                if self.airborne_time >= 0.75 {
                    events.air_bonus = self.airborne_time;
                }
            }
            self.airborne_time = 0.0;
            self.air_rotation_accum = 0.0;
            self.pending_flips = 0;
            self.pending_frontflips = 0;
        }

        if self.crashed {
            // Apply rolling resistance after crash so car settles naturally.
            self.apply_engine_braking();
            return events;
        }

        let can_drive = has_fuel;

        if input.gas && can_drive {
            self.apply_drive_torque(0.56, 0.44);
            if airborne {
                // Nose UP (counter-clockwise) in air, signature Hill Climb Racing feel.
                self.chassis.apply_torque(-AIR_PITCH_TORQUE);
            } else if rear_grounded {
                // Subtle wheelie reaction torque when powering on the rear axle.
                self.chassis.apply_torque(-GROUND_PITCH_ASSIST);
            }
        } else if input.brake {
            self.apply_brake_or_reverse(can_drive);
            if airborne {
                // Nose DOWN (clockwise) in air.
                self.chassis.apply_torque(AIR_PITCH_TORQUE);
            } else {
                self.chassis.apply_torque(GROUND_PITCH_ASSIST * 0.6);
            }
        } else {
            self.apply_engine_braking();
        }

        events
    }

    fn apply_drive_torque(&mut self, rear_bias: f32, front_bias: f32) {
        let rear_omega = self.rear_wheel.get_angular_velocity();
        let front_omega = self.front_wheel.get_angular_velocity();

        let rear_factor = (1.0 - (rear_omega / MAX_WHEEL_OMEGA).clamp(0.0, 1.0)).powf(0.6);
        let front_factor = (1.0 - (front_omega / MAX_WHEEL_OMEGA).clamp(0.0, 1.0)).powf(0.6);

        self.rear_wheel
            .apply_torque(DRIVE_TORQUE * rear_bias * rear_factor);
        self.front_wheel
            .apply_torque(DRIVE_TORQUE * front_bias * front_factor);
    }

    fn apply_brake_or_reverse(&mut self, can_reverse: bool) {
        let avg_omega =
            0.5 * (self.rear_wheel.get_angular_velocity() + self.front_wheel.get_angular_velocity());

        if avg_omega > 1.5 {
            // Active braking when rolling forward.
            self.rear_wheel.apply_torque(-BRAKE_TORQUE);
            self.front_wheel.apply_torque(-BRAKE_TORQUE);
        } else if can_reverse {
            // Reverse drive capped to realistic reverse speed.
            let rev_factor = (1.0 - (avg_omega / REVERSE_OMEGA_LIMIT).clamp(0.0, 1.0)).powf(0.7);
            self.rear_wheel
                .apply_torque(-DRIVE_TORQUE * 0.45 * rev_factor);
            self.front_wheel
                .apply_torque(-DRIVE_TORQUE * 0.45 * rev_factor);
        }
    }

    fn apply_engine_braking(&mut self) {
        let rw = self.rear_wheel.get_angular_velocity();
        let fw = self.front_wheel.get_angular_velocity();
        if rw.abs() > 0.2 {
            self.rear_wheel
                .apply_torque(-rw.signum() * ENGINE_BRAKE_TORQUE.min(rw.abs() * 900.0));
        }
        if fw.abs() > 0.2 {
            self.front_wheel
                .apply_torque(-fw.signum() * ENGINE_BRAKE_TORQUE.min(fw.abs() * 900.0));
        }
    }

    fn update_strut_visuals(&mut self) {
        let xf = self.chassis.get_global_transform();
        let rear_top = xf * Vector2::new(-WHEEL_OFFSET_X, 6.0);
        let front_top = xf * Vector2::new(WHEEL_OFFSET_X, 6.0);
        let rear_bot = self.rear_wheel.get_global_position();
        let front_bot = self.front_wheel.get_global_position();

        self.rear_strut
            .set_points(&PackedVector2Array::from(&[rear_top, rear_bot]));
        self.front_strut
            .set_points(&PackedVector2Array::from(&[front_top, front_bot]));
    }

    fn build_chassis_visuals(chassis: &mut Gd<RigidBody2D>) {
        // Main pure-black buggy body silhouette.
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

        // Open roll-cage bars (sky shows through cockpit behind the driver!).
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

        // Rear spoiler / roof brace.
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

        // Driver helmet silhouette (pure black circle).
        let mut helmet = Polygon2D::new_alloc();
        helmet.set_color(Color::BLACK);
        helmet.set_polygon(&circle_points(Vector2::new(-4.0, -31.0), 10.5, 16));
        chassis.add_child(&helmet);
    }

    fn create_wheel(
        name: &str,
        pos: Vector2,
        material: &Gd<PhysicsMaterial>,
    ) -> Gd<RigidBody2D> {
        let mut wheel = RigidBody2D::new_alloc();
        wheel.set_name(name);
        wheel.set_position(pos);
        wheel.set_mass(WHEEL_MASS);
        wheel.set_angular_damp(0.35);
        wheel.set_linear_damp(0.02);
        wheel.set_contact_monitor(true);
        wheel.set_max_contacts_reported(4);
        wheel.set_physics_material_override(material);
        // Layer 2 = car, Mask 1 = terrain only
        wheel.set_collision_layer(2);
        wheel.set_collision_mask(1);

        let mut shape = CircleShape2D::new_gd();
        shape.set_radius(WHEEL_RADIUS);
        let mut collider = CollisionShape2D::new_alloc();
        collider.set_shape(&shape);
        wheel.add_child(&collider);

        // Pure-black tire ring with open sky cutouts between 5 spokes so spin is clearly visible.
        let mut tire_ring = Line2D::new_alloc();
        tire_ring.set_default_color(Color::BLACK);
        tire_ring.set_width(8.5);
        tire_ring.set_closed(true);
        tire_ring.set_points(&circle_points(Vector2::ZERO, WHEEL_RADIUS - 4.25, 24));
        wheel.add_child(&tire_ring);

        let mut hub = Polygon2D::new_alloc();
        hub.set_color(Color::BLACK);
        hub.set_polygon(&circle_points(Vector2::ZERO, 6.5, 12));
        wheel.add_child(&hub);

        for i in 0..5 {
            let theta = (i as f32) * (TAU / 5.0);
            let outer = Vector2::new(theta.cos(), theta.sin()) * (WHEEL_RADIUS - 6.0);
            let mut spoke = Line2D::new_alloc();
            spoke.set_default_color(Color::BLACK);
            spoke.set_width(3.6);
            spoke.set_points(&PackedVector2Array::from(&[Vector2::ZERO, outer]));
            wheel.add_child(&spoke);
        }

        wheel
    }

    fn attach_suspension(
        root: &mut Gd<Node2D>,
        chassis: &Gd<RigidBody2D>,
        wheel: &Gd<RigidBody2D>,
        offset_x: f32,
    ) {
        let mount_pos = chassis.get_position()
            + Vector2::new(offset_x, WHEEL_OFFSET_Y - SUSPENSION_MOUNT_OFFSET_Y);

        let mut groove = GrooveJoint2D::new_alloc();
        groove.set_name(&format!("{}_Groove", wheel.get_name()));
        groove.set_position(mount_pos);
        groove.set_length(GROOVE_LENGTH);
        groove.set_initial_offset(SUSPENSION_MOUNT_OFFSET_Y);
        groove.set_node_a(&chassis.get_path());
        groove.set_node_b(&wheel.get_path());
        groove.set_exclude_nodes_from_collision(true);
        groove.set_bias(0.85);
        root.add_child(&groove);

        let mut spring = DampedSpringJoint2D::new_alloc();
        spring.set_name(&format!("{}_Spring", wheel.get_name()));
        spring.set_position(mount_pos);
        spring.set_length(SUSPENSION_MOUNT_OFFSET_Y);
        spring.set_rest_length(SPRING_REST_LENGTH);
        spring.set_stiffness(SPRING_STIFFNESS);
        spring.set_damping(SPRING_DAMPING);
        spring.set_node_a(&chassis.get_path());
        spring.set_node_b(&wheel.get_path());
        spring.set_exclude_nodes_from_collision(true);
        root.add_child(&spring);
    }

    fn create_strut(name: &str, root: &mut Gd<Node2D>) -> Gd<Line2D> {
        let mut strut = Line2D::new_alloc();
        strut.set_name(name);
        strut.set_default_color(Color::BLACK);
        strut.set_width(5.0);
        strut.set_z_index(-1);
        root.add_child(&strut);
        strut
    }
}

fn circle_points(center: Vector2, radius: f32, segments: usize) -> PackedVector2Array {
    let mut pts = Vec::with_capacity(segments);
    for i in 0..segments {
        let a = (i as f32) * (TAU / segments as f32);
        pts.push(center + Vector2::new(a.cos(), a.sin()) * radius);
    }
    PackedVector2Array::from(pts.as_slice())
}

fn wrap_angle_delta(mut delta: f32) -> f32 {
    while delta > PI {
        delta -= TAU;
    }
    while delta < -PI {
        delta += TAU;
    }
    delta
}
