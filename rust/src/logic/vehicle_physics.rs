use std::f32::consts::{PI, TAU};

use godot::classes::{
    Area2D, CircleShape2D, CollisionPolygon2D, CollisionShape2D, DampedSpringJoint2D,
    GrooveJoint2D, Line2D, Node2D, PhysicsMaterial, Polygon2D, RigidBody2D,
    rigid_body_2d::CenterOfMassMode,
};
use godot::prelude::*;

use crate::logic::input_handler::DriveInput;
use crate::vehicles::VehicleProps;

#[derive(Default, Clone, Copy)]
pub struct VehicleStepEvents {
    pub crashed_now: bool,
    pub backflips: i32,
    pub frontflips: i32,
}

pub struct ActiveVehicle {
    root: Gd<Node2D>,
    chassis: Gd<RigidBody2D>,
    rear_wheel: Gd<RigidBody2D>,
    front_wheel: Gd<RigidBody2D>,
    head_sensor: Gd<Area2D>,
    rear_strut: Gd<Line2D>,
    front_strut: Gd<Line2D>,
    props: VehicleProps,
    crashed: bool,
    air_rotation_accum: f32,
    prev_chassis_angle: f32,
    pending_backflips: i32,
    pending_frontflips: i32,
    total_backflips: i32,
    total_frontflips: i32,
}

impl ActiveVehicle {
    pub fn spawn(
        parent: &mut Node2D,
        spawn_pos: Vector2,
        props: VehicleProps,
        gravity_scale: f32,
    ) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_name(&format!("Vehicle_{}", props.name));
        root.set_z_index(2);
        parent.add_child(&root);

        let mut tire_material = PhysicsMaterial::new_gd();
        tire_material.set_friction(props.tire_friction);
        tire_material.set_bounce(props.tire_bounce);

        let mut chassis_material = PhysicsMaterial::new_gd();
        chassis_material.set_friction(0.45);
        chassis_material.set_bounce(0.05);

        // --- Chassis ---
        let mut chassis = RigidBody2D::new_alloc();
        chassis.set_name("Chassis");
        chassis.set_position(spawn_pos);
        chassis.set_mass(props.chassis_mass);
        chassis.set_gravity_scale(gravity_scale);
        chassis.set_angular_damp(props.angular_damp_ground);
        chassis.set_linear_damp(0.04);
        chassis.set_center_of_mass_mode(CenterOfMassMode::CUSTOM);
        chassis.set_center_of_mass(props.center_of_mass);
        chassis.set_physics_material_override(&chassis_material);
        // Layer 2 = vehicle, Mask 1 = terrain only
        chassis.set_collision_layer(2);
        chassis.set_collision_mask(1);

        let mut chassis_collider = CollisionPolygon2D::new_alloc();
        chassis_collider.set_polygon(&(props.build_chassis_collider)());
        chassis.add_child(&chassis_collider);

        (props.build_chassis_visuals)(&mut chassis);

        // --- Driver head crash sensor ---
        let mut head_sensor = Area2D::new_alloc();
        head_sensor.set_name("HeadCrashSensor");
        head_sensor.set_position(props.head_sensor_offset);
        head_sensor.set_collision_layer(4);
        head_sensor.set_collision_mask(1);

        let mut head_shape = CircleShape2D::new_gd();
        head_shape.set_radius(props.head_sensor_radius);
        let mut head_collider = CollisionShape2D::new_alloc();
        head_collider.set_shape(&head_shape);
        head_sensor.add_child(&head_collider);
        chassis.add_child(&head_sensor);

        root.add_child(&chassis);

        // --- Wheels ---
        let rear_pos = spawn_pos + props.rear_wheel_offset;
        let front_pos = spawn_pos + props.front_wheel_offset;

        let rear_wheel =
            Self::create_wheel("RearWheel", rear_pos, &tire_material, &props, gravity_scale);
        let front_wheel = Self::create_wheel(
            "FrontWheel",
            front_pos,
            &tire_material,
            &props,
            gravity_scale,
        );

        root.add_child(&rear_wheel);
        root.add_child(&front_wheel);

        // --- Suspension joints ---
        Self::attach_suspension(
            &mut root,
            &chassis,
            &rear_wheel,
            props.rear_wheel_offset,
            &props,
        );
        Self::attach_suspension(
            &mut root,
            &chassis,
            &front_wheel,
            props.front_wheel_offset,
            &props,
        );

        // --- Dynamic black suspension struts ---
        let rear_strut = Self::create_strut("RearStrut", &mut root);
        let front_strut = Self::create_strut("FrontStrut", &mut root);

        let mut vehicle = Self {
            root,
            chassis,
            rear_wheel,
            front_wheel,
            head_sensor,
            rear_strut,
            front_strut,
            props,
            crashed: false,
            air_rotation_accum: 0.0,
            prev_chassis_angle: 0.0,
            pending_backflips: 0,
            pending_frontflips: 0,
            total_backflips: 0,
            total_frontflips: 0,
        };
        vehicle.update_strut_visuals();
        vehicle
    }

    pub fn despawn(mut self) {
        self.root.queue_free();
    }

    pub fn props(&self) -> VehicleProps {
        self.props
    }

    pub fn chassis_position(&self) -> Vector2 {
        self.chassis.get_global_position()
    }

    pub fn chassis_rotation(&self) -> f32 {
        self.chassis.get_rotation()
    }

    pub fn linear_velocity(&self) -> Vector2 {
        self.chassis.get_linear_velocity()
    }

    pub fn total_flips(&self) -> i32 {
        self.total_backflips + self.total_frontflips
    }

    pub fn is_airborne(&self) -> bool {
        self.rear_wheel.get_contact_count() == 0 && self.front_wheel.get_contact_count() == 0
    }

    /// Launches the vehicle upward (useful for jump physics verification).
    pub fn apply_vertical_launch(&mut self, vy: f32) {
        let mut vel = self.chassis.get_linear_velocity();
        vel.y = vy;
        self.chassis.set_linear_velocity(vel);
        self.rear_wheel.set_linear_velocity(vel);
        self.front_wheel.set_linear_velocity(vel);
    }

    /// Idle physics update used on the Home Screen showcase (holds vehicle parked cleanly).
    pub fn idle_step(&mut self) {
        self.update_strut_visuals();
        self.apply_engine_braking();
    }

    pub fn physics_step(&mut self, input: DriveInput, has_fuel: bool) -> VehicleStepEvents {
        self.update_strut_visuals();

        let mut events = VehicleStepEvents::default();

        if !self.crashed && self.head_sensor.has_overlapping_bodies() {
            self.crashed = true;
            events.crashed_now = true;
        }

        let rear_grounded = self.rear_wheel.get_contact_count() > 0;
        let front_grounded = self.front_wheel.get_contact_count() > 0;
        let airborne = !rear_grounded && !front_grounded;

        // Dynamically switch chassis angular damping so air flips rotate smoothly & landings stay planted.
        let target_damp = if airborne {
            self.props.angular_damp_air
        } else {
            self.props.angular_damp_ground
        };
        if (self.chassis.get_angular_damp() - target_damp).abs() > 0.01 {
            self.chassis.set_angular_damp(target_damp);
        }

        // Track full 360-degree air flips.
        let angle = self.chassis.get_rotation();
        let angle_delta = wrap_angle_delta(angle - self.prev_chassis_angle);
        self.prev_chassis_angle = angle;

        if airborne && !self.crashed {
            self.air_rotation_accum += angle_delta;

            while self.air_rotation_accum <= -TAU * 0.85 {
                self.air_rotation_accum += TAU;
                self.pending_backflips += 1;
                self.total_backflips += 1;
            }
            while self.air_rotation_accum >= TAU * 0.85 {
                self.air_rotation_accum -= TAU;
                self.pending_frontflips += 1;
                self.total_frontflips += 1;
            }
        } else {
            if !self.crashed {
                events.backflips = self.pending_backflips;
                events.frontflips = self.pending_frontflips;
            }
            self.air_rotation_accum = 0.0;
            self.pending_backflips = 0;
            self.pending_frontflips = 0;
        }

        if self.crashed {
            self.apply_engine_braking();
            return events;
        }

        if airborne {
            self.apply_air_flip_control(input, has_fuel);
            return events;
        }

        // Grounded driving & braking
        if input.gas && has_fuel {
            self.apply_drive_torque();
            if rear_grounded {
                self.chassis.apply_torque(-self.props.ground_pitch_assist);
            }
        } else if input.brake {
            self.apply_brake_or_reverse(has_fuel);
            self.chassis
                .apply_torque(self.props.ground_pitch_assist * 0.65);
        } else {
            self.apply_engine_braking();
        }

        events
    }

    fn apply_air_flip_control(&mut self, input: DriveInput, has_fuel: bool) {
        let omega = self.chassis.get_angular_velocity();
        let angle = self.chassis.get_rotation();
        // Local roof-up unit vector in world space.
        let roof_up = Vector2::new(angle.sin(), -angle.cos());
        let wheelbase = (self.props.front_wheel_offset.x - self.props.rear_wheel_offset.x).abs().max(40.0);
        // Pure force couple on wheels matching the chassis torque (net linear force = 0).
        let wheel_couple_force = (self.props.air_flip_torque * 0.35) / wheelbase;

        if input.gas {
            if has_fuel {
                self.apply_drive_torque();
            }
            // Nose UP (counter-clockwise backflip) when pressing gas in air.
            if omega > -self.props.max_air_omega {
                self.chassis.apply_torque(-self.props.air_flip_torque);
                self.front_wheel.apply_central_force(roof_up * wheel_couple_force);
                self.rear_wheel.apply_central_force(-roof_up * wheel_couple_force);
            }
        } else if input.brake {
            self.apply_brake_or_reverse(false);
            // Nose DOWN (clockwise frontflip) when pressing brake in air.
            if omega < self.props.max_air_omega {
                self.chassis.apply_torque(self.props.air_flip_torque);
                self.front_wheel.apply_central_force(-roof_up * wheel_couple_force);
                self.rear_wheel.apply_central_force(roof_up * wheel_couple_force);
            }
        } else {
            // Light pitch stabilization when pedals are released in air for crisp landings.
            self.chassis
                .apply_torque(-omega * self.props.air_idle_damp_torque);
        }
    }

    fn apply_drive_torque(&mut self) {
        let rear_omega = self.rear_wheel.get_angular_velocity();
        let front_omega = self.front_wheel.get_angular_velocity();

        let rear_factor = (1.0 - (rear_omega / self.props.max_wheel_omega).clamp(0.0, 1.0)).powf(0.6);
        let front_factor =
            (1.0 - (front_omega / self.props.max_wheel_omega).clamp(0.0, 1.0)).powf(0.6);

        self.rear_wheel
            .apply_torque(self.props.drive_torque * self.props.rear_drive_bias * rear_factor);
        self.front_wheel
            .apply_torque(self.props.drive_torque * self.props.front_drive_bias * front_factor);
    }

    fn apply_brake_or_reverse(&mut self, can_reverse: bool) {
        let avg_omega =
            0.5 * (self.rear_wheel.get_angular_velocity() + self.front_wheel.get_angular_velocity());

        if avg_omega > 1.5 {
            self.rear_wheel.apply_torque(-self.props.brake_torque);
            self.front_wheel.apply_torque(-self.props.brake_torque);
        } else if can_reverse {
            let rev_factor =
                (1.0 - (avg_omega / self.props.reverse_omega_limit).clamp(0.0, 1.0)).powf(0.7);
            let rev_torque = self.props.drive_torque * self.props.reverse_power_ratio * rev_factor;
            self.rear_wheel
                .apply_torque(-rev_torque * self.props.rear_drive_bias);
            self.front_wheel
                .apply_torque(-rev_torque * self.props.front_drive_bias);
        }
    }

    fn apply_engine_braking(&mut self) {
        let rw = self.rear_wheel.get_angular_velocity();
        let fw = self.front_wheel.get_angular_velocity();
        if rw.abs() > 0.2 {
            self.rear_wheel
                .apply_torque(-rw.signum() * self.props.engine_brake_torque.min(rw.abs() * 900.0));
        }
        if fw.abs() > 0.2 {
            self.front_wheel
                .apply_torque(-fw.signum() * self.props.engine_brake_torque.min(fw.abs() * 900.0));
        }
    }

    fn update_strut_visuals(&mut self) {
        let xf = self.chassis.get_global_transform();
        let rear_top = xf * self.props.rear_strut_anchor;
        let front_top = xf * self.props.front_strut_anchor;
        let rear_bot = self.rear_wheel.get_global_position();
        let front_bot = self.front_wheel.get_global_position();

        self.rear_strut
            .set_points(&PackedVector2Array::from(&[rear_top, rear_bot]));
        self.front_strut
            .set_points(&PackedVector2Array::from(&[front_top, front_bot]));
    }

    fn create_wheel(
        name: &str,
        pos: Vector2,
        material: &Gd<PhysicsMaterial>,
        props: &VehicleProps,
        gravity_scale: f32,
    ) -> Gd<RigidBody2D> {
        let mut wheel = RigidBody2D::new_alloc();
        wheel.set_name(name);
        wheel.set_position(pos);
        wheel.set_mass(props.wheel_mass);
        wheel.set_gravity_scale(gravity_scale);
        wheel.set_angular_damp(0.35);
        wheel.set_linear_damp(0.02);
        wheel.set_contact_monitor(true);
        wheel.set_max_contacts_reported(4);
        wheel.set_physics_material_override(material);
        wheel.set_collision_layer(2);
        wheel.set_collision_mask(1);

        let mut shape = CircleShape2D::new_gd();
        shape.set_radius(props.wheel_radius);
        let mut collider = CollisionShape2D::new_alloc();
        collider.set_shape(&shape);
        wheel.add_child(&collider);

        let mut tire_ring = Line2D::new_alloc();
        tire_ring.set_default_color(Color::BLACK);
        tire_ring.set_width(7.8);
        tire_ring.set_closed(true);
        tire_ring.set_points(&circle_points(
            Vector2::ZERO,
            props.wheel_radius - 3.9,
            24,
        ));
        wheel.add_child(&tire_ring);

        let mut hub = Polygon2D::new_alloc();
        hub.set_color(Color::BLACK);
        hub.set_polygon(&circle_points(Vector2::ZERO, 6.0, 12));
        wheel.add_child(&hub);

        let spokes = props.wheel_spokes.max(3);
        for i in 0..spokes {
            let theta = (i as f32) * (TAU / spokes as f32);
            let outer = Vector2::new(theta.cos(), theta.sin()) * (props.wheel_radius - 5.5);
            let mut spoke = Line2D::new_alloc();
            spoke.set_default_color(Color::BLACK);
            spoke.set_width(3.4);
            spoke.set_points(&PackedVector2Array::from(&[Vector2::ZERO, outer]));
            wheel.add_child(&spoke);
        }

        wheel
    }

    fn attach_suspension(
        root: &mut Gd<Node2D>,
        chassis: &Gd<RigidBody2D>,
        wheel: &Gd<RigidBody2D>,
        wheel_offset: Vector2,
        props: &VehicleProps,
    ) {
        let mount_pos = chassis.get_position()
            + Vector2::new(wheel_offset.x, wheel_offset.y - props.suspension_mount_y);

        let mut groove = GrooveJoint2D::new_alloc();
        groove.set_name(&format!("{}_Groove", wheel.get_name()));
        groove.set_position(mount_pos);
        groove.set_length(props.suspension_travel);
        groove.set_initial_offset(props.suspension_mount_y);
        groove.set_node_a(&chassis.get_path());
        groove.set_node_b(&wheel.get_path());
        groove.set_exclude_nodes_from_collision(true);
        groove.set_bias(0.85);
        root.add_child(&groove);

        let mut spring = DampedSpringJoint2D::new_alloc();
        spring.set_name(&format!("{}_Spring", wheel.get_name()));
        spring.set_position(mount_pos);
        spring.set_length(props.suspension_mount_y);
        spring.set_rest_length(props.spring_rest_length);
        spring.set_stiffness(props.spring_stiffness);
        spring.set_damping(props.spring_damping);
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
