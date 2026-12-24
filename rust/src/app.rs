use godot::classes::{CanvasLayer, INode2D, Node2D};
use godot::prelude::*;

use crate::logic::camera_controller::CameraController;
use crate::logic::fuel_system::FuelSystem;
use crate::logic::input_handler::InputHandler;
use crate::logic::terrain_builder::TerrainBuilder;
use crate::logic::vehicle_physics::ActiveVehicle;
use crate::scenes::SceneId;
use crate::screens::AppScreen;
use crate::screens::home::{HomeScreen, HomeScreenCallbacks};
use crate::screens::hud::GameplayHud;
use crate::vehicles::VehicleId;

const PIXELS_PER_METER: f32 = 45.0;
const SPAWN_X: f32 = 120.0;

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct TekdiGame {
    base: Base<Node2D>,
    screen: AppScreen,
    selected_scene: SceneId,
    selected_vehicle: VehicleId,
    backdrop_layer: Option<Gd<CanvasLayer>>,
    terrain: Option<TerrainBuilder>,
    vehicle: Option<ActiveVehicle>,
    camera: Option<CameraController>,
    fuel: FuelSystem,
    input: InputHandler,
    home_screen: Option<HomeScreen>,
    hud: Option<GameplayHud>,
    distance_m: f32,
    game_over: bool,
    out_of_fuel_stop_timer: f32,
}

#[godot_api]
impl INode2D for TekdiGame {
    fn init(base: Base<Node2D>) -> Self {
        let default_scene = SceneId::Countryside.config();
        let default_vehicle = VehicleId::Buggy.config();
        Self {
            base,
            screen: AppScreen::Home,
            selected_scene: SceneId::Countryside,
            selected_vehicle: VehicleId::Buggy,
            backdrop_layer: None,
            terrain: None,
            vehicle: None,
            camera: None,
            fuel: FuelSystem::new(
                default_vehicle.physics.fuel_capacity,
                default_vehicle.physics.fuel_drain_idle,
                default_vehicle.physics.fuel_drain_throttle,
                default_scene.physics.fuel_interval_px,
            ),
            input: InputHandler::new(),
            home_screen: None,
            hud: None,
            distance_m: 0.0,
            game_over: false,
            out_of_fuel_stop_timer: 0.0,
        }
    }

    fn ready(&mut self) {
        self.rebuild_backdrop();

        let scene_cfg = self.selected_scene.config();
        let vehicle_cfg = self.selected_vehicle.config();

        let callbacks = HomeScreenCallbacks {
            on_prev_vehicle: self.base().callable("prev_vehicle"),
            on_next_vehicle: self.base().callable("next_vehicle"),
            on_prev_scene: self.base().callable("prev_scene"),
            on_next_scene: self.base().callable("next_scene"),
            on_play: self.base().callable("play_game"),
        };

        let mut root_node: Gd<Node2D> = self.to_gd().upcast();

        let mut hud = GameplayHud::new(&mut root_node);
        hud.set_visible(false);
        self.hud = Some(hud);

        let mut home = HomeScreen::new(&mut root_node, callbacks);
        home.refresh(vehicle_cfg, scene_cfg);
        home.set_visible(true);
        self.home_screen = Some(home);

        let terrain = TerrainBuilder::new(&mut root_node, scene_cfg);
        self.terrain = Some(terrain);

        let camera = CameraController::new(&mut root_node);
        self.camera = Some(camera);

        self.enter_home();
    }

    fn physics_process(&mut self, delta: f64) {
        let dt = delta as f32;
        match self.screen {
            AppScreen::Home => self.step_home(dt),
            AppScreen::Playing => self.step_playing(dt),
        }
    }
}

#[godot_api]
impl TekdiGame {
    #[func]
    pub fn play_game(&mut self) {
        self.start_run();
    }

    #[func]
    pub fn return_home(&mut self) {
        self.enter_home();
    }

    #[func]
    pub fn next_vehicle(&mut self) {
        self.selected_vehicle = self.selected_vehicle.next();
        self.on_selection_changed();
    }

    #[func]
    pub fn prev_vehicle(&mut self) {
        self.selected_vehicle = self.selected_vehicle.prev();
        self.on_selection_changed();
    }

    #[func]
    pub fn next_scene(&mut self) {
        self.selected_scene = self.selected_scene.next();
        self.rebuild_backdrop();
        self.on_selection_changed();
    }

    #[func]
    pub fn prev_scene(&mut self) {
        self.selected_scene = self.selected_scene.prev();
        self.rebuild_backdrop();
        self.on_selection_changed();
    }

    #[func]
    pub fn is_on_home_screen(&self) -> bool {
        self.screen == AppScreen::Home
    }

    #[func]
    pub fn get_vehicle_position(&self) -> Vector2 {
        self.vehicle
            .as_ref()
            .map(|v| v.chassis_position())
            .unwrap_or(Vector2::ZERO)
    }

    #[func]
    pub fn get_vehicle_rotation(&self) -> f32 {
        self.vehicle
            .as_ref()
            .map(|v| v.chassis_rotation())
            .unwrap_or(0.0)
    }

    #[func]
    pub fn get_total_flips(&self) -> i32 {
        self.vehicle.as_ref().map(|v| v.total_flips()).unwrap_or(0)
    }

    #[func]
    pub fn get_distance_meters(&self) -> f32 {
        self.distance_m
    }

    #[func]
    pub fn get_selected_vehicle_id(&self) -> GString {
        GString::from(&format!("{:?}", self.selected_vehicle))
    }

    #[func]
    pub fn get_selected_scene_id(&self) -> GString {
        GString::from(&format!("{:?}", self.selected_scene))
    }

    #[func]
    pub fn launch_vehicle_for_test(&mut self, vy: f32) {
        if let Some(vehicle) = self.vehicle.as_mut() {
            vehicle.apply_vertical_launch(vy);
        }
    }
}

impl TekdiGame {
    fn rebuild_backdrop(&mut self) {
        if let Some(mut old) = self.backdrop_layer.take() {
            old.queue_free();
        }
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("SceneBackdrop");
        layer.set_layer(-10);
        (self.selected_scene.config().drawing.build_backdrop)(&mut layer);
        self.base_mut().add_child(&layer);
        self.backdrop_layer = Some(layer);
    }

    fn on_selection_changed(&mut self) {
        if let Some(home) = self.home_screen.as_mut() {
            home.refresh(
                self.selected_vehicle.config(),
                self.selected_scene.config(),
            );
        }
        match self.screen {
            AppScreen::Home => self.enter_home(),
            AppScreen::Playing => self.start_run(),
        }
    }

    fn spawn_selected_stage_and_vehicle(&mut self, with_fuel_pickups: bool) -> Vector2 {
        let scene_cfg = self.selected_scene.config();
        let vehicle_cfg = self.selected_vehicle.config();

        if let Some(old_vehicle) = self.vehicle.take() {
            old_vehicle.despawn();
        }

        if let Some(terrain) = self.terrain.as_mut() {
            terrain.set_scene(scene_cfg);
        }

        self.fuel.reset(
            vehicle_cfg.physics.fuel_capacity,
            vehicle_cfg.physics.fuel_drain_idle,
            vehicle_cfg.physics.fuel_drain_throttle,
            scene_cfg.physics.fuel_interval_px,
        );

        let spawn_y =
            (scene_cfg.physics.sample_height)(SPAWN_X) - vehicle_cfg.physics.spawn_clearance_y;
        let spawn_pos = Vector2::new(SPAWN_X, spawn_y);

        let mut root_node: Gd<Node2D> = self.to_gd().upcast();
        let vehicle = ActiveVehicle::spawn(
            &mut root_node,
            spawn_pos,
            vehicle_cfg,
            scene_cfg.physics.gravity_scale,
        );
        self.vehicle = Some(vehicle);

        if with_fuel_pickups {
            self.fuel.update_pickups(
                &mut root_node,
                SPAWN_X,
                scene_cfg.physics.sample_height,
            );
        }

        spawn_pos
    }

    fn enter_home(&mut self) {
        self.screen = AppScreen::Home;
        self.distance_m = 0.0;
        self.game_over = false;
        self.out_of_fuel_stop_timer = 0.0;

        let spawn_pos = self.spawn_selected_stage_and_vehicle(false);

        if let Some(camera) = self.camera.as_mut() {
            camera.snap_for_home(spawn_pos);
        }

        if let Some(hud) = self.hud.as_mut() {
            hud.set_visible(false);
        }

        if let Some(home) = self.home_screen.as_mut() {
            home.refresh(
                self.selected_vehicle.config(),
                self.selected_scene.config(),
            );
            home.set_visible(true);
        }
    }

    fn start_run(&mut self) {
        self.screen = AppScreen::Playing;
        self.distance_m = 0.0;
        self.game_over = false;
        self.out_of_fuel_stop_timer = 0.0;

        let spawn_pos = self.spawn_selected_stage_and_vehicle(true);

        if let Some(camera) = self.camera.as_mut() {
            camera.snap_for_play(spawn_pos);
        }

        if let Some(home) = self.home_screen.as_mut() {
            home.set_visible(false);
        }

        if let Some(hud) = self.hud.as_mut() {
            hud.set_visible(true);
            hud.update(self.fuel.ratio(), self.distance_m);
        }
    }

    fn step_home(&mut self, dt: f32) {
        if self.input.just_pressed_confirm() {
            self.start_run();
            return;
        }

        if let Some(vehicle) = self.vehicle.as_mut() {
            vehicle.idle_step();
            let pos = vehicle.chassis_position();
            if let Some(camera) = self.camera.as_mut() {
                camera.update_home(dt, pos);
            }
        }
    }

    fn step_playing(&mut self, dt: f32) {
        if self.input.just_pressed_back() {
            self.enter_home();
            return;
        }

        if self.input.just_pressed_restart(self.game_over) {
            self.start_run();
            return;
        }

        let drive_input = self.input.poll_drive();

        if !self.game_over {
            self.fuel.consume(dt, drive_input.gas || drive_input.brake);
        }

        let has_fuel = self.fuel.has_fuel();
        let events = match self.vehicle.as_mut() {
            Some(v) => v.physics_step(dt, drive_input, has_fuel),
            None => return,
        };

        if events.crashed_now {
            self.game_over = true;
        }

        let (pos, vel, airborne) = match self.vehicle.as_ref() {
            Some(v) => (v.chassis_position(), v.linear_velocity(), v.is_airborne()),
            None => return,
        };

        let cur_dist = ((pos.x - SPAWN_X) / PIXELS_PER_METER).max(0.0);
        if cur_dist > self.distance_m {
            self.distance_m = cur_dist;
        }

        if !self.game_over && !self.fuel.has_fuel() {
            if vel.length() < 18.0 {
                self.out_of_fuel_stop_timer += dt;
                if self.out_of_fuel_stop_timer >= 1.5 {
                    self.game_over = true;
                }
            } else {
                self.out_of_fuel_stop_timer = 0.0;
            }
        }

        if let Some(terrain) = self.terrain.as_mut() {
            terrain.update_around(pos.x);
        }

        let sample_height = self.selected_scene.config().physics.sample_height;
        let mut root_node: Gd<Node2D> = self.to_gd().upcast();
        self.fuel
            .update_pickups(&mut root_node, pos.x, sample_height);

        if let Some(camera) = self.camera.as_mut() {
            camera.update_play(dt, pos, vel, airborne);
        }

        if let Some(hud) = self.hud.as_mut() {
            hud.update(self.fuel.ratio(), self.distance_m);
        }
    }
}
