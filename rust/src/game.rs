use godot::classes::{
    Area2D, Camera2D, CanvasLayer, CircleShape2D, CollisionShape2D, ColorRect, INode2D, Input,
    Label, Node2D, Polygon2D, control::LayoutPreset,
};
use godot::global::{HorizontalAlignment, Key};
use godot::prelude::*;

use crate::car::{CarInput, HillCar};
use crate::terrain::{HillTerrain, sample_height};

const PIXELS_PER_METER: f32 = 45.0;
const SPAWN_X: f32 = 120.0;
const FUEL_MAX: f32 = 100.0;
const FUEL_DRAIN_IDLE: f32 = 1.6;
const FUEL_DRAIN_THROTTLE: f32 = 3.8;
const FUEL_INTERVAL_PX: f32 = 7600.0;
const FUEL_BAR_WIDTH: f32 = 220.0;

struct FuelPickup {
    area: Gd<Area2D>,
    x: f32,
}

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct HillClimbGame {
    base: Base<Node2D>,
    terrain: Option<HillTerrain>,
    car: Option<HillCar>,
    camera: Option<Gd<Camera2D>>,
    fuel_pickups: Vec<FuelPickup>,
    next_fuel_x: f32,
    fuel: f32,
    distance_m: f32,
    best_distance_m: f32,
    bonus_score: i32,
    game_over_reason: Option<&'static str>,
    out_of_fuel_stop_timer: f32,
    prev_restart_pressed: bool,

    // HUD elements
    stats_label: Option<Gd<Label>>,
    fuel_fill: Option<Gd<ColorRect>>,
    callout_label: Option<Gd<Label>>,
    callout_timer: f32,
    gameover_label: Option<Gd<Label>>,
}

#[godot_api]
impl INode2D for HillClimbGame {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            base,
            terrain: None,
            car: None,
            camera: None,
            fuel_pickups: Vec::new(),
            next_fuel_x: 3200.0,
            fuel: FUEL_MAX,
            distance_m: 0.0,
            best_distance_m: 0.0,
            bonus_score: 0,
            game_over_reason: None,
            out_of_fuel_stop_timer: 0.0,
            prev_restart_pressed: false,
            stats_label: None,
            fuel_fill: None,
            callout_label: None,
            callout_timer: 0.0,
            gameover_label: None,
        }
    }

    fn ready(&mut self) {
        self.build_sky_layer();
        self.build_hud_layer();

        let mut root_node: Gd<Node2D> = self.to_gd().upcast();
        let terrain = HillTerrain::new(&mut root_node);
        self.terrain = Some(terrain);

        let mut camera = Camera2D::new_alloc();
        camera.set_name("FollowCamera");
        camera.set_enabled(true);
        camera.set_zoom(Vector2::new(0.9, 0.9));
        self.base_mut().add_child(&camera);
        self.camera = Some(camera);

        self.spawn_run();
    }

    fn physics_process(&mut self, delta: f64) {
        let dt = delta as f32;
        let input_singleton = Input::singleton();

        let gas = input_singleton.is_key_pressed(Key::D)
            || input_singleton.is_key_pressed(Key::RIGHT)
            || input_singleton.is_key_pressed(Key::W)
            || input_singleton.is_key_pressed(Key::UP);
        let brake = input_singleton.is_key_pressed(Key::A)
            || input_singleton.is_key_pressed(Key::LEFT)
            || input_singleton.is_key_pressed(Key::S)
            || input_singleton.is_key_pressed(Key::DOWN);

        let restart_pressed = input_singleton.is_key_pressed(Key::R)
            || (self.game_over_reason.is_some() && input_singleton.is_key_pressed(Key::SPACE));

        if restart_pressed && !self.prev_restart_pressed {
            self.prev_restart_pressed = true;
            self.restart_run();
            return;
        }
        self.prev_restart_pressed = restart_pressed;

        if self.game_over_reason.is_none() {
            let drain = if gas || brake {
                FUEL_DRAIN_THROTTLE
            } else {
                FUEL_DRAIN_IDLE
            };
            self.fuel = (self.fuel - drain * dt).max(0.0);
        }

        let has_fuel = self.fuel > 0.0;
        let car_events = match self.car.as_mut() {
            Some(car) => car.physics_step(dt, CarInput { gas, brake }, has_fuel),
            None => return,
        };

        if car_events.crashed_now {
            self.trigger_game_over("DRIVER DOWN!");
        }
        if car_events.backflips > 0 {
            self.bonus_score += 250 * car_events.backflips;
            self.show_callout(&format!("BACKFLIP! +{}", 250 * car_events.backflips));
        } else if car_events.frontflips > 0 {
            self.bonus_score += 250 * car_events.frontflips;
            self.show_callout(&format!("FRONTFLIP! +{}", 250 * car_events.frontflips));
        } else if car_events.air_bonus >= 0.75 {
            let pts = (car_events.air_bonus * 80.0) as i32;
            self.bonus_score += pts;
            self.show_callout(&format!("AIR TIME! +{pts}"));
        }

        let (car_pos, car_vel, speed_kmh, airborne) = match self.car.as_ref() {
            Some(car) => (
                car.chassis_position(),
                car.linear_velocity(),
                car.speed_kmh(),
                car.is_airborne(),
            ),
            None => return,
        };

        let cur_dist = ((car_pos.x - SPAWN_X) / PIXELS_PER_METER).max(0.0);
        if cur_dist > self.distance_m {
            self.distance_m = cur_dist;
        }
        if self.distance_m > self.best_distance_m {
            self.best_distance_m = self.distance_m;
        }

        // Check out-of-fuel standstill.
        if self.game_over_reason.is_none() && self.fuel <= 0.0 {
            if car_vel.length() < 18.0 {
                self.out_of_fuel_stop_timer += dt;
                if self.out_of_fuel_stop_timer >= 1.5 {
                    self.trigger_game_over("OUT OF FUEL!");
                }
            } else {
                self.out_of_fuel_stop_timer = 0.0;
            }
        }

        if let Some(terrain) = self.terrain.as_mut() {
            terrain.update_around(car_pos.x);
        }
        self.update_fuel_pickups(car_pos.x);
        self.update_camera(dt, car_pos, car_vel, airborne);
        self.update_hud(dt, speed_kmh);
    }
}

#[godot_api]
impl HillClimbGame {
    /// Returns the car chassis global position for diagnostics/verification.
    #[func]
    pub fn get_car_position(&self) -> Vector2 {
        self.car
            .as_ref()
            .map(|c| c.chassis_position())
            .unwrap_or(Vector2::ZERO)
    }

    /// Returns distance climbed in meters.
    #[func]
    pub fn get_distance_meters(&self) -> f32 {
        self.distance_m
    }
}

impl HillClimbGame {
    fn spawn_run(&mut self) {
        self.fuel = FUEL_MAX;
        self.distance_m = 0.0;
        self.bonus_score = 0;
        self.game_over_reason = None;
        self.out_of_fuel_stop_timer = 0.0;
        self.next_fuel_x = 3200.0;

        let spawn_y = sample_height(SPAWN_X) - 60.0;
        let spawn_pos = Vector2::new(SPAWN_X, spawn_y);

        let mut root_node: Gd<Node2D> = self.to_gd().upcast();
        let car = HillCar::spawn(&mut root_node, spawn_pos);
        self.car = Some(car);

        if let Some(camera) = self.camera.as_mut() {
            camera.set_position(spawn_pos + Vector2::new(160.0, -40.0));
            camera.set_zoom(Vector2::new(0.9, 0.9));
        }
        if let Some(go) = self.gameover_label.as_mut() {
            go.set_visible(false);
        }
        self.show_callout("CLIMB!");
        self.update_fuel_pickups(SPAWN_X);
    }

    fn restart_run(&mut self) {
        if let Some(old_car) = self.car.take() {
            old_car.despawn();
        }
        for mut pickup in self.fuel_pickups.drain(..) {
            pickup.area.queue_free();
        }
        if let Some(terrain) = self.terrain.as_mut() {
            terrain.reset();
        }
        self.spawn_run();
    }

    fn trigger_game_over(&mut self, reason: &'static str) {
        self.game_over_reason = Some(reason);
        if let Some(go) = self.gameover_label.as_mut() {
            go.set_text(&format!(
                "{reason}\nDistance: {:.0} m   |   Best: {:.0} m\nPress [R] or [Space] to Retry",
                self.distance_m, self.best_distance_m
            ));
            go.set_visible(true);
        }
    }

    fn update_camera(&mut self, dt: f32, car_pos: Vector2, car_vel: Vector2, airborne: bool) {
        let Some(camera) = self.camera.as_mut() else {
            return;
        };

        let look_ahead_x = 180.0 + (car_vel.x * 0.25).clamp(-90.0, 260.0);
        let look_ahead_y = -45.0 + (car_vel.y * 0.08).clamp(-80.0, 90.0);
        let target_pos = car_pos + Vector2::new(look_ahead_x, look_ahead_y);

        let cur_pos = camera.get_position();
        let pos_alpha = (dt * 7.5).clamp(0.0, 1.0);
        camera.set_position(cur_pos.lerp(target_pos, pos_alpha));

        let speed_factor = (car_vel.length() / 900.0).clamp(0.0, 1.0);
        let air_zoom = if airborne { 0.07 } else { 0.0 };
        let target_zoom_val = (0.92 - speed_factor * 0.18 - air_zoom).clamp(0.66, 0.94);
        let target_zoom = Vector2::new(target_zoom_val, target_zoom_val);
        let cur_zoom = camera.get_zoom();
        let zoom_alpha = (dt * 2.8).clamp(0.0, 1.0);
        camera.set_zoom(cur_zoom.lerp(target_zoom, zoom_alpha));
    }

    fn update_fuel_pickups(&mut self, car_x: f32) {
        while self.next_fuel_x < car_x + 3200.0 {
            let fx = self.next_fuel_x;
            let fy = sample_height(fx) - 26.0;
            let pickup = self.spawn_fuel_can(Vector2::new(fx, fy));
            self.fuel_pickups.push(pickup);
            self.next_fuel_x += FUEL_INTERVAL_PX;
        }

        let mut collected = false;
        let mut i = 0;
        while i < self.fuel_pickups.len() {
            let should_remove = if self.fuel_pickups[i].area.has_overlapping_bodies() {
                collected = true;
                true
            } else {
                self.fuel_pickups[i].x < car_x - 2200.0
            };

            if should_remove {
                let mut item = self.fuel_pickups.remove(i);
                item.area.queue_free();
            } else {
                i += 1;
            }
        }

        if collected {
            self.fuel = FUEL_MAX;
            self.show_callout("FUEL FULL!");
        }
    }

    fn spawn_fuel_can(&mut self, pos: Vector2) -> FuelPickup {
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

        // Minimalist crimson fuel jerrycan silhouette for clear visibility on the hills.
        let mut can = Polygon2D::new_alloc();
        can.set_color(Color::from_rgba(0.82, 0.14, 0.14, 1.0));
        can.set_polygon(&PackedVector2Array::from(&[
            Vector2::new(-14.0, 16.0),
            Vector2::new(-14.0, -10.0),
            Vector2::new(-6.0, -18.0),
            Vector2::new(14.0, -18.0),
            Vector2::new(14.0, 16.0),
        ]));
        area.add_child(&can);

        let mut cap = Polygon2D::new_alloc();
        cap.set_color(Color::BLACK);
        cap.set_polygon(&PackedVector2Array::from(&[
            Vector2::new(-12.0, -12.0),
            Vector2::new(-6.0, -21.0),
            Vector2::new(0.0, -17.0),
            Vector2::new(-7.0, -10.0),
        ]));
        area.add_child(&cap);

        self.base_mut().add_child(&area);
        FuelPickup { area, x: pos.x }
    }

    fn show_callout(&mut self, text: &str) {
        self.callout_timer = 1.6;
        if let Some(label) = self.callout_label.as_mut() {
            label.set_text(text);
            label.set_visible(true);
            label.set_modulate(Color::from_rgba(0.0, 0.0, 0.0, 1.0));
        }
    }

    fn update_hud(&mut self, dt: f32, speed_kmh: f32) {
        if let Some(label) = self.stats_label.as_mut() {
            label.set_text(&format!(
                "DISTANCE: {:>4.0} m   BEST: {:>4.0} m   SCORE: {}\nSPEED: {:>3.0} km/h",
                self.distance_m, self.best_distance_m, self.bonus_score, speed_kmh
            ));
        }

        if let Some(fill) = self.fuel_fill.as_mut() {
            let ratio = (self.fuel / FUEL_MAX).clamp(0.0, 1.0);
            fill.set_size(Vector2::new(FUEL_BAR_WIDTH * ratio, 14.0));
            if ratio < 0.25 {
                fill.set_color(Color::from_rgba(0.85, 0.14, 0.14, 1.0));
            } else {
                fill.set_color(Color::BLACK);
            }
        }

        if self.callout_timer > 0.0 {
            self.callout_timer = (self.callout_timer - dt).max(0.0);
            if let Some(label) = self.callout_label.as_mut() {
                let alpha = (self.callout_timer / 0.5).clamp(0.0, 1.0);
                label.set_modulate(Color::from_rgba(0.0, 0.0, 0.0, alpha));
                if self.callout_timer <= 0.0 {
                    label.set_visible(false);
                }
            }
        }
    }

    fn build_sky_layer(&mut self) {
        let mut sky_layer = CanvasLayer::new_alloc();
        sky_layer.set_name("SkyBackground");
        sky_layer.set_layer(-10);

        let mut sky = ColorRect::new_alloc();
        sky.set_anchors_preset(LayoutPreset::FULL_RECT);
        // Clean warm daylight backdrop so black hills and black car pop sharply.
        sky.set_color(Color::from_rgba(0.92, 0.90, 0.86, 1.0));
        sky_layer.add_child(&sky);

        self.base_mut().add_child(&sky_layer);
    }

    fn build_hud_layer(&mut self) {
        let mut hud = CanvasLayer::new_alloc();
        hud.set_name("HudLayer");
        hud.set_layer(10);

        let mut stats = Label::new_alloc();
        stats.set_position(Vector2::new(24.0, 18.0));
        stats.add_theme_font_size_override("font_size", 22);
        stats.add_theme_color_override("font_color", Color::BLACK);
        hud.add_child(&stats);
        self.stats_label = Some(stats);

        let mut fuel_lbl = Label::new_alloc();
        fuel_lbl.set_position(Vector2::new(24.0, 82.0));
        fuel_lbl.set_text("FUEL");
        fuel_lbl.add_theme_font_size_override("font_size", 16);
        fuel_lbl.add_theme_color_override("font_color", Color::BLACK);
        hud.add_child(&fuel_lbl);

        let mut fuel_bg = ColorRect::new_alloc();
        fuel_bg.set_position(Vector2::new(78.0, 86.0));
        fuel_bg.set_size(Vector2::new(FUEL_BAR_WIDTH + 4.0, 18.0));
        fuel_bg.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.18));
        hud.add_child(&fuel_bg);

        let mut fuel_fill = ColorRect::new_alloc();
        fuel_fill.set_position(Vector2::new(80.0, 88.0));
        fuel_fill.set_size(Vector2::new(FUEL_BAR_WIDTH, 14.0));
        fuel_fill.set_color(Color::BLACK);
        hud.add_child(&fuel_fill);
        self.fuel_fill = Some(fuel_fill);

        let mut hint = Label::new_alloc();
        hint.set_anchors_preset(LayoutPreset::TOP_RIGHT);
        hint.set_position(Vector2::new(-430.0, 18.0));
        hint.set_size(Vector2::new(410.0, 40.0));
        hint.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        hint.set_text("[D / Right] Gas   [A / Left] Brake / Tilt   [R] Restart");
        hint.add_theme_font_size_override("font_size", 16);
        hint.add_theme_color_override("font_color", Color::from_rgba(0.15, 0.15, 0.15, 0.85));
        hud.add_child(&hint);

        let mut callout = Label::new_alloc();
        callout.set_anchors_preset(LayoutPreset::CENTER_TOP);
        callout.set_position(Vector2::new(-220.0, 120.0));
        callout.set_size(Vector2::new(440.0, 50.0));
        callout.set_horizontal_alignment(HorizontalAlignment::CENTER);
        callout.add_theme_font_size_override("font_size", 32);
        callout.add_theme_color_override("font_color", Color::BLACK);
        callout.set_visible(false);
        hud.add_child(&callout);
        self.callout_label = Some(callout);

        let mut gameover = Label::new_alloc();
        gameover.set_anchors_preset(LayoutPreset::CENTER);
        gameover.set_position(Vector2::new(-260.0, -70.0));
        gameover.set_size(Vector2::new(520.0, 140.0));
        gameover.set_horizontal_alignment(HorizontalAlignment::CENTER);
        gameover.add_theme_font_size_override("font_size", 30);
        gameover.add_theme_color_override("font_color", Color::BLACK);
        gameover.set_visible(false);
        hud.add_child(&gameover);
        self.gameover_label = Some(gameover);

        self.base_mut().add_child(&hud);
    }
}
