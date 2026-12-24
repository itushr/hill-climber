use godot::classes::{
    Area2D, Camera2D, CanvasLayer, CircleShape2D, CollisionShape2D, ColorRect, INode2D, Input,
    Label, Line2D, Node2D, Polygon2D, control::LayoutPreset,
};
use godot::builtin::Side;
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
    game_over: bool,
    out_of_fuel_stop_timer: f32,
    prev_restart_pressed: bool,

    // Minimal HUD elements: fuel icon + progress bar (top-left) and distance (top-right).
    distance_label: Option<Gd<Label>>,
    fuel_fill: Option<Gd<ColorRect>>,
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
            game_over: false,
            out_of_fuel_stop_timer: 0.0,
            prev_restart_pressed: false,
            distance_label: None,
            fuel_fill: None,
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
            || (self.game_over && input_singleton.is_key_pressed(Key::SPACE));

        if restart_pressed && !self.prev_restart_pressed {
            self.prev_restart_pressed = true;
            self.restart_run();
            return;
        }
        self.prev_restart_pressed = restart_pressed;

        if !self.game_over {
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
            self.game_over = true;
        }

        let (car_pos, car_vel, airborne) = match self.car.as_ref() {
            Some(car) => (
                car.chassis_position(),
                car.linear_velocity(),
                car.is_airborne(),
            ),
            None => return,
        };

        let cur_dist = ((car_pos.x - SPAWN_X) / PIXELS_PER_METER).max(0.0);
        if cur_dist > self.distance_m {
            self.distance_m = cur_dist;
        }

        // Check out-of-fuel standstill.
        if !self.game_over && self.fuel <= 0.0 {
            if car_vel.length() < 18.0 {
                self.out_of_fuel_stop_timer += dt;
                if self.out_of_fuel_stop_timer >= 1.5 {
                    self.game_over = true;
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
        self.update_hud();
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
        self.game_over = false;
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
        self.update_fuel_pickups(SPAWN_X);
        self.update_hud();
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

        let mut icon = Node2D::new_alloc();
        icon.set_name("FuelTankVisual");
        build_jerrycan_visual(&mut icon);
        area.add_child(&icon);

        self.base_mut().add_child(&area);
        FuelPickup { area, x: pos.x }
    }

    fn update_hud(&mut self) {
        if let Some(label) = self.distance_label.as_mut() {
            label.set_text(&format!("{:.0} m", self.distance_m));
        }

        if let Some(fill) = self.fuel_fill.as_mut() {
            let ratio = (self.fuel / FUEL_MAX).clamp(0.0, 1.0);
            fill.set_size(Vector2::new(FUEL_BAR_WIDTH * ratio, 16.0));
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

        // Top-left: black-and-white fuel tank symbol + fuel capacity progress bar.
        let mut fuel_icon = Node2D::new_alloc();
        fuel_icon.set_name("FuelHudIcon");
        fuel_icon.set_position(Vector2::new(36.0, 32.0));
        fuel_icon.set_scale(Vector2::new(0.75, 0.75));
        build_jerrycan_visual(&mut fuel_icon);
        hud.add_child(&fuel_icon);

        let mut fuel_border = ColorRect::new_alloc();
        fuel_border.set_position(Vector2::new(62.0, 22.0));
        fuel_border.set_size(Vector2::new(FUEL_BAR_WIDTH + 4.0, 20.0));
        fuel_border.set_color(Color::BLACK);
        hud.add_child(&fuel_border);

        let mut fuel_track = ColorRect::new_alloc();
        fuel_track.set_position(Vector2::new(64.0, 24.0));
        fuel_track.set_size(Vector2::new(FUEL_BAR_WIDTH, 16.0));
        fuel_track.set_color(Color::WHITE);
        hud.add_child(&fuel_track);

        let mut fuel_fill = ColorRect::new_alloc();
        fuel_fill.set_position(Vector2::new(64.0, 24.0));
        fuel_fill.set_size(Vector2::new(FUEL_BAR_WIDTH, 16.0));
        fuel_fill.set_color(Color::BLACK);
        hud.add_child(&fuel_fill);
        self.fuel_fill = Some(fuel_fill);

        // Top-right: distance only ("xyz m", no label).
        let mut distance_label = Label::new_alloc();
        distance_label.set_name("DistanceLabel");
        distance_label.set_anchors_preset(LayoutPreset::TOP_RIGHT);
        distance_label.set_offset(Side::LEFT, -240.0);
        distance_label.set_offset(Side::TOP, 18.0);
        distance_label.set_offset(Side::RIGHT, -24.0);
        distance_label.set_offset(Side::BOTTOM, 54.0);
        distance_label.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        distance_label.set_text("0 m");
        distance_label.add_theme_font_size_override("font_size", 26);
        distance_label.add_theme_color_override("font_color", Color::BLACK);
        hud.add_child(&distance_label);
        self.distance_label = Some(distance_label);

        self.base_mut().add_child(&hud);
    }
}

/// Builds a black-and-white jerrycan fuel tank shape used by both world pickups and HUD.
fn build_jerrycan_visual(parent: &mut Node2D) {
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

    // White outline around body for sharp black-and-white contrast anywhere on screen.
    let mut outline = Line2D::new_alloc();
    outline.set_default_color(Color::WHITE);
    outline.set_width(1.8);
    outline.set_closed(true);
    outline.set_points(&body_pts);
    parent.add_child(&outline);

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
