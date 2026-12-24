use godot::classes::{CanvasLayer, INode2D, Node2D};
use godot::prelude::*;

use crate::logic::camera_controller::CameraController;
use crate::logic::fuel_system::FuelSystem;
use crate::logic::input_handler::InputHandler;
use crate::logic::terrain_builder::TerrainBuilder;
use crate::logic::vehicle_physics::ActiveVehicle;
use crate::scenes::SceneId;
use crate::screens::AppScreen;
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
    hud: Option<GameplayHud>,
    distance_m: f32,
    game_over: bool,
    out_of_fuel_stop_timer: f32,
}

#[godot_api]
impl INode2D for TekdiGame {
    fn init(base: Base<Node2D>) -> Self {
        let default_scene = SceneId::Countryside.props();
        let default_vehicle = VehicleId::Buggy.props();
        Self {
            base,
            screen: AppScreen::Playing,
            selected_scene: SceneId::Countryside,
            selected_vehicle: VehicleId::Buggy,
            backdrop_layer: None,
            terrain: None,
            vehicle: None,
            camera: None,
            fuel: FuelSystem::new(
                default_vehicle.fuel_capacity,
                default_vehicle.fuel_drain_idle,
                default_vehicle.fuel_drain_throttle,
                default_scene.fuel_interval_px,
            ),
            input: InputHandler::new(),
            hud: None,
            distance_m: 0.0,
            game_over: false,
            out_of_fuel_stop_timer: 0.0,
        }
    }

    fn ready(&mut self) {
        self.rebuild_backdrop();

        let scene_props = self.selected_scene.props();
        let mut root_node: Gd<Node2D> = self.to_gd().upcast();

        let hud = GameplayHud::new(&mut root_node);
        self.hud = Some(hud);

        let terrain = TerrainBuilder::new(&mut root_node, scene_props);
        self.terrain = Some(terrain);

        let camera = CameraController::new(&mut root_node);
        self.camera = Some(camera);

        self.start_run();
    }

    fn physics_process(&mut self, delta: f64) {
        let dt = delta as f32;
        match self.screen {
            AppScreen::Playing => self.step_playing(dt),
        }
    }
}

#[godot_api]
impl TekdiGame {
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
    pub fn get_selected_vehicle_name(&self) -> GString {
        GString::from(self.selected_vehicle.props().name)
    }

    #[func]
    pub fn get_selected_scene_name(&self) -> GString {
        GString::from(self.selected_scene.props().name)
    }

    #[func]
    pub fn next_vehicle(&mut self) {
        self.selected_vehicle = self.selected_vehicle.next();
        self.start_run();
    }

    #[func]
    pub fn prev_vehicle(&mut self) {
        self.selected_vehicle = self.selected_vehicle.prev();
        self.start_run();
    }

    #[func]
    pub fn next_scene(&mut self) {
        self.selected_scene = self.selected_scene.next();
        self.rebuild_backdrop();
        self.start_run();
    }

    #[func]
    pub fn prev_scene(&mut self) {
        self.selected_scene = self.selected_scene.prev();
        self.rebuild_backdrop();
        self.start_run();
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
        (self.selected_scene.props().build_backdrop)(&mut layer);
        self.base_mut().add_child(&layer);
        self.backdrop_layer = Some(layer);
    }

    fn start_run(&mut self) {
        self.screen = AppScreen::Playing;
        self.distance_m = 0.0;
        self.game_over = false;
        self.out_of_fuel_stop_timer = 0.0;

        let scene_props = self.selected_scene.props();
        let vehicle_props = self.selected_vehicle.props();

        if let Some(old_vehicle) = self.vehicle.take() {
            old_vehicle.despawn();
        }

        if let Some(terrain) = self.terrain.as_mut() {
            terrain.set_scene(scene_props);
        }

        self.fuel.reset(
            vehicle_props.fuel_capacity,
            vehicle_props.fuel_drain_idle,
            vehicle_props.fuel_drain_throttle,
            scene_props.fuel_interval_px,
        );

        let spawn_y = (scene_props.sample_height)(SPAWN_X) - vehicle_props.spawn_clearance_y;
        let spawn_pos = Vector2::new(SPAWN_X, spawn_y);

        let mut root_node: Gd<Node2D> = self.to_gd().upcast();
        let vehicle = ActiveVehicle::spawn(
            &mut root_node,
            spawn_pos,
            vehicle_props,
            scene_props.gravity_scale,
        );
        self.vehicle = Some(vehicle);

        if let Some(camera) = self.camera.as_mut() {
            camera.snap_for_play(spawn_pos);
        }

        self.fuel
            .update_pickups(&mut root_node, SPAWN_X, scene_props.sample_height);

        if let Some(hud) = self.hud.as_mut() {
            hud.set_visible(true);
            hud.update(self.fuel.ratio(), self.distance_m);
        }
    }

    fn step_playing(&mut self, dt: f32) {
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
            Some(v) => v.physics_step(drive_input, has_fuel),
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

        let sample_height = self.selected_scene.props().sample_height;
        let mut root_node: Gd<Node2D> = self.to_gd().upcast();
        self.fuel.update_pickups(&mut root_node, pos.x, sample_height);

        if let Some(camera) = self.camera.as_mut() {
            camera.update_play(dt, pos, vel, airborne);
        }

        if let Some(hud) = self.hud.as_mut() {
            hud.update(self.fuel.ratio(), self.distance_m);
        }
    }
}
