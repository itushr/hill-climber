pub mod bike;
pub mod boat;
pub mod buggy;
pub mod helicopter;

use std::f32::consts::TAU;

use godot::classes::{Line2D, Node2D, Polygon2D};
use godot::prelude::*;

use crate::scenes::SceneId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VehicleId {
    Buggy,
    Bike,
    Helicopter,
    Boat,
}

impl VehicleId {
    pub const ALL: &'static [VehicleId] = &[
        VehicleId::Buggy,
        VehicleId::Bike,
        VehicleId::Helicopter,
        VehicleId::Boat,
    ];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&id| id == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&id| id == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn config(self) -> VehicleConfig {
        match self {
            VehicleId::Buggy => buggy::config(),
            VehicleId::Bike => bike::config(),
            VehicleId::Helicopter => helicopter::config(),
            VehicleId::Boat => boat::config(),
        }
    }

    /// Returns whether this vehicle is allowed to play in the given scene.
    pub fn is_allowed_in(self, scene: SceneId) -> bool {
        match self.config().physics.allowed_scenes {
            Some(list) => list.contains(&scene),
            None => true,
        }
    }

    /// Preferred scene to auto-select if the currently active scene is locked for this vehicle.
    pub fn preferred_scene(self) -> Option<SceneId> {
        self.config()
            .physics
            .allowed_scenes
            .and_then(|list| list.first().copied())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleMode {
    Wheeled,
    Rotorcraft,
    Boat,
}

/// Complete vehicle definition split into physics behavior and visual drawing properties.
#[derive(Clone, Copy)]
pub struct VehicleConfig {
    pub id: VehicleId,
    pub physics: VehiclePhysics,
    pub drawing: VehicleDrawing,
}

/// All physics tuning properties for a vehicle.
/// Individual vehicles start from `VehiclePhysics::default()` and override only what differs.
#[derive(Clone, Copy)]
pub struct VehiclePhysics {
    pub mode: VehicleMode,
    /// When `Some(scenes)`, this vehicle may only be played in those scenes
    /// and all other scenes are locked while this vehicle is selected.
    pub allowed_scenes: Option<&'static [SceneId]>,

    // Mass & geometry
    pub chassis_mass: f32,
    pub wheel_mass: f32,
    pub wheel_radius: f32,
    pub rear_wheel_offset: Vector2,
    pub front_wheel_offset: Vector2,
    pub center_of_mass: Vector2,
    pub head_sensor_offset: Vector2,
    pub head_sensor_radius: f32,
    pub spawn_clearance_y: f32,

    // Driver ragdoll physical proportions (relative to chassis / driver_anchor)
    pub driver_anchor: Vector2,
    pub driver_head_offset: Vector2,
    pub driver_head_radius: f32,
    pub driver_torso_radius: f32,
    pub driver_torso_height: f32,

    // Suspension (wheeled mode)
    pub suspension_mount_y: f32,
    pub suspension_travel: f32,
    pub spring_rest_length: f32,
    pub spring_stiffness: f32,
    pub spring_damping: f32,

    // Powertrain & braking (wheeled mode)
    pub drive_torque: f32,
    pub rear_drive_bias: f32,
    pub front_drive_bias: f32,
    pub brake_torque: f32,
    pub reverse_power_ratio: f32,
    pub engine_brake_torque: f32,
    pub max_wheel_omega: f32,
    pub reverse_omega_limit: f32,
    pub tire_friction: f32,
    pub tire_bounce: f32,

    // Pitch & natural mid-air rotation (wheeled mode)
    pub air_pitch_gain: f32,
    pub air_pitch_max_torque: f32,
    pub max_air_omega: f32,
    pub ground_pitch_assist: f32,
    pub angular_damp_ground: f32,
    pub angular_damp_air: f32,

    // Flight physics (rotorcraft mode)
    pub rotor_lift_force: f32,
    pub rotor_forward_force: f32,
    pub rotor_brake_force: f32,
    pub rotor_max_pitch: f32,
    pub rotor_stabilize_gain: f32,
    pub rotor_linear_damp: f32,

    // Water buoyancy & rowing physics (boat mode)
    pub boat_buoyancy_k: f32,
    pub boat_row_force: f32,
    pub boat_back_force: f32,
    pub boat_stroke_speed: f32,

    // Fuel
    pub fuel_capacity: f32,
    pub fuel_drain_idle: f32,
    pub fuel_drain_throttle: f32,

    // Collision polygon builder
    pub build_chassis_collider: fn() -> PackedVector2Array,
}

impl Default for VehiclePhysics {
    fn default() -> Self {
        Self {
            mode: VehicleMode::Wheeled,
            allowed_scenes: None,

            chassis_mass: 24.0,
            wheel_mass: 3.5,
            wheel_radius: 24.0,
            rear_wheel_offset: Vector2::new(-54.0, 26.0),
            front_wheel_offset: Vector2::new(54.0, 26.0),
            center_of_mass: Vector2::new(-3.0, 10.0),
            head_sensor_offset: Vector2::new(-4.0, -27.5),
            head_sensor_radius: 9.5,
            spawn_clearance_y: 62.0,

            driver_anchor: Vector2::new(-4.0, -10.5),
            driver_head_offset: Vector2::new(0.0, -13.0),
            driver_head_radius: 7.2,
            driver_torso_radius: 5.5,
            driver_torso_height: 16.0,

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

            air_pitch_gain: 380_000.0,
            air_pitch_max_torque: 1_050_000.0,
            max_air_omega: 4.3,
            ground_pitch_assist: 52_000.0,
            angular_damp_ground: 1.15,
            angular_damp_air: 0.38,

            rotor_lift_force: 28_500.0,
            rotor_forward_force: 10_500.0,
            rotor_brake_force: 8_500.0,
            rotor_max_pitch: 0.28,
            rotor_stabilize_gain: 260_000.0,
            rotor_linear_damp: 0.85,

            boat_buoyancy_k: 440.0,
            boat_row_force: 22_000.0,
            boat_back_force: 13_500.0,
            boat_stroke_speed: 5.4,

            fuel_capacity: 100.0,
            fuel_drain_idle: 1.6,
            fuel_drain_throttle: 3.8,

            build_chassis_collider: buggy::build_chassis_collider,
        }
    }
}

/// All drawing/rendering properties for a vehicle.
/// Individual vehicles start from `VehicleDrawing::default()` and override only what differs.
#[derive(Clone, Copy)]
pub struct VehicleDrawing {
    pub color: Color,
    pub rear_strut_anchor: Vector2,
    pub front_strut_anchor: Vector2,
    pub strut_width: f32,
    pub wheel_spokes: usize,
    pub tire_width: f32,
    pub hub_radius: f32,
    pub main_rotor_anchor: Vector2,
    pub main_rotor_span: f32,
    pub tail_rotor_anchor: Vector2,
    pub tail_rotor_radius: f32,
    pub preview_scale: f32,
    pub preview_offset: Vector2,
    pub build_chassis_visuals: fn(&mut Node2D, Color),
    pub build_driver_torso_visuals: fn(&mut Node2D, Color),
    pub build_driver_head_visuals: fn(&mut Node2D, Color),
}

impl Default for VehicleDrawing {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            rear_strut_anchor: Vector2::new(-54.0, 6.0),
            front_strut_anchor: Vector2::new(54.0, 6.0),
            strut_width: 5.0,
            wheel_spokes: 5,
            tire_width: 7.8,
            hub_radius: 6.0,
            main_rotor_anchor: Vector2::new(2.0, -34.0),
            main_rotor_span: 78.0,
            tail_rotor_anchor: Vector2::new(-78.0, -14.0),
            tail_rotor_radius: 13.0,
            preview_scale: 0.86,
            preview_offset: Vector2::new(0.0, 2.0),
            build_chassis_visuals: buggy::build_chassis_visuals,
            build_driver_torso_visuals: buggy::build_driver_torso_visuals,
            build_driver_head_visuals: buggy::build_driver_head_visuals,
        }
    }
}

/// Draws a spoked wheel silhouette onto any `Node2D` (used both live and in photo previews).
pub fn draw_wheel_visual(parent: &mut Node2D, radius: f32, drawing: &VehicleDrawing) {
    let mut tire_ring = Line2D::new_alloc();
    tire_ring.set_default_color(drawing.color);
    tire_ring.set_width(drawing.tire_width);
    tire_ring.set_closed(true);
    tire_ring.set_points(&circle_points(
        Vector2::ZERO,
        radius - drawing.tire_width * 0.5,
        24,
    ));
    parent.add_child(&tire_ring);

    let mut hub = Polygon2D::new_alloc();
    hub.set_color(drawing.color);
    hub.set_polygon(&circle_points(Vector2::ZERO, drawing.hub_radius, 12));
    parent.add_child(&hub);

    let spokes = drawing.wheel_spokes.max(3);
    for i in 0..spokes {
        let theta = (i as f32) * (TAU / spokes as f32);
        let outer = Vector2::new(theta.cos(), theta.sin()) * (radius - 5.5);
        let mut spoke = Line2D::new_alloc();
        spoke.set_default_color(drawing.color);
        spoke.set_width(3.4);
        spoke.set_points(&PackedVector2Array::from(&[Vector2::ZERO, outer]));
        parent.add_child(&spoke);
    }
}

/// Draws a tail rotor cross silhouette centered at local origin.
pub fn draw_tail_rotor_visual(parent: &mut Node2D, radius: f32, color: Color) {
    for (a, b) in [
        (Vector2::new(-radius, 0.0), Vector2::new(radius, 0.0)),
        (Vector2::new(0.0, -radius), Vector2::new(0.0, radius)),
    ] {
        let mut blade = Line2D::new_alloc();
        blade.set_default_color(color);
        blade.set_width(3.0);
        blade.set_points(&PackedVector2Array::from(&[a, b]));
        parent.add_child(&blade);
    }

    let mut hub = Polygon2D::new_alloc();
    hub.set_color(color);
    hub.set_polygon(&circle_points(Vector2::ZERO, 3.2, 10));
    parent.add_child(&hub);
}

/// Builds the attached driver silhouette node (torso + head) positioned at `driver_anchor`.
pub fn build_attached_driver_node(config: &VehicleConfig) -> Gd<Node2D> {
    let mut driver = Node2D::new_alloc();
    driver.set_name("AttachedDriver");
    driver.set_position(config.physics.driver_anchor);

    let mut torso = Node2D::new_alloc();
    (config.drawing.build_driver_torso_visuals)(&mut torso, config.drawing.color);
    driver.add_child(&torso);

    let mut head = Node2D::new_alloc();
    head.set_position(config.physics.driver_head_offset);
    (config.drawing.build_driver_head_visuals)(&mut head, config.drawing.color);
    driver.add_child(&head);

    driver
}

/// Renders a static photograph-ready preview of a vehicle inside the given container node.
pub fn build_vehicle_card_preview(parent: &mut Node2D, config: VehicleConfig, size: Vector2) {
    let mut bg = Polygon2D::new_alloc();
    bg.set_color(Color::from_rgba(0.94, 0.93, 0.90, 1.0));
    bg.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(0.0, 0.0),
        Vector2::new(size.x, 0.0),
        Vector2::new(size.x, size.y),
        Vector2::new(0.0, size.y),
    ]));
    parent.add_child(&bg);

    let ground_y = size.y * 0.78;
    let is_boat = config.physics.mode == VehicleMode::Boat;
    if !is_boat {
        let mut ground = Polygon2D::new_alloc();
        ground.set_color(Color::BLACK);
        ground.set_polygon(&PackedVector2Array::from(&[
            Vector2::new(0.0, ground_y),
            Vector2::new(size.x, ground_y),
            Vector2::new(size.x, size.y),
            Vector2::new(0.0, size.y),
        ]));
        parent.add_child(&ground);
    }

    let mut rig = Node2D::new_alloc();
    let scale = config.drawing.preview_scale;

    match config.physics.mode {
        VehicleMode::Wheeled => {
            let wheel_bottom = config.physics.rear_wheel_offset.y + config.physics.wheel_radius;
            rig.set_position(Vector2::new(
                size.x * 0.5 + config.drawing.preview_offset.x,
                ground_y - wheel_bottom * scale + config.drawing.preview_offset.y,
            ));
            rig.set_scale(Vector2::new(scale, scale));

            for (anchor, wheel_pos) in [
                (
                    config.drawing.rear_strut_anchor,
                    config.physics.rear_wheel_offset,
                ),
                (
                    config.drawing.front_strut_anchor,
                    config.physics.front_wheel_offset,
                ),
            ] {
                let mut strut = Line2D::new_alloc();
                strut.set_default_color(config.drawing.color);
                strut.set_width(config.drawing.strut_width);
                strut.set_points(&PackedVector2Array::from(&[anchor, wheel_pos]));
                rig.add_child(&strut);
            }

            for wheel_pos in [
                config.physics.rear_wheel_offset,
                config.physics.front_wheel_offset,
            ] {
                let mut wheel_node = Node2D::new_alloc();
                wheel_node.set_position(wheel_pos);
                draw_wheel_visual(&mut wheel_node, config.physics.wheel_radius, &config.drawing);
                rig.add_child(&wheel_node);
            }
        }
        VehicleMode::Rotorcraft => {
            let skid_bottom = 32.0;
            rig.set_position(Vector2::new(
                size.x * 0.5 + config.drawing.preview_offset.x,
                ground_y - skid_bottom * scale + config.drawing.preview_offset.y,
            ));
            rig.set_scale(Vector2::new(scale, scale));

            let span = config.drawing.main_rotor_span;
            let anchor = config.drawing.main_rotor_anchor;
            let mut blade = Line2D::new_alloc();
            blade.set_default_color(config.drawing.color);
            blade.set_width(4.5);
            blade.set_points(&PackedVector2Array::from(&[
                anchor + Vector2::new(-span, 0.0),
                anchor + Vector2::new(span, 0.0),
            ]));
            rig.add_child(&blade);

            let mut tail_rotor = Node2D::new_alloc();
            tail_rotor.set_position(config.drawing.tail_rotor_anchor);
            draw_tail_rotor_visual(
                &mut tail_rotor,
                config.drawing.tail_rotor_radius,
                config.drawing.color,
            );
            rig.add_child(&tail_rotor);
        }
        VehicleMode::Boat => {
            let hull_bottom = 14.0;
            rig.set_position(Vector2::new(
                size.x * 0.5 + config.drawing.preview_offset.x,
                ground_y - hull_bottom * scale + config.drawing.preview_offset.y,
            ));
            rig.set_scale(Vector2::new(scale, scale));

            // Static oar + rower arm pose for the photo preview.
            boat::build_static_preview_oar(&mut rig, config.drawing.color);
        }
    }

    let mut chassis_node = Node2D::new_alloc();
    (config.drawing.build_chassis_visuals)(&mut chassis_node, config.drawing.color);
    rig.add_child(&chassis_node);

    let driver_node = build_attached_driver_node(&config);
    rig.add_child(&driver_node);

    parent.add_child(&rig);

    // For Boat preview, draw smooth bluish ocean water across the bottom instead of black ground.
    if is_boat {
        let samples = 28usize;
        let mut water_pts = Vec::with_capacity(samples + 3);
        water_pts.push(Vector2::new(0.0, size.y));
        for i in 0..=samples {
            let frac = (i as f32) / (samples as f32);
            let x = frac * size.x;
            let wave_y = ground_y + (frac * TAU * 1.75 + 0.4).sin() * 3.8;
            water_pts.push(Vector2::new(x, wave_y));
        }
        water_pts.push(Vector2::new(size.x, size.y));

        let mut water = Polygon2D::new_alloc();
        water.set_color(Color::from_rgba(0.49, 0.58, 0.65, 0.90));
        water.set_polygon(&PackedVector2Array::from(water_pts.as_slice()));
        parent.add_child(&water);
    }
}

pub fn circle_points(center: Vector2, radius: f32, segments: usize) -> PackedVector2Array {
    let mut pts = Vec::with_capacity(segments);
    for i in 0..segments {
        let a = (i as f32) * (TAU / segments as f32);
        pts.push(center + Vector2::new(a.cos(), a.sin()) * radius);
    }
    PackedVector2Array::from(pts.as_slice())
}
