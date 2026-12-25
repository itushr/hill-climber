use std::f32::consts::{PI, TAU};

use godot::classes::{
    Area2D, CapsuleShape2D, CircleShape2D, CollisionPolygon2D, CollisionShape2D,
    DampedSpringJoint2D, GrooveJoint2D, Line2D, Node2D, PhysicsMaterial, PinJoint2D, RigidBody2D,
    rigid_body_2d::CenterOfMassMode,
};
use godot::prelude::*;

use crate::logic::input_handler::DriveInput;
use crate::vehicles::{
    VehicleConfig, VehicleDrawing, VehicleMode, VehiclePhysics, build_attached_driver_node,
    draw_tail_rotor_visual, draw_wheel_visual,
};

/// Time (seconds) to smoothly ramp air-pitch authority in after leaving the ground
/// so micro-bumps never cause sudden snapping.
const AIR_RAMP_SECONDS: f32 = 0.14;

#[derive(Default, Clone, Copy)]
pub struct VehicleStepEvents {
    pub crashed_now: bool,
    pub flips_completed_now: i32,
    pub landed_now: bool,
}

struct WheeledRig {
    rear_wheel: Gd<RigidBody2D>,
    front_wheel: Gd<RigidBody2D>,
    rear_strut: Gd<Line2D>,
    front_strut: Gd<Line2D>,
}

struct RotorRig {
    main_blade: Gd<Line2D>,
    tail_rotor: Gd<Node2D>,
    rotor_phase: f32,
    rotor_spin_rate: f32,
}

enum RigKind {
    Wheeled(WheeledRig),
    Rotor(RotorRig),
}

pub struct ActiveVehicle {
    root: Gd<Node2D>,
    chassis: Gd<RigidBody2D>,
    rig: RigKind,
    head_sensor: Gd<Area2D>,
    attached_driver: Gd<Node2D>,
    detached_torso: Option<Gd<RigidBody2D>>,
    physics: VehiclePhysics,
    drawing: VehicleDrawing,
    gravity_scale: f32,
    crashed: bool,
    was_airborne: bool,
    airborne_time: f32,
    air_rotation_accum: f32,
    prev_chassis_angle: f32,
    total_backflips: i32,
    total_frontflips: i32,
}

impl ActiveVehicle {
    pub fn spawn(
        parent: &mut Node2D,
        spawn_pos: Vector2,
        config: VehicleConfig,
        gravity_scale: f32,
    ) -> Self {
        let phys = config.physics;
        let draw = config.drawing;

        let mut root = Node2D::new_alloc();
        root.set_name(&format!("Vehicle_{:?}", config.id));
        root.set_z_index(2);
        parent.add_child(&root);

        let mut chassis_material = PhysicsMaterial::new_gd();
        chassis_material.set_friction(if phys.mode == VehicleMode::Rotorcraft {
            0.70
        } else {
            0.45
        });
        chassis_material.set_bounce(0.03);

        // --- Chassis / Fuselage ---
        let mut chassis = RigidBody2D::new_alloc();
        chassis.set_name("Chassis");
        chassis.set_position(spawn_pos);
        chassis.set_mass(phys.chassis_mass);
        chassis.set_gravity_scale(gravity_scale);
        chassis.set_angular_damp(if phys.mode == VehicleMode::Rotorcraft {
            2.2
        } else {
            phys.angular_damp_ground
        });
        chassis.set_linear_damp(if phys.mode == VehicleMode::Rotorcraft {
            phys.rotor_linear_damp
        } else {
            0.04
        });
        chassis.set_center_of_mass_mode(CenterOfMassMode::CUSTOM);
        chassis.set_center_of_mass(phys.center_of_mass);
        chassis.set_physics_material_override(&chassis_material);
        chassis.set_collision_layer(2);
        chassis.set_collision_mask(1);
        if phys.mode == VehicleMode::Rotorcraft {
            chassis.set_contact_monitor(true);
            chassis.set_max_contacts_reported(4);
        }

        let mut chassis_collider = CollisionPolygon2D::new_alloc();
        chassis_collider.set_polygon(&(phys.build_chassis_collider)());
        chassis.add_child(&chassis_collider);

        let mut chassis_visuals = Node2D::new_alloc();
        chassis_visuals.set_name("ChassisVisuals");
        (draw.build_chassis_visuals)(&mut chassis_visuals, draw.color);
        chassis.add_child(&chassis_visuals);

        let attached_driver = build_attached_driver_node(&config);
        chassis.add_child(&attached_driver);

        // --- Driver head / rotor crash sensor ---
        let mut head_sensor = Area2D::new_alloc();
        head_sensor.set_name("HeadCrashSensor");
        head_sensor.set_position(phys.head_sensor_offset);
        head_sensor.set_collision_layer(4);
        head_sensor.set_collision_mask(1);

        let mut head_shape = CircleShape2D::new_gd();
        head_shape.set_radius(phys.head_sensor_radius);
        let mut head_collider = CollisionShape2D::new_alloc();
        head_collider.set_shape(&head_shape);
        head_sensor.add_child(&head_collider);
        chassis.add_child(&head_sensor);

        let rig = match phys.mode {
            VehicleMode::Wheeled => {
                root.add_child(&chassis);

                let mut tire_material = PhysicsMaterial::new_gd();
                tire_material.set_friction(phys.tire_friction);
                tire_material.set_bounce(phys.tire_bounce);

                let rear_pos = spawn_pos + phys.rear_wheel_offset;
                let front_pos = spawn_pos + phys.front_wheel_offset;

                let rear_wheel = Self::create_wheel(
                    "RearWheel",
                    rear_pos,
                    &tire_material,
                    &phys,
                    &draw,
                    gravity_scale,
                );
                let front_wheel = Self::create_wheel(
                    "FrontWheel",
                    front_pos,
                    &tire_material,
                    &phys,
                    &draw,
                    gravity_scale,
                );

                root.add_child(&rear_wheel);
                root.add_child(&front_wheel);

                Self::attach_suspension(
                    &mut root,
                    &chassis,
                    &rear_wheel,
                    phys.rear_wheel_offset,
                    &phys,
                );
                Self::attach_suspension(
                    &mut root,
                    &chassis,
                    &front_wheel,
                    phys.front_wheel_offset,
                    &phys,
                );

                let rear_strut = Self::create_strut("RearStrut", &mut root, &draw);
                let front_strut = Self::create_strut("FrontStrut", &mut root, &draw);

                RigKind::Wheeled(WheeledRig {
                    rear_wheel,
                    front_wheel,
                    rear_strut,
                    front_strut,
                })
            }
            VehicleMode::Rotorcraft => {
                // Main spinning horizontal rotor blade attached to fuselage mast.
                let mut main_blade = Line2D::new_alloc();
                main_blade.set_name("MainRotorBlade");
                main_blade.set_default_color(draw.color);
                main_blade.set_width(4.5);
                let anchor = draw.main_rotor_anchor;
                main_blade.set_points(&PackedVector2Array::from(&[
                    anchor + Vector2::new(-draw.main_rotor_span, 0.0),
                    anchor + Vector2::new(draw.main_rotor_span, 0.0),
                ]));
                chassis.add_child(&main_blade);

                // Tail rotor attached to tail boom tip.
                let mut tail_rotor = Node2D::new_alloc();
                tail_rotor.set_name("TailRotor");
                tail_rotor.set_position(draw.tail_rotor_anchor);
                draw_tail_rotor_visual(&mut tail_rotor, draw.tail_rotor_radius, draw.color);
                chassis.add_child(&tail_rotor);

                root.add_child(&chassis);

                RigKind::Rotor(RotorRig {
                    main_blade,
                    tail_rotor,
                    rotor_phase: 0.0,
                    rotor_spin_rate: 12.0,
                })
            }
        };

        let mut vehicle = Self {
            root,
            chassis,
            rig,
            head_sensor,
            attached_driver,
            detached_torso: None,
            physics: phys,
            drawing: draw,
            gravity_scale,
            crashed: false,
            was_airborne: false,
            airborne_time: 0.0,
            air_rotation_accum: 0.0,
            prev_chassis_angle: 0.0,
            total_backflips: 0,
            total_frontflips: 0,
        };
        vehicle.update_rig_visuals(0.0, false);
        vehicle
    }

    pub fn despawn(mut self) {
        self.root.queue_free();
    }

    pub fn chassis_position(&self) -> Vector2 {
        self.chassis.get_global_position()
    }

    pub fn focus_position(&self) -> Vector2 {
        if let Some(torso) = self.detached_torso.as_ref() {
            self.chassis
                .get_global_position()
                .lerp(torso.get_global_position(), 0.55)
        } else {
            self.chassis.get_global_position()
        }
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

    pub fn is_driver_detached(&self) -> bool {
        self.detached_torso.is_some()
    }

    pub fn is_airborne(&self) -> bool {
        match &self.rig {
            RigKind::Wheeled(w) => {
                w.rear_wheel.get_contact_count() == 0 && w.front_wheel.get_contact_count() == 0
            }
            RigKind::Rotor(_) => self.chassis.get_contact_count() == 0,
        }
    }

    pub fn wheel_speed_ratio(&self) -> f32 {
        match &self.rig {
            RigKind::Wheeled(w) => {
                let avg_omega = 0.5
                    * (w.rear_wheel.get_angular_velocity().abs()
                        + w.front_wheel.get_angular_velocity().abs());
                (avg_omega / self.physics.max_wheel_omega.max(1.0)).clamp(0.0, 1.0)
            }
            RigKind::Rotor(r) => (r.rotor_spin_rate / 42.0).clamp(0.0, 1.0),
        }
    }

    pub fn apply_vertical_launch(&mut self, vy: f32) {
        let mut vel = self.chassis.get_linear_velocity();
        vel.y = vy;
        self.chassis.set_linear_velocity(vel);
        if let RigKind::Wheeled(w) = &mut self.rig {
            w.rear_wheel.set_linear_velocity(vel);
            w.front_wheel.set_linear_velocity(vel);
        }
    }

    pub fn trigger_crash_for_test(&mut self) {
        if !self.crashed {
            self.crashed = true;
            self.detach_driver_ragdoll();
        }
    }

    pub fn idle_step(&mut self, dt: f32) {
        self.update_rig_visuals(dt, false);
        if matches!(self.rig, RigKind::Wheeled(_)) {
            self.apply_engine_braking();
        }
    }

    pub fn physics_step(&mut self, dt: f32, input: DriveInput, has_fuel: bool) -> VehicleStepEvents {
        let mut events = VehicleStepEvents::default();

        if !self.crashed && self.head_sensor.has_overlapping_bodies() {
            self.crashed = true;
            self.detach_driver_ragdoll();
            events.crashed_now = true;
        }

        let powering = !self.crashed && has_fuel && (input.gas || input.lift_up || input.move_right);
        self.update_rig_visuals(dt, powering);

        match self.physics.mode {
            VehicleMode::Wheeled => self.step_wheeled(dt, input, has_fuel, &mut events),
            VehicleMode::Rotorcraft => self.step_rotorcraft(input, has_fuel),
        }

        events
    }

    fn step_wheeled(
        &mut self,
        dt: f32,
        input: DriveInput,
        has_fuel: bool,
        events: &mut VehicleStepEvents,
    ) {
        let (rear_grounded, front_grounded) = match &self.rig {
            RigKind::Wheeled(w) => (
                w.rear_wheel.get_contact_count() > 0,
                w.front_wheel.get_contact_count() > 0,
            ),
            RigKind::Rotor(_) => return,
        };
        let airborne = !rear_grounded && !front_grounded;

        let target_damp = if airborne {
            self.physics.angular_damp_air
        } else {
            self.physics.angular_damp_ground
        };
        if (self.chassis.get_angular_damp() - target_damp).abs() > 0.01 {
            self.chassis.set_angular_damp(target_damp);
        }

        let angle = self.chassis.get_rotation();
        let angle_delta = wrap_angle_delta(angle - self.prev_chassis_angle);
        self.prev_chassis_angle = angle;

        if airborne && !self.crashed {
            self.airborne_time += dt;
            self.air_rotation_accum += angle_delta;

            while self.air_rotation_accum <= -TAU * 0.85 {
                self.air_rotation_accum += TAU;
                self.total_backflips += 1;
                events.flips_completed_now += 1;
            }
            while self.air_rotation_accum >= TAU * 0.85 {
                self.air_rotation_accum -= TAU;
                self.total_frontflips += 1;
                events.flips_completed_now += 1;
            }
        } else {
            if self.was_airborne {
                events.landed_now = true;
            }
            self.airborne_time = 0.0;
            self.air_rotation_accum = 0.0;
        }
        self.was_airborne = airborne;

        if self.crashed {
            self.apply_engine_braking();
            return;
        }

        if airborne {
            self.apply_natural_air_pitch(input, has_fuel);
            return;
        }

        if input.gas && has_fuel {
            self.apply_drive_torque();
            if rear_grounded {
                self.chassis.apply_torque(-self.physics.ground_pitch_assist);
            }
        } else if input.brake {
            self.apply_brake_or_reverse(has_fuel);
            self.chassis
                .apply_torque(self.physics.ground_pitch_assist * 0.65);
        } else {
            self.apply_engine_braking();
        }
    }

    /// Smooth, responsive 2D helicopter flight physics:
    /// - `D / Right`: climb + pitch forward to fly smoothly ahead through cavern obstacles.
    /// - `W / Up / Space`: pure vertical rotor lift.
    /// - `S / Down`: reduce lift / descend cleanly under overhead obstacles.
    /// - `A / Left`: pitch nose up to brake / hover / reverse cleanly.
    fn step_rotorcraft(&mut self, input: DriveInput, has_fuel: bool) {
        if self.crashed {
            return;
        }

        let angle = self.chassis.get_rotation();
        let omega = self.chassis.get_angular_velocity();
        let roof_up = Vector2::new(angle.sin(), -angle.cos());

        if has_fuel {
            // Compute rotor lift thrust relative to gravity.
            let weight = self.physics.chassis_mass * 980.0 * self.gravity_scale;
            let lift_force = if input.lift_up {
                self.physics.rotor_lift_force
            } else if input.move_right && !input.descend {
                // Intuitive 2-key flight: holding Right/D provides climbing lift + forward flight!
                self.physics.rotor_lift_force * 0.94
            } else if input.descend {
                weight * 0.35
            } else if input.move_left {
                weight * 0.96
            } else {
                // Gentle autorotation descent when idle so player drops smoothly under low rocks.
                weight * 0.72
            };

            self.chassis.apply_central_force(roof_up * lift_force);

            // Direct horizontal cyclic thrust + matching natural nose pitch angle.
            let target_pitch = if input.move_right {
                self.chassis
                    .apply_central_force(Vector2::new(self.physics.rotor_forward_force, 0.0));
                self.physics.rotor_max_pitch
            } else if input.move_left {
                self.chassis
                    .apply_central_force(Vector2::new(-self.physics.rotor_brake_force, 0.0));
                -self.physics.rotor_max_pitch * 0.85
            } else {
                0.0
            };

            // Smooth PD attitude stabilizer keeps the helicopter responsive and naturally tilted.
            let pitch_err = wrap_angle_delta(target_pitch - angle);
            let stabilize_torque =
                pitch_err * self.physics.rotor_stabilize_gain - omega * 42_000.0;
            self.chassis.apply_torque(stabilize_torque);
        } else {
            // Out of fuel: passive gentle pitch stabilization while gliding down.
            let pitch_err = wrap_angle_delta(-angle);
            self.chassis
                .apply_torque(pitch_err * 60_000.0 - omega * 18_000.0);
        }
    }

    fn detach_driver_ragdoll(&mut self) {
        self.attached_driver.set_visible(false);

        let xf = self.chassis.get_global_transform();
        let rot = self.chassis.get_rotation();
        let chassis_vel = self.chassis.get_linear_velocity();
        let chassis_omega = self.chassis.get_angular_velocity();

        let torso_world_pos = xf * self.physics.driver_anchor;
        let head_world_pos = xf * (self.physics.driver_anchor + self.physics.driver_head_offset);

        let torso_offset = torso_world_pos - self.chassis.get_global_position();
        let head_offset = head_world_pos - self.chassis.get_global_position();
        let torso_vel = chassis_vel
            + Vector2::new(-chassis_omega * torso_offset.y, chassis_omega * torso_offset.x);
        let head_vel =
            chassis_vel + Vector2::new(-chassis_omega * head_offset.y, chassis_omega * head_offset.x);

        let separation = Vector2::new(chassis_vel.x.signum() * 10.0, -14.0);

        let mut ragdoll_mat = PhysicsMaterial::new_gd();
        ragdoll_mat.set_friction(0.92);
        ragdoll_mat.set_bounce(0.02);

        let mut ragdoll_root = Node2D::new_alloc();
        ragdoll_root.set_name("DetachedDriverRagdoll");
        ragdoll_root.set_z_index(3);
        self.root.add_child(&ragdoll_root);

        let mut torso = RigidBody2D::new_alloc();
        torso.set_name("DriverTorso");
        torso.set_position(torso_world_pos);
        torso.set_rotation(rot);
        torso.set_mass(11.5);
        torso.set_gravity_scale(self.gravity_scale);
        torso.set_linear_velocity(torso_vel + separation);
        torso.set_angular_velocity(chassis_omega * 0.65);
        torso.set_angular_damp(1.45);
        torso.set_linear_damp(0.24);
        torso.set_physics_material_override(&ragdoll_mat);
        torso.set_collision_layer(16);
        torso.set_collision_mask(1);

        let mut torso_shape = CapsuleShape2D::new_gd();
        torso_shape.set_radius(self.physics.driver_torso_radius);
        torso_shape.set_height(self.physics.driver_torso_height);
        let mut torso_col = CollisionShape2D::new_alloc();
        torso_col.set_shape(&torso_shape);
        torso.add_child(&torso_col);

        let mut torso_vis = Node2D::new_alloc();
        (self.drawing.build_driver_torso_visuals)(&mut torso_vis, self.drawing.color);
        torso.add_child(&torso_vis);
        ragdoll_root.add_child(&torso);

        let mut head = RigidBody2D::new_alloc();
        head.set_name("DriverHead");
        head.set_position(head_world_pos);
        head.set_rotation(rot);
        head.set_mass(4.0);
        head.set_gravity_scale(self.gravity_scale);
        head.set_linear_velocity(head_vel + separation);
        head.set_angular_velocity(chassis_omega * 0.65);
        head.set_angular_damp(1.3);
        head.set_linear_damp(0.24);
        head.set_physics_material_override(&ragdoll_mat);
        head.set_collision_layer(16);
        head.set_collision_mask(1);

        let mut head_shape = CircleShape2D::new_gd();
        head_shape.set_radius(self.physics.driver_head_radius);
        let mut head_col = CollisionShape2D::new_alloc();
        head_col.set_shape(&head_shape);
        head.add_child(&head_col);

        let mut head_vis = Node2D::new_alloc();
        (self.drawing.build_driver_head_visuals)(&mut head_vis, self.drawing.color);
        head.add_child(&head_vis);
        ragdoll_root.add_child(&head);

        let neck_pos = torso_world_pos.lerp(head_world_pos, 0.58);
        let mut neck = PinJoint2D::new_alloc();
        neck.set_name("DriverNeckJoint");
        neck.set_position(neck_pos);
        neck.set_node_a(&torso.get_path());
        neck.set_node_b(&head.get_path());
        neck.set_exclude_nodes_from_collision(true);
        neck.set_softness(0.28);
        neck.set_angular_limit_enabled(true);
        neck.set_angular_limit_lower(-0.85);
        neck.set_angular_limit_upper(0.85);
        ragdoll_root.add_child(&neck);

        self.detached_torso = Some(torso);
    }

    fn apply_natural_air_pitch(&mut self, input: DriveInput, has_fuel: bool) {
        let blend = (self.airborne_time / AIR_RAMP_SECONDS).clamp(0.0, 1.0);
        let smooth_blend = blend * blend * (3.0 - 2.0 * blend);

        let omega = self.chassis.get_angular_velocity();
        let target_omega = if input.gas {
            if has_fuel {
                self.apply_drive_torque();
            }
            Some(-self.physics.max_air_omega)
        } else if input.brake {
            self.apply_brake_or_reverse(false);
            Some(self.physics.max_air_omega)
        } else {
            None
        };

        let Some(target) = target_omega else {
            return;
        };

        let error = target - omega;
        if (target < 0.0 && error < 0.0) || (target > 0.0 && error > 0.0) {
            let max_t = self.physics.air_pitch_max_torque * smooth_blend;
            let torque = (error * self.physics.air_pitch_gain * smooth_blend).clamp(-max_t, max_t);
            self.chassis.apply_torque(torque);

            let angle = self.chassis.get_rotation();
            let roof_up = Vector2::new(angle.sin(), -angle.cos());
            let wheelbase = (self.physics.front_wheel_offset.x - self.physics.rear_wheel_offset.x)
                .abs()
                .max(40.0);
            let couple = (-torque * 0.18) / wheelbase;
            if let RigKind::Wheeled(w) = &mut self.rig {
                w.front_wheel.apply_central_force(roof_up * couple);
                w.rear_wheel.apply_central_force(-roof_up * couple);
            }
        }
    }

    fn apply_drive_torque(&mut self) {
        let RigKind::Wheeled(w) = &mut self.rig else {
            return;
        };
        let rear_omega = w.rear_wheel.get_angular_velocity();
        let front_omega = w.front_wheel.get_angular_velocity();

        let rear_factor =
            (1.0 - (rear_omega / self.physics.max_wheel_omega).clamp(0.0, 1.0)).powf(0.6);
        let front_factor =
            (1.0 - (front_omega / self.physics.max_wheel_omega).clamp(0.0, 1.0)).powf(0.6);

        w.rear_wheel.apply_torque(
            self.physics.drive_torque * self.physics.rear_drive_bias * rear_factor,
        );
        w.front_wheel.apply_torque(
            self.physics.drive_torque * self.physics.front_drive_bias * front_factor,
        );
    }

    fn apply_brake_or_reverse(&mut self, can_reverse: bool) {
        let RigKind::Wheeled(w) = &mut self.rig else {
            return;
        };
        let avg_omega =
            0.5 * (w.rear_wheel.get_angular_velocity() + w.front_wheel.get_angular_velocity());

        if avg_omega > 1.5 {
            w.rear_wheel.apply_torque(-self.physics.brake_torque);
            w.front_wheel.apply_torque(-self.physics.brake_torque);
        } else if can_reverse {
            let rev_factor =
                (1.0 - (avg_omega / self.physics.reverse_omega_limit).clamp(0.0, 1.0)).powf(0.7);
            let rev_torque =
                self.physics.drive_torque * self.physics.reverse_power_ratio * rev_factor;
            w.rear_wheel
                .apply_torque(-rev_torque * self.physics.rear_drive_bias);
            w.front_wheel
                .apply_torque(-rev_torque * self.physics.front_drive_bias);
        }
    }

    fn apply_engine_braking(&mut self) {
        let RigKind::Wheeled(w) = &mut self.rig else {
            return;
        };
        let rw = w.rear_wheel.get_angular_velocity();
        let fw = w.front_wheel.get_angular_velocity();
        if rw.abs() > 0.2 {
            w.rear_wheel.apply_torque(
                -rw.signum() * self.physics.engine_brake_torque.min(rw.abs() * 900.0),
            );
        }
        if fw.abs() > 0.2 {
            w.front_wheel.apply_torque(
                -fw.signum() * self.physics.engine_brake_torque.min(fw.abs() * 900.0),
            );
        }
    }

    fn update_rig_visuals(&mut self, dt: f32, powering: bool) {
        match &mut self.rig {
            RigKind::Wheeled(w) => {
                let xf = self.chassis.get_global_transform();
                let rear_top = xf * self.drawing.rear_strut_anchor;
                let front_top = xf * self.drawing.front_strut_anchor;
                let rear_bot = w.rear_wheel.get_global_position();
                let front_bot = w.front_wheel.get_global_position();

                w.rear_strut
                    .set_points(&PackedVector2Array::from(&[rear_top, rear_bot]));
                w.front_strut
                    .set_points(&PackedVector2Array::from(&[front_top, front_bot]));
            }
            RigKind::Rotor(r) => {
                let target_rate = if self.crashed {
                    0.0
                } else if powering {
                    42.0
                } else {
                    18.0
                };
                r.rotor_spin_rate += (target_rate - r.rotor_spin_rate) * (dt * 6.0).clamp(0.0, 1.0);
                r.rotor_phase = (r.rotor_phase + r.rotor_spin_rate * dt) % TAU;

                // Side-view perspective blade sweep: oscillates smoothly between compact and full span.
                let span_factor = 0.22 + 0.78 * r.rotor_phase.cos().abs();
                let half_len = self.drawing.main_rotor_span * span_factor;
                let anchor = self.drawing.main_rotor_anchor;
                r.main_blade.set_points(&PackedVector2Array::from(&[
                    anchor + Vector2::new(-half_len, 0.0),
                    anchor + Vector2::new(half_len, 0.0),
                ]));

                let cur_tail_rot = r.tail_rotor.get_rotation();
                r.tail_rotor
                    .set_rotation(cur_tail_rot + r.rotor_spin_rate * 1.4 * dt);
            }
        }
    }

    fn create_wheel(
        name: &str,
        pos: Vector2,
        material: &Gd<PhysicsMaterial>,
        phys: &VehiclePhysics,
        draw: &VehicleDrawing,
        gravity_scale: f32,
    ) -> Gd<RigidBody2D> {
        let mut wheel = RigidBody2D::new_alloc();
        wheel.set_name(name);
        wheel.set_position(pos);
        wheel.set_mass(phys.wheel_mass);
        wheel.set_gravity_scale(gravity_scale);
        wheel.set_angular_damp(0.35);
        wheel.set_linear_damp(0.02);
        wheel.set_contact_monitor(true);
        wheel.set_max_contacts_reported(4);
        wheel.set_physics_material_override(material);
        wheel.set_collision_layer(2);
        wheel.set_collision_mask(1);

        let mut shape = CircleShape2D::new_gd();
        shape.set_radius(phys.wheel_radius);
        let mut collider = CollisionShape2D::new_alloc();
        collider.set_shape(&shape);
        wheel.add_child(&collider);

        let mut visual = Node2D::new_alloc();
        visual.set_name("WheelVisual");
        draw_wheel_visual(&mut visual, phys.wheel_radius, draw);
        wheel.add_child(&visual);

        wheel
    }

    fn attach_suspension(
        root: &mut Gd<Node2D>,
        chassis: &Gd<RigidBody2D>,
        wheel: &Gd<RigidBody2D>,
        wheel_offset: Vector2,
        phys: &VehiclePhysics,
    ) {
        let mount_pos = chassis.get_position()
            + Vector2::new(wheel_offset.x, wheel_offset.y - phys.suspension_mount_y);

        let mut groove = GrooveJoint2D::new_alloc();
        groove.set_name(&format!("{}_Groove", wheel.get_name()));
        groove.set_position(mount_pos);
        groove.set_length(phys.suspension_travel);
        groove.set_initial_offset(phys.suspension_mount_y);
        groove.set_node_a(&chassis.get_path());
        groove.set_node_b(&wheel.get_path());
        groove.set_exclude_nodes_from_collision(true);
        groove.set_bias(0.85);
        root.add_child(&groove);

        let mut spring = DampedSpringJoint2D::new_alloc();
        spring.set_name(&format!("{}_Spring", wheel.get_name()));
        spring.set_position(mount_pos);
        spring.set_length(phys.suspension_mount_y);
        spring.set_rest_length(phys.spring_rest_length);
        spring.set_stiffness(phys.spring_stiffness);
        spring.set_damping(phys.spring_damping);
        spring.set_node_a(&chassis.get_path());
        spring.set_node_b(&wheel.get_path());
        spring.set_exclude_nodes_from_collision(true);
        root.add_child(&spring);
    }

    fn create_strut(name: &str, root: &mut Gd<Node2D>, draw: &VehicleDrawing) -> Gd<Line2D> {
        let mut strut = Line2D::new_alloc();
        strut.set_name(name);
        strut.set_default_color(draw.color);
        strut.set_width(draw.strut_width);
        strut.set_z_index(-1);
        root.add_child(&strut);
        strut
    }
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
