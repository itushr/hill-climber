pub mod bike;
pub mod buggy;

use godot::classes::RigidBody2D;
use godot::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VehicleId {
    Buggy,
    Bike,
}

impl VehicleId {
    pub const ALL: &'static [VehicleId] = &[VehicleId::Buggy, VehicleId::Bike];

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&id| id == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|&id| id == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn props(self) -> VehicleProps {
        match self {
            VehicleId::Buggy => buggy::props(),
            VehicleId::Bike => bike::props(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct VehicleDisplayStats {
    /// 0.0..=1.0 normalized ratings for the home screen vehicle card.
    pub power: f32,
    pub brakes: f32,
    pub agility: f32,
}

#[derive(Clone, Copy)]
pub struct VehicleProps {
    pub id: VehicleId,
    pub name: &'static str,
    pub tagline: &'static str,

    // Geometry & mass
    pub chassis_mass: f32,
    pub wheel_mass: f32,
    pub wheel_radius: f32,
    pub rear_wheel_offset: Vector2,
    pub front_wheel_offset: Vector2,
    pub rear_strut_anchor: Vector2,
    pub front_strut_anchor: Vector2,
    pub center_of_mass: Vector2,
    pub head_sensor_offset: Vector2,
    pub head_sensor_radius: f32,
    pub spawn_clearance_y: f32,

    // Suspension
    pub suspension_mount_y: f32,
    pub suspension_travel: f32,
    pub spring_rest_length: f32,
    pub spring_stiffness: f32,
    pub spring_damping: f32,

    // Powertrain & brakes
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

    // Rotation & air-flip physics
    pub air_flip_torque: f32,
    pub max_air_omega: f32,
    pub air_idle_damp_torque: f32,
    pub ground_pitch_assist: f32,
    pub angular_damp_ground: f32,
    pub angular_damp_air: f32,

    // Fuel
    pub fuel_capacity: f32,
    pub fuel_drain_idle: f32,
    pub fuel_drain_throttle: f32,

    // UI stats & builders
    pub stats: VehicleDisplayStats,
    pub build_chassis_collider: fn() -> PackedVector2Array,
    pub build_chassis_visuals: fn(&mut Gd<RigidBody2D>),
    pub wheel_spokes: usize,
}
