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

/// Builds a black-and-white jerrycan fuel tank shape used by both world pickups and HUD.
/// Pass `with_outer_outline = false` for the borderless HUD icon.
pub fn build_jerrycan_visual(parent: &mut Node2D, with_outer_outline: bool) {
    let body_pts = PackedVector2Array::from(&[
        Vector2::new(-12.0, 17.0),
        Vector2::new(12.0, 17.0),
        Vector2::new(14.0, 15.0),
        Vector2::new(14.0, -11.0),
        Vector2::new(11.0, -14.0),
        Vector2::new(-4.0, -14.0),
        Vector2::new(-14.0, -4.0),
        Vector2::new(-14.0, 15.0),
    ]);

    let mut body = Polygon2D::new_alloc();
    body.set_color(Color::BLACK);
    body.set_polygon(&body_pts);
    parent.add_child(&body);

    // Angled pour spout & cap on upper-left shoulder.
    let mut spout = Polygon2D::new_alloc();
    spout.set_color(Color::BLACK);
    spout.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-13.0, -6.0),
        Vector2::new(-18.0, -14.0),
        Vector2::new(-14.0, -18.0),
        Vector2::new(-7.0, -11.0),
    ]));
    parent.add_child(&spout);

    if with_outer_outline {
        let mut outline = Line2D::new_alloc();
        outline.set_default_color(Color::WHITE);
        outline.set_width(1.8);
        outline.set_closed(true);
        outline.set_points(&body_pts);
        parent.add_child(&outline);
    }

    // White hollow carry handle slot near top-right.
    let mut handle = Polygon2D::new_alloc();
    handle.set_color(Color::WHITE);
    handle.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-1.0, -11.0),
        Vector2::new(9.0, -11.0),
        Vector2::new(9.0, -6.0),
        Vector2::new(-1.0, -6.0),
    ]));
    parent.add_child(&handle);

    // Classic jerrycan X-rib embossing in crisp white.
    for (a, b) in [
        (Vector2::new(-8.5, -1.0), Vector2::new(8.5, 12.0)),
        (Vector2::new(8.5, -1.0), Vector2::new(-8.5, 12.0)),
    ] {
        let mut rib = Line2D::new_alloc();
        rib.set_default_color(Color::WHITE);
        rib.set_width(2.0);
        rib.set_points(&PackedVector2Array::from(&[a, b]));
        parent.add_child(&rib);
    }
}
