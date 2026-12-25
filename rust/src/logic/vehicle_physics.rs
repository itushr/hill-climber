use std::f32::consts::{PI, TAU};

use godot::classes::{
    Area2D, CapsuleShape2D, CircleShape2D, CollisionPolygon2D, CollisionShape2D,
    DampedSpringJoint2D, GrooveJoint2D, Line2D, Node2D, PhysicsMaterial, PinJoint2D, Polygon2D,
    RigidBody2D, rigid_body_2d::CenterOfMassMode,
};
use godot::prelude::*;

use crate::logic::input_handler::DriveInput;
use crate::logic::water_system::WaterSystem;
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
    pub oar_splashed_now: bool,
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

struct BoatRig {
    rower_arm: Gd<Line2D>,
    oar_shaft: Gd<Line2D>,
    oar_blade: Gd<Polygon2D>,
    stroke_phase: f32,
    was_in_drive: bool,
    is_rowing: bool,
    airborne: bool,
    both_ends_air_time: f32,
    swamped_time: f32,
    flooded: bool,
}

enum RigKind {
    Wheeled(WheeledRig),
    Rotor(RotorRig),
    Boat(BoatRig),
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
    in_water_stage: bool,
}

impl ActiveVehicle {
    pub fn spawn(
        parent: &mut Node2D,
        spawn_pos: Vector2,
        config: VehicleConfig,
        gravity_scale: f32,
        in_water_stage: bool,
    ) -> Self {
        let phys = config.physics;
        let draw = config.drawing;

        let mut root = Node2D::new_alloc();
        root.set_name(&format!("Vehicle_{:?}", config.id));
        root.set_z_index(2);
        parent.add_child(&root);

        let mut chassis_material = PhysicsMaterial::new_gd();
        chassis_material.set_friction(match phys.mode {
            VehicleMode::Boat => 2.4, // High ground friction keeps stranded boat from sliding on land
            VehicleMode::Rotorcraft => 0.70,
            VehicleMode::Wheeled => 0.45,
        });
        chassis_material.set_bounce(0.03);

        // --- Chassis / Fuselage / Hull ---
        let mut chassis = RigidBody2D::new_alloc();
        chassis.set_name("Chassis");
        chassis.set_position(spawn_pos);
        chassis.set_mass(phys.chassis_mass);
        chassis.set_gravity_scale(gravity_scale);
        chassis.set_angular_damp(match phys.mode {
            VehicleMode::Rotorcraft => 2.2,
            VehicleMode::Boat => 1.8,
            VehicleMode::Wheeled => phys.angular_damp_ground,
        });
        chassis.set_linear_damp(match phys.mode {
            VehicleMode::Rotorcraft => phys.rotor_linear_damp,
            VehicleMode::Boat => {
                if in_water_stage {
                    0.55
                } else {
                    1.6
                }
            }
            VehicleMode::Wheeled => 0.04,
        });
        chassis.set_center_of_mass_mode(CenterOfMassMode::CUSTOM);
        chassis.set_center_of_mass(phys.center_of_mass);
        chassis.set_physics_material_override(&chassis_material);
        chassis.set_collision_layer(2);
        chassis.set_collision_mask(1);
        if matches!(phys.mode, VehicleMode::Rotorcraft | VehicleMode::Boat) {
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
            VehicleMode::Boat => {
                // Articulated rowing arm, oar shaft, and paddle blade attached to boat hull
                // (z_index stays 0 relative to chassis so everything renders cleanly behind water when submerged).
                let mut rower_arm = Line2D::new_alloc();
                rower_arm.set_name("RowerArm");
                rower_arm.set_default_color(draw.color);
                rower_arm.set_width(4.0);
                chassis.add_child(&rower_arm);

                let mut oar_shaft = Line2D::new_alloc();
                oar_shaft.set_name("OarShaft");
                oar_shaft.set_default_color(draw.color);
                oar_shaft.set_width(3.4);
                chassis.add_child(&oar_shaft);

                let mut oar_blade = Polygon2D::new_alloc();
                oar_blade.set_name("OarBlade");
                oar_blade.set_color(draw.color);
                chassis.add_child(&oar_blade);

                root.add_child(&chassis);

                RigKind::Boat(BoatRig {
                    rower_arm,
                    oar_shaft,
                    oar_blade,
                    stroke_phase: 0.4,
                    was_in_drive: false,
                    is_rowing: false,
                    airborne: false,
                    both_ends_air_time: 0.0,
                    swamped_time: 0.0,
                    flooded: false,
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
            in_water_stage,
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

    pub fn is_rowing(&self) -> bool {
        match &self.rig {
            RigKind::Boat(b) => b.is_rowing,
            _ => false,
        }
    }

    pub fn oar_stroke_phase(&self) -> f32 {
        match &self.rig {
            RigKind::Boat(b) => b.stroke_phase,
            _ => 0.0,
        }
    }

    pub fn is_airborne(&self) -> bool {
        match &self.rig {
            RigKind::Wheeled(w) => {
                w.rear_wheel.get_contact_count() == 0 && w.front_wheel.get_contact_count() == 0
            }
            RigKind::Rotor(_) => self.chassis.get_contact_count() == 0,
            RigKind::Boat(b) => b.airborne,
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
            RigKind::Boat(_) => (self.chassis.get_linear_velocity().x.abs() / 320.0).clamp(0.0, 1.0),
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

    /// Applies external aerodynamic wind force, entry slap impulse, & turbulence torque.
    pub fn apply_external_wind(&mut self, force: Vector2, impulse: Vector2, torque: f32) {
        if self.crashed {
            return;
        }
        self.chassis.apply_central_force(force);
        if impulse != Vector2::ZERO {
            self.chassis.apply_central_impulse_ex().impulse(impulse).done();
        }
        self.chassis.apply_torque(torque);
    }

    pub fn trigger_crash_for_test(&mut self) {
        if !self.crashed {
            self.crashed = true;
            self.detach_driver_ragdoll();
        }
    }

    /// Home Screen showcase step: keeps any vehicle gently settled (or bobbing cleanly on water).
    pub fn idle_step(&mut self, dt: f32, water: &WaterSystem) {
        if water.is_active() {
            // Keep previewed vehicle floating visibly ON the live Home Screen ocean waves!
            let pos = self.chassis.get_global_position();
            let wave_y = water.sample_height(pos.x);
            let weight = self.physics.chassis_mass * 980.0 * self.gravity_scale;
            let target_y = match self.physics.mode {
                VehicleMode::Boat => wave_y - 13.5,
                VehicleMode::Rotorcraft => wave_y - 28.0,
                VehicleMode::Wheeled => wave_y - 36.0,
            };
            let vel = self.chassis.get_linear_velocity();
            let spring_y = -weight + (target_y - pos.y) * 900.0 - vel.y * 140.0;
            self.chassis
                .apply_central_force(Vector2::new(-vel.x * 80.0, spring_y));
            let slope_angle = water.sample_slope(pos.x).atan().clamp(-0.35, 0.35);
            let angle_err = wrap_angle_delta(slope_angle - self.chassis.get_rotation());
            let omega = self.chassis.get_angular_velocity();
            self.chassis
                .apply_torque(angle_err * 180_000.0 - omega * 28_000.0);
        } else if matches!(self.rig, RigKind::Wheeled(_)) {
            self.apply_engine_braking();
        }
        self.update_rig_visuals(dt, false);
    }

    pub fn physics_step(
        &mut self,
        dt: f32,
        input: DriveInput,
        has_fuel: bool,
        water: &WaterSystem,
    ) -> VehicleStepEvents {
        let mut events = VehicleStepEvents::default();

        if !self.crashed && self.head_sensor.has_overlapping_bodies() {
            self.crashed = true;
            self.detach_driver_ragdoll();
            events.crashed_now = true;
        }

        // Apply live ocean wave buoyancy / wave strikes / sinking physics when in Water stage.
        if water.is_active() {
            self.apply_water_interaction(dt, water, &mut events);
        }

        let powering = !self.crashed && has_fuel && (input.gas || input.lift_up || input.move_right);
        match self.physics.mode {
            VehicleMode::Wheeled => {
                self.update_rig_visuals(dt, powering);
                self.step_wheeled(dt, input, has_fuel, &mut events);
            }
            VehicleMode::Rotorcraft => {
                self.update_rig_visuals(dt, powering);
                self.step_rotorcraft(input, has_fuel);
            }
            VehicleMode::Boat => {
                self.step_boat(dt, input, has_fuel, water, &mut events);
            }
        }

        events
    }

    fn apply_water_interaction(
        &mut self,
        dt: f32,
        water: &WaterSystem,
        events: &mut VehicleStepEvents,
    ) {
        let xf = self.chassis.get_global_transform();
        let com_world = self.chassis.get_global_position();
        let vel = self.chassis.get_linear_velocity();
        let omega = self.chassis.get_angular_velocity();
        let weight = self.physics.chassis_mass * 980.0 * self.gravity_scale;

        match self.physics.mode {
            VehicleMode::Boat => {
                let boat_angle = wrap_angle_delta(self.chassis.get_rotation());
                let wave_angle = water.sample_slope(com_world.x).atan().clamp(-0.50, 0.50);
                let angle_cos = boat_angle.cos();

                // How closely the boat is aligned to either the local wave surface OR horizontal
                // (gives generous room for human error when trying to land parallel!).
                let align_err = (boat_angle - wave_angle).abs().min(boat_angle.abs());

                let stern_end = xf * Vector2::new(-60.0, -6.0);
                let mid_top = xf * Vector2::new(0.0, -4.0);
                let bow_end = xf * Vector2::new(64.0, -8.0);

                let stern_dip = stern_end.y - water.sample_height(stern_end.x);
                let mid_dip = mid_top.y - water.sample_height(mid_top.x);
                let bow_dip = bow_end.y - water.sample_height(bow_end.x);
                let max_end_dip = stern_dip.max(bow_dip);

                // Parallel (within 20 deg of either the local wave OR horizontal) landings rebound
                // buoyantly on the surface. Landings > 20 deg off both whose end plunges deeply
                // into water, or capsizes, flood & drown!
                let capsized_in_water =
                    angle_cos < 0.35 && (stern_dip > -6.0 || bow_dip > -6.0 || mid_dip > -6.0);
                let crooked_landing = align_err > 20.0_f32.to_radians();
                let deep_crooked_dip = crooked_landing && max_end_dip > 22.0;
                let severe_crooked_dip = crooked_landing && max_end_dip > 32.0;

                let mut boat_flooded = false;
                if let RigKind::Boat(b) = &mut self.rig {
                    if !b.flooded {
                        if capsized_in_water || severe_crooked_dip {
                            b.flooded = true;
                        } else if deep_crooked_dip {
                            b.swamped_time += dt;
                            if b.swamped_time >= 0.09 {
                                b.flooded = true;
                            }
                        } else {
                            b.swamped_time = (b.swamped_time - dt * 4.0).max(0.0);
                        }
                    }
                    boat_flooded = b.flooded;
                }

                if boat_flooded {
                    // Boat took on water from a crooked deep dip or capsize: sinks and drowns.
                    let drag = Vector2::new(-vel.x * 34.0, -vel.y * 52.0);
                    let weak_buoy = Vector2::new(0.0, -weight * 0.16);
                    self.chassis.apply_central_force(drag + weak_buoy);
                    self.chassis.apply_torque(-omega * 28_000.0);

                    if !self.crashed {
                        self.crashed = true;
                        self.detach_driver_ragdoll();
                        events.crashed_now = true;
                    }
                    return;
                }

                // 3-point keel sampling: apply main buoyancy & splash cushion centrally so flat /
                // parallel landings bounce cleanly UP instead of whipping the bow nose-down into water!
                let sample_offsets = [
                    Vector2::new(-44.0, 17.5),
                    Vector2::new(0.0, 18.5),
                    Vector2::new(46.0, 16.5),
                ];
                let mut submerged_points = 0;
                let mut total_buoy_y = 0.0_f32;
                let mut total_damp_y = 0.0_f32;
                let mut total_drag_x = 0.0_f32;
                let mut total_launch_y = 0.0_f32;

                for local_pt in sample_offsets {
                    let world_pt = xf * local_pt;
                    let wave_y = water.sample_height(world_pt.x);
                    let depth = world_pt.y - wave_y;
                    if depth > 0.0 {
                        submerged_points += 1;
                        let clamped_depth = depth.min(110.0);
                        // Progressive buoyancy cushions hard parallel landings so the hull pops back up cleanly.
                        let extra_cushion = if clamped_depth > 18.0 {
                            (clamped_depth - 18.0) * self.physics.boat_buoyancy_k * 0.65
                        } else {
                            0.0
                        };
                        total_buoy_y -= clamped_depth * self.physics.boat_buoyancy_k + extra_cushion;

                        // Asymmetric vertical damping: strong downward splash absorption, light upward drag
                        // so rising wave crests launch the boat smoothly into the air!
                        total_damp_y += if vel.y > 0.0 {
                            -vel.y * 62.0
                        } else {
                            -vel.y * 5.0
                        };
                        total_drag_x += -vel.x * 3.0;

                        // Rising wave faces act as natural launch ramps at speed!
                        let slope = water.sample_slope(world_pt.x);
                        if slope < -0.05 && vel.x > 100.0 {
                            let speed_ratio = ((vel.x - 100.0) / 210.0).clamp(0.0, 2.0);
                            total_launch_y -= (-slope).min(0.60) * 30_000.0 * speed_ratio;
                        }
                    }
                }

                if submerged_points > 0 {
                    self.chassis.apply_central_force(Vector2::new(
                        total_drag_x,
                        total_buoy_y + total_damp_y + total_launch_y,
                    ));
                }

                let is_air = submerged_points == 0;
                let stern_keel = xf * Vector2::new(-50.0, 16.0);
                let bow_keel = xf * Vector2::new(54.0, 14.0);
                let both_ends_in_air = is_air
                    && stern_keel.y < water.sample_height(stern_keel.x)
                    && bow_keel.y < water.sample_height(bow_keel.x);

                if let RigKind::Boat(b) = &mut self.rig {
                    b.airborne = is_air;
                    if both_ends_in_air {
                        b.both_ends_air_time += dt;
                    } else {
                        b.both_ends_air_time = 0.0;
                    }
                }

                if !is_air {
                    // On water: when reasonably parallel, smoothly and cleanly conform to the wave
                    // slope with strong angular damping (no violent bounce or nose-dive!).
                    self.chassis.set_angular_damp(2.2);
                    if !crooked_landing {
                        let angle_err = wrap_angle_delta(wave_angle - boat_angle);
                        let restoring = (angle_err * 85_000.0 - omega * 42_000.0)
                            .clamp(-180_000.0, 180_000.0);
                        self.chassis.apply_torque(restoring);
                    } else {
                        self.chassis.apply_torque(-omega * 8_000.0);
                    }
                } else {
                    // In air: moderate angular damping so braking feels crisp without runaway spin.
                    self.chassis.set_angular_damp(0.55);
                }
            }
            VehicleMode::Wheeled => {
                // Wheeled vehicles (Buggy & Bike) start sinking immediately in water!
                let wave_y = water.sample_height(com_world.x);
                if com_world.y + 20.0 > wave_y {
                    // Insufficient partial buoyancy (0.22x weight) + heavy water drag => steady dramatic sink.
                    let drag_x = -vel.x * 38.0;
                    let drag_y = -vel.y * 55.0;
                    let weak_buoy = -weight * 0.22;
                    self.chassis
                        .apply_central_force(Vector2::new(drag_x, weak_buoy + drag_y));
                    self.chassis.apply_torque(-omega * 32_000.0);
                }
                let head_world = xf * self.physics.head_sensor_offset;
                let head_wave_y = water.sample_height(head_world.x);
                if !self.crashed && head_world.y > head_wave_y + 10.0 {
                    self.crashed = true;
                    self.detach_driver_ragdoll();
                    events.crashed_now = true;
                }
            }
            VehicleMode::Rotorcraft => {
                // Helicopter starts sinking on water if pilot doesn't lift off in time,
                // but has enough gentle buoyancy resistance for a fair chance to fly up!
                let wave_y = water.sample_height(com_world.x);
                if com_world.y + 30.0 > wave_y {
                    let sub_ratio = ((com_world.y + 30.0 - wave_y) / 60.0).clamp(0.0, 1.0);
                    let partial_buoy = -weight * 0.42 * sub_ratio;
                    let water_drag = Vector2::new(-vel.x * 24.0, -vel.y * 46.0) * sub_ratio;
                    self.chassis
                        .apply_central_force(Vector2::new(water_drag.x, partial_buoy + water_drag.y));
                }
                let cabin_world = xf * self.physics.driver_anchor;
                let cabin_wave_y = water.sample_height(cabin_world.x);
                if !self.crashed && cabin_world.y > cabin_wave_y + 14.0 {
                    self.crashed = true;
                    self.detach_driver_ragdoll();
                    events.crashed_now = true;
                }
            }
        }
    }

    fn step_boat(
        &mut self,
        dt: f32,
        input: DriveInput,
        has_fuel: bool,
        water: &WaterSystem,
        events: &mut VehicleStepEvents,
    ) {
        let forward = !self.crashed && has_fuel && (input.gas || input.move_right);
        let backward = !self.crashed && has_fuel && (input.brake || input.move_left) && !forward;

        let mut stroke_power = 0.0_f32;
        let mut splashed = false;

        if let RigKind::Boat(b) = &mut self.rig {
            b.is_rowing = forward || backward;
            if forward {
                b.stroke_phase = (b.stroke_phase + self.physics.boat_stroke_speed * dt) % TAU;
                let s = b.stroke_phase.sin();
                let in_drive = s > 0.15;
                if in_drive && !b.was_in_drive && water.is_active() {
                    splashed = true;
                }
                b.was_in_drive = in_drive;
                if s > 0.0 {
                    stroke_power = s;
                }
            } else if backward {
                b.stroke_phase =
                    (b.stroke_phase - self.physics.boat_stroke_speed * 0.85 * dt).rem_euclid(TAU);
                let s = b.stroke_phase.sin();
                let in_drive = s > 0.15;
                if in_drive && !b.was_in_drive && water.is_active() {
                    splashed = true;
                }
                b.was_in_drive = in_drive;
                if s > 0.0 {
                    stroke_power = -s;
                }
            } else {
                // Smoothly settle oar to neutral resting angle when not rowing.
                let rest = 0.35_f32;
                let diff = wrap_angle_delta(rest - b.stroke_phase);
                b.stroke_phase = (b.stroke_phase + diff * (dt * 4.5).clamp(0.0, 1.0)).rem_euclid(TAU);
                b.was_in_drive = false;
            }
        }

        self.update_rig_visuals(dt, forward || backward);

        if splashed {
            events.oar_splashed_now = true;
        }

        // Boat ONLY moves when rowing in water! On dry land scenes, rower rows but boat does not move.
        if !self.in_water_stage || !water.is_active() || self.crashed {
            return;
        }

        let (boat_airborne, both_ends_air_time) = match &self.rig {
            RigKind::Boat(b) => (b.airborne, b.both_ends_air_time),
            _ => (false, 0.0),
        };

        // Track full 360-degree flips while airborne over waves.
        let angle = self.chassis.get_rotation();
        let angle_delta = wrap_angle_delta(angle - self.prev_chassis_angle);
        self.prev_chassis_angle = angle;

        if boat_airborne {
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

            // Skill-based air balance (tuned for boat inertia ~22,500 kg*px^2):
            // - Pressing Brake (`A`/`Left`/`S`/`Down`) smoothly levels the bow down without
            //   violently overshooting into a nose-dive.
            // - Pressing Accelerator (`D`/`Right`/`W`/`Up`) while in air flips the boat immediately.
            // - When coasting without accelerator, auto nose-up flip ONLY begins once BOTH front &
            //   back ends have been in air for > 1.0s, with rotation velocity proportional to speed.
            let omega = self.chassis.get_angular_velocity();
            let speed = self.chassis.get_linear_velocity().length();
            let boat_angle = wrap_angle_delta(angle);
            let braking_air = input.brake || input.move_left || input.descend;
            if braking_air {
                // Smooth responsive leveling; eases off once already pitched slightly nose-down
                // so a slight human over-hold doesn't violently spear the bow straight downward.
                let target_omega = if boat_angle > 0.20 { 0.85_f32 } else { 2.6_f32 };
                let err = target_omega - omega;
                if err > 0.0 {
                    let torque = (err * 95_000.0).min(195_000.0);
                    self.chassis.apply_torque(torque);
                } else {
                    self.chassis.apply_torque(err * 55_000.0);
                }
            } else if forward {
                // Pressing accelerator while in air actively flips the boat!
                let target_omega = -(speed * 0.0085).clamp(3.2, 5.2);
                let err = target_omega - omega;
                if err < 0.0 {
                    let torque = (err * 95_000.0).max(-230_000.0);
                    self.chassis.apply_torque(torque);
                }
            } else if both_ends_air_time > 1.0 {
                // Rotation velocity directly proportional to boat velocity (`speed * 0.0055`).
                let target_omega = -(speed * 0.0055).min(4.2);
                let err = target_omega - omega;
                if err < 0.0 {
                    let torque = (err * 70_000.0).max(-160_000.0);
                    self.chassis.apply_torque(torque);
                }
            } else {
                // Short hops (< 1s with both ends airborne): gently calm leftover crest spin
                // so the boat stays steady without flipping early.
                self.chassis.apply_torque(-omega * 24_000.0);
            }
            self.was_airborne = true;
            return;
        } else {
            if self.was_airborne {
                events.landed_now = true;
            }
            self.airborne_time = 0.0;
            self.air_rotation_accum = 0.0;
            self.was_airborne = false;
        }

        let pos = self.chassis.get_global_position();
        let wave_y = water.sample_height(pos.x);
        if pos.y + 38.0 >= wave_y && stroke_power.abs() > 0.01 {
            let forward_dir = Vector2::new(angle.cos(), angle.sin() * 0.30).normalized();
            let thrust = if stroke_power > 0.0 {
                self.physics.boat_row_force * (0.45 + 0.55 * stroke_power)
            } else {
                self.physics.boat_back_force * stroke_power
            };
            self.chassis.apply_central_force(forward_dir * thrust);
            if stroke_power > 0.0 {
                self.chassis.apply_torque(-12_000.0 * stroke_power);
            }
        }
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
            _ => return,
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

        if airborne && !self.crashed && !self.in_water_stage {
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
            if !self.in_water_stage {
                self.apply_natural_air_pitch(input, has_fuel);
            } else if input.gas && has_fuel {
                self.apply_drive_torque();
            }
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

    fn step_rotorcraft(&mut self, input: DriveInput, has_fuel: bool) {
        if self.crashed {
            return;
        }

        let angle = self.chassis.get_rotation();
        let omega = self.chassis.get_angular_velocity();
        let roof_up = Vector2::new(angle.sin(), -angle.cos());

        if has_fuel {
            let weight = self.physics.chassis_mass * 980.0 * self.gravity_scale;
            let lift_force = if input.lift_up {
                self.physics.rotor_lift_force
            } else if input.move_right && !input.descend {
                self.physics.rotor_lift_force * 0.94
            } else if input.descend {
                weight * 0.35
            } else if input.move_left {
                weight * 0.96
            } else {
                weight * 0.72
            };

            self.chassis.apply_central_force(roof_up * lift_force);

            // Attitude-coupled cyclic control:
            // Holding accelerator (`D`/`Right`/`W`) while wind has tilted the helicopter steeply
            // pushes along its tilted rotor axis & pitches further forward, which can drive you
            // straight into the water unless you momentarily ease off the accelerator to recover!
            let accelerating = input.lift_up || input.move_right;
            let target_pitch = if input.move_right {
                // Forward cyclic thrust aligned with fuselage nose so steep downward tilt dives!
                let nose_dir = Vector2::new(angle.cos(), angle.sin());
                self.chassis
                    .apply_central_force(nose_dir * self.physics.rotor_forward_force);
                self.physics.rotor_max_pitch
            } else if input.move_left {
                self.chassis
                    .apply_central_force(Vector2::new(-self.physics.rotor_brake_force, 0.0));
                -self.physics.rotor_max_pitch * 0.85
            } else {
                0.0
            };

            // Releasing accelerator gives stronger passive self-righting recovery; holding gas
            // while tossed by wind weakens stabilization so you must feather throttle in gusts!
            let stab_scale = if accelerating && angle.abs() > 0.38 {
                0.35
            } else if !accelerating {
                1.25
            } else {
                0.85
            };
            let pitch_err = wrap_angle_delta(target_pitch - angle);
            let stabilize_torque =
                pitch_err * (self.physics.rotor_stabilize_gain * stab_scale) - omega * 38_000.0;
            self.chassis.apply_torque(stabilize_torque);
        } else {
            let pitch_err = wrap_angle_delta(-angle);
            self.chassis
                .apply_torque(pitch_err * 60_000.0 - omega * 18_000.0);
        }
    }

    fn detach_driver_ragdoll(&mut self) {
        self.attached_driver.set_visible(false);
        if let RigKind::Boat(b) = &mut self.rig {
            b.rower_arm.set_visible(false);
        }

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

        // Keep z_index = 0 relative to `self.root` so the detached driver stays at the exact
        // same z-index as the vehicle (never rendering above the water layer).
        let mut ragdoll_root = Node2D::new_alloc();
        ragdoll_root.set_name("DetachedDriverRagdoll");
        ragdoll_root.set_z_index(0);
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
        if self.physics.mode == VehicleMode::Boat {
            // Add relaxed arms on the detached rower torso (since `RowerArm` stays on the boat).
            let mut ragdoll_arm = Line2D::new_alloc();
            ragdoll_arm.set_default_color(self.drawing.color);
            ragdoll_arm.set_width(3.8);
            ragdoll_arm.set_points(&PackedVector2Array::from(&[
                Vector2::new(2.0, -9.0),
                Vector2::new(11.0, -4.0),
                Vector2::new(17.5, -7.0),
            ]));
            torso_vis.add_child(&ragdoll_arm);
        }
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
            RigKind::Boat(b) => {
                // Full elliptical rowing kinematics:
                // - Catch (c=+1, s=0): lean forward, dip blade ahead into water.
                // - Power stroke (s=+1): lean back, pull blade deeply backward through water.
                // - Recovery (s=-1): lift blade cleanly above waterline and swing forward.
                let c = b.stroke_phase.cos();
                let s = b.stroke_phase.sin();

                if !self.crashed {
                    self.attached_driver.set_rotation(c * 0.30);
                }

                let shoulder = self.physics.driver_anchor + Vector2::new(c * 5.5 + 1.5, -10.5);
                let hand_grip = Vector2::new(3.0 + c * 14.0, -13.0 + s * 5.0);
                let elbow = shoulder.lerp(hand_grip, 0.48) + Vector2::new(-2.0, 5.5 - s * 2.0);

                b.rower_arm
                    .set_points(&PackedVector2Array::from(&[shoulder, elbow, hand_grip]));

                let shaft_top = hand_grip + Vector2::new(-c * 5.0 - 7.0, -11.0);
                let blade_tip = hand_grip + Vector2::new(c * 24.0 + 4.0, 34.0 + s * 10.0);
                b.oar_shaft
                    .set_points(&PackedVector2Array::from(&[shaft_top, blade_tip]));

                // Wide oar paddle blade aligned smoothly with the oar shaft at `blade_tip`.
                let shaft_dir = (blade_tip - shaft_top).normalized();
                let perp = Vector2::new(-shaft_dir.y, shaft_dir.x);
                let blade_neck = blade_tip - shaft_dir * 16.0;
                b.oar_blade.set_polygon(&PackedVector2Array::from(&[
                    blade_neck + perp * 2.4,
                    blade_tip + perp * 5.6,
                    blade_tip + shaft_dir * 3.5,
                    blade_tip - perp * 5.6,
                    blade_neck - perp * 2.4,
                ]));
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
