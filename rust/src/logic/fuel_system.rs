use std::time::{SystemTime, UNIX_EPOCH};

use godot::classes::{Area2D, CircleShape2D, CollisionShape2D, Line2D, Node2D, Polygon2D};
use godot::prelude::*;

pub const FUEL_FIRST_X: f32 = 3200.0;
const FUEL_TOP_CLEARANCE: f32 = 78.0;
const FUEL_BOTTOM_CLEARANCE: f32 = 26.0;

struct FuelPickup {
    area: Gd<Area2D>,
    x: f32,
}

pub struct FuelSystem {
    pickups: Vec<FuelPickup>,
    next_fuel_x: f32,
    interval_px: f32,
    capacity: f32,
    current: f32,
    drain_idle: f32,
    drain_throttle: f32,
    rng_state: u64,
}

impl FuelSystem {
    pub fn new(capacity: f32, drain_idle: f32, drain_throttle: f32, interval_px: f32) -> Self {
        let time_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xD1B5_4A32_D192_ED03);
        Self {
            pickups: Vec::new(),
            next_fuel_x: FUEL_FIRST_X,
            interval_px,
            capacity,
            current: capacity,
            drain_idle,
            drain_throttle,
            rng_state: time_seed ^ 0xD1B5_4A32_D192_ED03,
        }
    }

    pub fn reset(
        &mut self,
        capacity: f32,
        drain_idle: f32,
        drain_throttle: f32,
        interval_px: f32,
    ) {
        self.clear_pickups();
        self.capacity = capacity;
        self.current = capacity;
        self.drain_idle = drain_idle;
        self.drain_throttle = drain_throttle;
        self.interval_px = interval_px;
        self.next_fuel_x = FUEL_FIRST_X;
        // Advance PRNG seed each run so fuel heights vary freshly between runs.
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
    }

    pub fn clear_pickups(&mut self) {
        for mut pickup in self.pickups.drain(..) {
            pickup.area.queue_free();
        }
    }

    pub fn has_fuel(&self) -> bool {
        self.current > 0.0
    }

    pub fn ratio(&self) -> f32 {
        if self.capacity <= 0.0 {
            0.0
        } else {
            (self.current / self.capacity).clamp(0.0, 1.0)
        }
    }

    pub fn consume(&mut self, dt: f32, throttling: bool) {
        let rate = if throttling {
            self.drain_throttle
        } else {
            self.drain_idle
        };
        self.current = (self.current - rate * dt).max(0.0);
    }

    pub fn drain_all(&mut self) {
        self.current = 0.0;
    }

    pub fn update_pickups(
        &mut self,
        world_parent: &mut Node2D,
        focus_x: f32,
        sample_height: fn(f32) -> f32,
        sample_ceiling: Option<fn(f32) -> f32>,
    ) {
        self.update_pickups_inner(
            world_parent,
            focus_x,
            |x| sample_height(x),
            sample_ceiling,
            false,
        );
    }

    pub fn update_pickups_with_surface<F>(
        &mut self,
        world_parent: &mut Node2D,
        focus_x: f32,
        surface_y: F,
        bob_on_surface: bool,
    ) where
        F: Fn(f32) -> f32,
    {
        self.update_pickups_inner(world_parent, focus_x, surface_y, None, bob_on_surface);
    }

    fn update_pickups_inner<F>(
        &mut self,
        world_parent: &mut Node2D,
        focus_x: f32,
        surface_y: F,
        sample_ceiling: Option<fn(f32) -> f32>,
        bob_on_surface: bool,
    ) where
        F: Fn(f32) -> f32,
    {
        while self.next_fuel_x < focus_x + 3200.0 {
            let fx = self.next_fuel_x;
            let bottom_y = surface_y(fx) - FUEL_BOTTOM_CLEARANCE;
            let fy = if let Some(ceiling_fn) = sample_ceiling {
                // In overhead-obstacle stages, spawn fuel randomly at any height between the
                // floor and a safe clearance below the top obstacle.
                let top_y = (ceiling_fn(fx) + FUEL_TOP_CLEARANCE).min(bottom_y);
                top_y + self.next_f32() * (bottom_y - top_y)
            } else {
                bottom_y
            };
            let pickup = spawn_fuel_can(world_parent, Vector2::new(fx, fy));
            self.pickups.push(pickup);
            self.next_fuel_x += self.interval_px;
        }

        let mut collected = false;
        let mut i = 0;
        while i < self.pickups.len() {
            if bob_on_surface {
                let px = self.pickups[i].x;
                self.pickups[i]
                    .area
                    .set_position(Vector2::new(px, surface_y(px) - 24.0));
            }
            let should_remove = if self.pickups[i].area.has_overlapping_bodies() {
                collected = true;
                true
            } else {
                self.pickups[i].x < focus_x - 2200.0
            };

            if should_remove {
                let mut item = self.pickups.remove(i);
                item.area.queue_free();
            } else {
                i += 1;
            }
        }

        if collected {
            self.current = self.capacity;
        }
    }

    fn next_f32(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        let bits = ((self.rng_state >> 40) as u32) & 0x00FF_FFFF;
        (bits as f32) / (0x0100_0000 as f32)
    }
}

fn spawn_fuel_can(parent: &mut Node2D, pos: Vector2) -> FuelPickup {
    let mut area = Area2D::new_alloc();
    area.set_name("FuelCan");
    area.set_position(pos);
    area.set_z_index(2);
    area.set_collision_layer(8);
    area.set_collision_mask(2);

    let mut shape = CircleShape2D::new_gd();
    shape.set_radius(26.0);
    let mut collider = CollisionShape2D::new_alloc();
    collider.set_shape(&shape);
    area.add_child(&collider);

    let mut icon = Node2D::new_alloc();
    icon.set_name("FuelTankVisual");
    build_jerrycan_visual(&mut icon, true);
    area.add_child(&icon);

    parent.add_child(&area);
    FuelPickup { area, x: pos.x }
}

/// Builds a sleek, high-craft monochrome racing fuel canister with sculpted handle bridge,
/// ribbed filler nozzle, and a crisp white fuel-drop emblem (no cheap X cross).
pub fn build_jerrycan_visual(parent: &mut Node2D, with_outer_outline: bool) {
    // Sleek octagonal-chamfered canister body silhouette.
    let body_pts = PackedVector2Array::from(&[
        Vector2::new(-11.5, 17.5),
        Vector2::new(11.5, 17.5),
        Vector2::new(14.5, 14.5),
        Vector2::new(14.5, -10.5),
        Vector2::new(11.0, -14.5),
        Vector2::new(-3.5, -14.5),
        Vector2::new(-14.5, -3.5),
        Vector2::new(-14.5, 14.5),
    ]);

    // Angled filler neck & screw cap on upper-left chamfer.
    let spout_pts = PackedVector2Array::from(&[
        Vector2::new(-13.5, -5.0),
        Vector2::new(-17.8, -10.8),
        Vector2::new(-13.0, -15.6),
        Vector2::new(-7.2, -11.3),
    ]);

    let cap_pts = PackedVector2Array::from(&[
        Vector2::new(-19.2, -11.4),
        Vector2::new(-13.6, -17.0),
        Vector2::new(-11.4, -14.8),
        Vector2::new(-17.0, -9.2),
    ]);

    // Crisp outer white outline wrapping both canister body and spout/cap so it pops everywhere.
    if with_outer_outline {
        let mut body_out = Line2D::new_alloc();
        body_out.set_default_color(Color::WHITE);
        body_out.set_width(4.2);
        body_out.set_closed(true);
        body_out.set_points(&body_pts);
        parent.add_child(&body_out);

        let mut spout_out = Line2D::new_alloc();
        spout_out.set_default_color(Color::WHITE);
        spout_out.set_width(4.0);
        spout_out.set_closed(true);
        spout_out.set_points(&spout_pts);
        parent.add_child(&spout_out);

        let mut cap_out = Line2D::new_alloc();
        cap_out.set_default_color(Color::WHITE);
        cap_out.set_width(4.0);
        cap_out.set_closed(true);
        cap_out.set_points(&cap_pts);
        parent.add_child(&cap_out);
    }

    let mut spout = Polygon2D::new_alloc();
    spout.set_color(Color::BLACK);
    spout.set_polygon(&spout_pts);
    parent.add_child(&spout);

    let mut cap = Polygon2D::new_alloc();
    cap.set_color(Color::BLACK);
    cap.set_polygon(&cap_pts);
    parent.add_child(&cap);

    // Thin white cap collar separator line.
    let mut collar = Line2D::new_alloc();
    collar.set_default_color(Color::WHITE);
    collar.set_width(1.3);
    collar.set_points(&PackedVector2Array::from(&[
        Vector2::new(-16.2, -9.6),
        Vector2::new(-11.8, -14.0),
    ]));
    parent.add_child(&collar);

    let mut body = Polygon2D::new_alloc();
    body.set_color(Color::BLACK);
    body.set_polygon(&body_pts);
    parent.add_child(&body);

    // Sculpted white carry handle cutout near upper-right bridge.
    let mut handle = Polygon2D::new_alloc();
    handle.set_color(Color::WHITE);
    handle.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-1.5, -11.5),
        Vector2::new(9.5, -11.5),
        Vector2::new(10.5, -10.5),
        Vector2::new(10.5, -7.2),
        Vector2::new(9.5, -6.2),
        Vector2::new(-1.5, -6.2),
        Vector2::new(-2.5, -7.2),
        Vector2::new(-2.5, -10.5),
    ]));
    parent.add_child(&handle);

    // Crisp recessed white inner panel rim framing the emblem.
    let mut inner_frame = Line2D::new_alloc();
    inner_frame.set_default_color(Color::from_rgba(1.0, 1.0, 1.0, 0.85));
    inner_frame.set_width(1.3);
    inner_frame.set_closed(true);
    inner_frame.set_points(&PackedVector2Array::from(&[
        Vector2::new(-10.0, -2.5),
        Vector2::new(10.0, -2.5),
        Vector2::new(10.5, -1.5),
        Vector2::new(10.5, 13.0),
        Vector2::new(9.5, 14.0),
        Vector2::new(-9.5, 14.0),
        Vector2::new(-10.5, 13.0),
        Vector2::new(-10.5, -1.5),
    ]));
    parent.add_child(&inner_frame);

    // Iconic clean white liquid fuel droplet emblem centered inside the canister panel.
    let mut drop_pts = Vec::with_capacity(17);
    drop_pts.push(Vector2::new(0.0, -0.4)); // Sharp top tip of droplet
    drop_pts.push(Vector2::new(3.3, 3.8));
    for i in 0..=12 {
        let a = -0.25 + (i as f32 / 12.0) * (std::f32::consts::PI + 0.50);
        drop_pts.push(Vector2::new(a.cos() * 4.8, 7.2 + a.sin() * 4.8));
    }
    drop_pts.push(Vector2::new(-3.3, 3.8));
    let mut droplet = Polygon2D::new_alloc();
    droplet.set_color(Color::WHITE);
    droplet.set_polygon(&PackedVector2Array::from(drop_pts.as_slice()));
    parent.add_child(&droplet);

    // Subtle tiny black specular inner curve inside the droplet for extra crispness.
    let mut gleam = Line2D::new_alloc();
    gleam.set_default_color(Color::BLACK);
    gleam.set_width(1.2);
    gleam.set_points(&PackedVector2Array::from(&[
        Vector2::new(-2.2, 6.2),
        Vector2::new(-2.3, 8.2),
        Vector2::new(-1.0, 9.6),
    ]));
    parent.add_child(&gleam);
}
