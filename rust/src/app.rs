use godot::classes::{CanvasLayer, INode2D, Node2D, node::ProcessMode};
use godot::prelude::*;

use crate::logic::audio_system::AudioSystem;
use crate::logic::camera_controller::CameraController;
use crate::logic::coin_system::CoinSystem;
use crate::logic::fuel_system::FuelSystem;
use crate::logic::input_handler::InputHandler;
use crate::logic::score_system::ScoreSystem;
use crate::logic::terrain_builder::TerrainBuilder;
use crate::logic::vehicle_physics::ActiveVehicle;
use crate::logic::water_system::WaterSystem;
use crate::logic::wind_system::WindSystem;
use crate::scenes::SceneId;
use crate::screens::AppScreen;
use crate::screens::game_over::GameOverScreen;
use crate::screens::home::{HomeScreen, HomeScreenCallbacks};
use crate::screens::hud::GameplayHud;
use crate::screens::pause_modal::{PauseModal, PauseModalCallbacks};
use crate::vehicles::VehicleId;

const PIXELS_PER_METER: f32 = 45.0;
const SPAWN_X: f32 = 120.0;
const OUT_OF_FUEL_MAX_WAIT: f32 = 4.0;
const OUT_OF_FUEL_STOP_HOLD: f32 = 0.55;
const CRASH_PHOTO_DELAY: f32 = 1.15;

#[derive(Debug, Clone, Copy, PartialEq)]
enum RunPhase {
    Active,
    OutOfFuel { elapsed: f32, stop_hold: f32 },
    DriverCrashed { elapsed: f32 },
    CapturingPhoto { frames_waited: u8 },
    GameOverShown,
}

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct TekdiGame {
    base: Base<Node2D>,
    screen: AppScreen,
    selected_scene: SceneId,
    selected_vehicle: VehicleId,
    preview_scene: SceneId,
    preview_vehicle: VehicleId,
    backdrop_layer: Option<Gd<CanvasLayer>>,
    world_root: Option<Gd<Node2D>>,
    terrain: Option<TerrainBuilder>,
    water: Option<WaterSystem>,
    wind: Option<WindSystem>,
    vehicle: Option<ActiveVehicle>,
    camera: Option<CameraController>,
    audio: Option<AudioSystem>,
    fuel: FuelSystem,
    coins: CoinSystem,
    score: ScoreSystem,
    input: InputHandler,
    home_screen: Option<HomeScreen>,
    hud: Option<GameplayHud>,
    pause_modal: Option<PauseModal>,
    game_over_screen: Option<GameOverScreen>,
    distance_m: f32,
    paused: bool,
    run_phase: RunPhase,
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
            preview_scene: SceneId::Countryside,
            preview_vehicle: VehicleId::Buggy,
            backdrop_layer: None,
            world_root: None,
            terrain: None,
            water: None,
            wind: None,
            vehicle: None,
            camera: None,
            audio: None,
            fuel: FuelSystem::new(
                default_vehicle.physics.fuel_capacity,
                default_vehicle.physics.fuel_drain_idle,
                default_vehicle.physics.fuel_drain_throttle,
                default_scene.physics.fuel_interval_px,
            ),
            coins: CoinSystem::new(),
            score: ScoreSystem::new(),
            input: InputHandler::new(),
            home_screen: None,
            hud: None,
            pause_modal: None,
            game_over_screen: None,
            distance_m: 0.0,
            paused: false,
            run_phase: RunPhase::Active,
        }
    }

    fn ready(&mut self) {
        self.base_mut().set_process_mode(ProcessMode::ALWAYS);
        self.coins.load_persistent_coins();
        self.rebuild_backdrop();

        let scene_cfg = self.selected_scene.config();
        let vehicle_cfg = self.selected_vehicle.config();

        let home_cb = HomeScreenCallbacks {
            on_prev_vehicle: self.base().callable("prev_vehicle"),
            on_select_vehicle: self.base().callable("select_vehicle"),
            on_next_vehicle: self.base().callable("next_vehicle"),
            on_prev_scene: self.base().callable("prev_scene"),
            on_select_scene: self.base().callable("select_scene"),
            on_next_scene: self.base().callable("next_scene"),
            on_play: self.base().callable("play_game"),
            on_toggle_sound: self.base().callable("toggle_sound"),
        };
        let on_pause = self.base().callable("toggle_pause");
        let pause_cb = PauseModalCallbacks {
            on_resume: self.base().callable("resume_game"),
            on_restart: self.base().callable("restart_game"),
            on_home: self.base().callable("return_home"),
        };
        let on_gameover_continue = self.base().callable("on_game_over_continue");

        let mut root_node: Gd<Node2D> = self.to_gd().upcast();

        let mut world_root = Node2D::new_alloc();
        world_root.set_name("WorldRoot");
        world_root.set_process_mode(ProcessMode::PAUSABLE);
        root_node.add_child(&world_root);

        let terrain = TerrainBuilder::new(&mut world_root, scene_cfg);
        let water = WaterSystem::new(&mut world_root);
        let wind = WindSystem::new(&mut world_root);
        self.terrain = Some(terrain);
        self.water = Some(water);
        self.wind = Some(wind);
        self.world_root = Some(world_root);

        let camera = CameraController::new(&mut root_node);
        self.camera = Some(camera);

        let audio = AudioSystem::new(&mut root_node);
        self.audio = Some(audio);

        let mut hud = GameplayHud::new(&mut root_node, on_pause);
        hud.set_visible(false);
        self.hud = Some(hud);

        let mut home = HomeScreen::new(&mut root_node, home_cb);
        home.refresh(
            vehicle_cfg,
            scene_cfg,
            true,
            true,
            !self.selected_vehicle.is_allowed_in(self.selected_scene),
            !self.selected_vehicle.is_allowed_in(self.selected_scene),
        );
        home.set_visible(true);
        self.home_screen = Some(home);

        let pause_modal = PauseModal::new(&mut root_node, pause_cb);
        self.pause_modal = Some(pause_modal);

        let game_over_screen = GameOverScreen::new(&mut root_node, on_gameover_continue);
        self.game_over_screen = Some(game_over_screen);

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
        if !self.selected_vehicle.is_allowed_in(self.selected_scene) {
            return;
        }
        self.start_run();
    }

    #[func]
    pub fn restart_game(&mut self) {
        self.start_run();
    }

    #[func]
    pub fn return_home(&mut self) {
        self.enter_home();
    }

    #[func]
    pub fn toggle_sound(&mut self) {
        let muted = self
            .audio
            .as_mut()
            .map(|a| a.toggle_mute())
            .unwrap_or(false);
        if let Some(home) = self.home_screen.as_mut() {
            home.set_sound_muted(muted);
        }
    }

    #[func]
    pub fn is_sound_muted(&self) -> bool {
        self.audio.as_ref().map(|a| a.is_muted()).unwrap_or(false)
    }

    #[func]
    pub fn on_game_over_continue(&mut self) {
        if self.run_phase != RunPhase::GameOverShown {
            return;
        }
        let allowed = self
            .game_over_screen
            .as_ref()
            .map(|go| go.can_dismiss())
            .unwrap_or(true);
        if allowed {
            self.enter_home();
        }
    }

    #[func]
    pub fn toggle_pause(&mut self) {
        if self.screen != AppScreen::Playing {
            return;
        }
        if matches!(
            self.run_phase,
            RunPhase::CapturingPhoto { .. } | RunPhase::GameOverShown
        ) {
            return;
        }
        if self.paused {
            self.resume_game();
        } else {
            self.pause_game();
        }
    }

    #[func]
    pub fn pause_game(&mut self) {
        if self.screen != AppScreen::Playing || self.paused {
            return;
        }
        self.paused = true;
        self.set_tree_paused(true);
        if let Some(audio) = self.audio.as_mut() {
            audio.stop_vehicle_loops();
        }
        if let Some(modal) = self.pause_modal.as_mut() {
            modal.set_visible(true);
        }
    }

    #[func]
    pub fn resume_game(&mut self) {
        if !self.paused {
            return;
        }
        self.paused = false;
        self.set_tree_paused(false);
        if let Some(modal) = self.pause_modal.as_mut() {
            modal.set_visible(false);
        }
    }

    #[func]
    pub fn next_vehicle(&mut self) {
        self.preview_vehicle = self.preview_vehicle.next();
        self.refresh_home_cards();
    }

    #[func]
    pub fn prev_vehicle(&mut self) {
        self.preview_vehicle = self.preview_vehicle.prev();
        self.refresh_home_cards();
    }

    #[func]
    pub fn select_vehicle(&mut self) {
        if self.selected_vehicle == self.preview_vehicle {
            return;
        }
        self.selected_vehicle = self.preview_vehicle;
        self.enforce_allowed_scene_on_vehicle_pick();
        self.on_selection_changed();
    }

    #[func]
    pub fn next_scene(&mut self) {
        self.preview_scene = self.preview_scene.next();
        self.refresh_home_cards();
    }

    #[func]
    pub fn prev_scene(&mut self) {
        self.preview_scene = self.preview_scene.prev();
        self.refresh_home_cards();
    }

    #[func]
    pub fn select_scene(&mut self) {
        if !self.selected_vehicle.is_allowed_in(self.preview_scene) {
            return;
        }
        if self.selected_scene == self.preview_scene {
            return;
        }
        self.selected_scene = self.preview_scene;
        self.rebuild_backdrop();
        self.on_selection_changed();
    }

    #[func]
    pub fn is_scene_locked(&self) -> bool {
        !self.selected_vehicle.is_allowed_in(self.preview_scene)
    }

    #[func]
    pub fn get_preview_vehicle_id(&self) -> GString {
        GString::from(&format!("{:?}", self.preview_vehicle))
    }

    #[func]
    pub fn get_preview_scene_id(&self) -> GString {
        GString::from(&format!("{:?}", self.preview_scene))
    }

    #[func]
    pub fn is_on_home_screen(&self) -> bool {
        self.screen == AppScreen::Home
    }

    #[func]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    #[func]
    pub fn is_game_over_shown(&self) -> bool {
        self.run_phase == RunPhase::GameOverShown
    }

    #[func]
    pub fn is_driver_detached(&self) -> bool {
        self.vehicle
            .as_ref()
            .map(|v| v.is_driver_detached())
            .unwrap_or(false)
    }

    #[func]
    pub fn is_vehicle_rowing(&self) -> bool {
        self.vehicle
            .as_ref()
            .map(|v| v.is_rowing())
            .unwrap_or(false)
    }

    #[func]
    pub fn get_oar_stroke_phase(&self) -> f32 {
        self.vehicle
            .as_ref()
            .map(|v| v.oar_stroke_phase())
            .unwrap_or(0.0)
    }

    #[func]
    pub fn get_wind_visibility(&self) -> f32 {
        self.wind
            .as_ref()
            .map(|w| w.max_visibility())
            .unwrap_or(0.0)
    }

    #[func]
    pub fn get_first_wind_height(&self) -> f32 {
        let water_y = self
            .water
            .as_ref()
            .map(|w| w.sample_height(SPAWN_X))
            .unwrap_or(340.0);
        self.wind
            .as_ref()
            .map(|w| w.first_band_height(water_y))
            .unwrap_or(0.0)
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
    pub fn get_score(&self) -> i32 {
        self.score.score()
    }

    #[func]
    pub fn get_run_coins(&self) -> i64 {
        self.coins.run_coins()
    }

    #[func]
    pub fn get_total_coins(&self) -> i64 {
        self.coins.total_coins()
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

    #[func]
    pub fn drain_fuel_for_test(&mut self) {
        self.fuel.drain_all();
    }

    #[func]
    pub fn trigger_crash_for_test(&mut self) {
        if let Some(vehicle) = self.vehicle.as_mut() {
            vehicle.trigger_crash_for_test();
        }
        if matches!(self.run_phase, RunPhase::Active | RunPhase::OutOfFuel { .. }) {
            self.run_phase = RunPhase::DriverCrashed { elapsed: 0.0 };
        }
    }
}

impl TekdiGame {
    fn set_tree_paused(&self, paused: bool) {
        self.base().get_tree().set_pause(paused);
    }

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

    fn enforce_allowed_scene_on_vehicle_pick(&mut self) {
        if !self.selected_vehicle.is_allowed_in(self.selected_scene) {
            if let Some(preferred) = self.selected_vehicle.preferred_scene() {
                self.selected_scene = preferred;
                self.preview_scene = preferred;
                self.rebuild_backdrop();
            }
        }
    }

    fn refresh_home_cards(&mut self) {
        let vehicle_is_selected = self.preview_vehicle == self.selected_vehicle;
        let scene_is_selected = self.preview_scene == self.selected_scene;
        let preview_scene_locked = !self.selected_vehicle.is_allowed_in(self.preview_scene);
        let active_pair_locked = !self.selected_vehicle.is_allowed_in(self.selected_scene);
        if let Some(home) = self.home_screen.as_mut() {
            home.refresh(
                self.preview_vehicle.config(),
                self.preview_scene.config(),
                vehicle_is_selected,
                scene_is_selected,
                preview_scene_locked,
                active_pair_locked,
            );
        }
    }

    fn on_selection_changed(&mut self) {
        let locked = !self.selected_vehicle.is_allowed_in(self.selected_scene);
        self.refresh_home_cards();
        match self.screen {
            AppScreen::Home => self.enter_home(),
            AppScreen::Playing => {
                if !locked {
                    self.start_run();
                }
            }
        }
    }

    fn spawn_selected_stage_and_vehicle(&mut self, with_fuel_pickups: bool) -> Vector2 {
        let scene_cfg = self.selected_scene.config();
        let vehicle_cfg = self.selected_vehicle.config();
        let is_water = scene_cfg.physics.is_water;

        if let Some(old_vehicle) = self.vehicle.take() {
            old_vehicle.despawn();
        }

        if let Some(terrain) = self.terrain.as_mut() {
            terrain.set_scene(scene_cfg);
        }

        if let Some(water) = self.water.as_mut() {
            water.set_active(is_water);
        }

        // Altitude wind bands are active only for Helicopter flying over Water.
        if let Some(wind) = self.wind.as_mut() {
            wind.configure(is_water && self.selected_vehicle == VehicleId::Helicopter);
        }

        self.fuel.reset(
            vehicle_cfg.physics.fuel_capacity,
            vehicle_cfg.physics.fuel_drain_idle,
            vehicle_cfg.physics.fuel_drain_throttle,
            scene_cfg.physics.fuel_interval_px,
        );
        self.coins.reset_run();

        let surface_y = if is_water {
            self.water
                .as_ref()
                .map(|w| w.sample_height(SPAWN_X))
                .unwrap_or(340.0)
        } else {
            (scene_cfg.physics.sample_height)(SPAWN_X)
        };

        let clearance = if is_water {
            match self.selected_vehicle {
                VehicleId::Boat => 16.0,
                VehicleId::Helicopter => 36.0,
                _ => 42.0,
            }
        } else {
            vehicle_cfg.physics.spawn_clearance_y
        };
        let spawn_pos = Vector2::new(SPAWN_X, surface_y - clearance);

        if let Some(mut world_root) = self.world_root.clone() {
            let vehicle = ActiveVehicle::spawn(
                &mut world_root,
                spawn_pos,
                vehicle_cfg,
                scene_cfg.physics.gravity_scale,
                is_water,
            );
            self.vehicle = Some(vehicle);

            if with_fuel_pickups {
                if is_water {
                    if let Some(water) = self.water.as_ref() {
                        self.fuel.update_pickups_with_surface(
                            &mut world_root,
                            SPAWN_X,
                            |x| water.sample_height(x),
                            true,
                        );
                        self.coins.update_pickups(
                            &mut world_root,
                            SPAWN_X,
                            |x| (scene_cfg.physics.sample_height)(x),
                            None,
                            scene_cfg.physics.fuel_interval_px,
                            true,
                        );
                    }
                } else {
                    self.fuel.update_pickups(
                        &mut world_root,
                        SPAWN_X,
                        scene_cfg.physics.sample_height,
                        scene_cfg.physics.sample_ceiling,
                    );
                    self.coins.update_pickups(
                        &mut world_root,
                        SPAWN_X,
                        |x| (scene_cfg.physics.sample_height)(x),
                        scene_cfg.physics.sample_ceiling,
                        scene_cfg.physics.fuel_interval_px,
                        false,
                    );
                }
            }
        }

        spawn_pos
    }

    fn enter_home(&mut self) {
        self.paused = false;
        self.set_tree_paused(false);
        self.screen = AppScreen::Home;
        self.distance_m = 0.0;
        self.score.reset();
        self.run_phase = RunPhase::Active;

        if let Some(audio) = self.audio.as_mut() {
            audio.stop_vehicle_loops();
        }

        let spawn_pos = self.spawn_selected_stage_and_vehicle(false);

        if let Some(camera) = self.camera.as_mut() {
            camera.snap_for_home(spawn_pos);
        }

        if let Some(hud) = self.hud.as_mut() {
            hud.clear_popups();
            hud.set_visible(false);
        }
        if let Some(modal) = self.pause_modal.as_mut() {
            modal.set_visible(false);
        }
        if let Some(go) = self.game_over_screen.as_mut() {
            go.hide();
        }

        let muted = self.audio.as_ref().map(|a| a.is_muted()).unwrap_or(false);
        self.preview_vehicle = self.selected_vehicle;
        self.preview_scene = self.selected_scene;
        self.refresh_home_cards();
        if let Some(home) = self.home_screen.as_mut() {
            home.set_total_coins(self.coins.total_coins());
            home.set_sound_muted(muted);
            home.set_visible(true);
        }
    }

    fn start_run(&mut self) {
        self.paused = false;
        self.set_tree_paused(false);
        self.screen = AppScreen::Playing;
        self.distance_m = 0.0;
        self.score.reset();
        self.run_phase = RunPhase::Active;

        if let Some(audio) = self.audio.as_mut() {
            audio.stop_vehicle_loops();
        }

        let spawn_pos = self.spawn_selected_stage_and_vehicle(true);

        if let Some(camera) = self.camera.as_mut() {
            camera.snap_for_play(spawn_pos);
        }

        if let Some(home) = self.home_screen.as_mut() {
            home.set_visible(false);
        }
        if let Some(modal) = self.pause_modal.as_mut() {
            modal.set_visible(false);
        }
        if let Some(go) = self.game_over_screen.as_mut() {
            go.hide();
        }

        if let Some(hud) = self.hud.as_mut() {
            hud.clear_popups();
            hud.set_visible(true);
            hud.update(
                0.0,
                self.fuel.ratio(),
                self.coins.run_coins(),
                self.score.score(),
                self.distance_m,
            );
        }
    }

    fn step_home(&mut self, dt: f32) {
        if self.input.just_pressed_confirm()
            && self.selected_vehicle.is_allowed_in(self.selected_scene)
        {
            self.start_run();
            return;
        }

        if let Some(water) = self.water.as_mut() {
            water.step(dt, SPAWN_X);
        }

        if let (Some(vehicle), Some(water)) = (self.vehicle.as_mut(), self.water.as_ref()) {
            vehicle.idle_step(dt, water);
            let pos = vehicle.chassis_position();
            if let Some(camera) = self.camera.as_mut() {
                camera.update_home(dt, pos);
            }
        }
    }

    fn step_playing(&mut self, dt: f32) {
        if self.input.just_pressed_back() {
            if self.run_phase == RunPhase::GameOverShown {
                self.on_game_over_continue();
            } else {
                self.toggle_pause();
            }
            return;
        }

        if self.paused {
            return;
        }

        match self.run_phase {
            RunPhase::CapturingPhoto { frames_waited } => {
                if frames_waited == 0 {
                    if let Some(hud) = self.hud.as_mut() {
                        hud.set_visible(false);
                    }
                    self.run_phase = RunPhase::CapturingPhoto { frames_waited: 1 };
                } else {
                    self.complete_photo_capture();
                }
                return;
            }
            RunPhase::GameOverShown => {
                if let Some(go) = self.game_over_screen.as_mut() {
                    go.update(dt);
                }
                if self.input.just_pressed_confirm() || self.input.just_pressed_restart(true) {
                    self.on_game_over_continue();
                }
                return;
            }
            _ => {}
        }

        if self.input.just_pressed_restart(false) {
            self.start_run();
            return;
        }

        let drive_input = self.input.poll_drive();

        if self.run_phase == RunPhase::Active {
            self.fuel.consume(dt, drive_input.gas || drive_input.brake);
        }

        let (pre_pos, pre_vel) = self
            .vehicle
            .as_ref()
            .map(|v| (v.chassis_position(), v.linear_velocity()))
            .unwrap_or((Vector2::new(SPAWN_X, 340.0), Vector2::ZERO));

        if let Some(water) = self.water.as_mut() {
            water.step(dt, pre_pos.x);
        }

        let current_water_y = self
            .water
            .as_ref()
            .map(|w| w.sample_height(pre_pos.x))
            .unwrap_or(340.0);

        // Apply hazardous water-relative altitude winds for Helicopter over Water.
        if let Some(wind) = self.wind.as_mut() {
            let (wind_force, wind_impulse, wind_torque) =
                wind.step(dt, pre_pos, pre_vel, current_water_y);
            if wind_force != Vector2::ZERO || wind_impulse != Vector2::ZERO || wind_torque != 0.0 {
                if let Some(vehicle) = self.vehicle.as_mut() {
                    vehicle.apply_external_wind(wind_force, wind_impulse, wind_torque);
                }
            }
        }

        let has_fuel = self.fuel.has_fuel();
        let events = match (self.vehicle.as_mut(), self.water.as_ref()) {
            (Some(v), Some(water)) => v.physics_step(dt, drive_input, has_fuel, water),
            _ => return,
        };

        if events.oar_splashed_now {
            if let Some(audio) = self.audio.as_mut() {
                audio.play_oar_splash();
            }
        }

        if events.flips_completed_now > 0 {
            let awards = self.score.record_flips(events.flips_completed_now);
            self.coins.add_coins((events.flips_completed_now as i64) * 1000);
            let combo = self.score.current_combo();
            if let Some(hud) = self.hud.as_mut() {
                for pts in awards {
                    hud.spawn_flip_popup(pts);
                }
            }
            if let Some(audio) = self.audio.as_mut() {
                audio.play_flip_score(combo);
            }
        }
        if events.landed_now {
            self.score.on_landed();
        }

        if events.crashed_now {
            self.run_phase = RunPhase::DriverCrashed { elapsed: 0.0 };
        }

        let (chassis_pos, focus_pos, vel, airborne, wheel_ratio, crashed) = match self.vehicle.as_ref()
        {
            Some(v) => (
                v.chassis_position(),
                v.focus_position(),
                v.linear_velocity(),
                v.is_airborne(),
                v.wheel_speed_ratio(),
                v.is_driver_detached(),
            ),
            None => return,
        };

        if let Some(audio) = self.audio.as_mut() {
            audio.update_drive_audio(
                dt,
                drive_input.gas || drive_input.lift_up,
                drive_input.brake,
                has_fuel,
                crashed,
                airborne,
                vel.x,
                wheel_ratio,
                self.selected_vehicle,
            );
        }

        let cur_dist = ((chassis_pos.x - SPAWN_X) / PIXELS_PER_METER).max(0.0);
        if cur_dist > self.distance_m {
            self.distance_m = cur_dist;
            self.score.update_distance(self.distance_m);
        }

        match &mut self.run_phase {
            RunPhase::Active => {
                if !self.fuel.has_fuel() {
                    self.run_phase = RunPhase::OutOfFuel {
                        elapsed: 0.0,
                        stop_hold: 0.0,
                    };
                }
            }
            RunPhase::OutOfFuel { elapsed, stop_hold } => {
                if self.fuel.has_fuel() {
                    self.run_phase = RunPhase::Active;
                } else {
                    *elapsed += dt;
                    if vel.length() < 18.0 {
                        *stop_hold += dt;
                    } else {
                        *stop_hold = 0.0;
                    }
                    if *stop_hold >= OUT_OF_FUEL_STOP_HOLD || *elapsed >= OUT_OF_FUEL_MAX_WAIT {
                        self.run_phase = RunPhase::CapturingPhoto { frames_waited: 0 };
                    }
                }
            }
            RunPhase::DriverCrashed { elapsed } => {
                *elapsed += dt;
                if *elapsed >= CRASH_PHOTO_DELAY {
                    self.run_phase = RunPhase::CapturingPhoto { frames_waited: 0 };
                }
            }
            RunPhase::CapturingPhoto { .. } | RunPhase::GameOverShown => {}
        }

        if let Some(terrain) = self.terrain.as_mut() {
            terrain.update_around(chassis_pos.x);
        }

        let scene_cfg = self.selected_scene.config();
        let mut collected_coins = Vec::new();
        if let Some(mut world_root) = self.world_root.clone() {
            if scene_cfg.physics.is_water {
                if let Some(water) = self.water.as_ref() {
                    self.fuel.update_pickups_with_surface(
                        &mut world_root,
                        chassis_pos.x,
                        |x| water.sample_height(x),
                        true,
                    );
                    collected_coins = self.coins.update_pickups(
                        &mut world_root,
                        chassis_pos.x,
                        |x| (scene_cfg.physics.sample_height)(x),
                        None,
                        scene_cfg.physics.fuel_interval_px,
                        true,
                    );
                }
            } else {
                self.fuel.update_pickups(
                    &mut world_root,
                    chassis_pos.x,
                    scene_cfg.physics.sample_height,
                    scene_cfg.physics.sample_ceiling,
                );
                collected_coins = self.coins.update_pickups(
                    &mut world_root,
                    chassis_pos.x,
                    |x| (scene_cfg.physics.sample_height)(x),
                    scene_cfg.physics.sample_ceiling,
                    scene_cfg.physics.fuel_interval_px,
                    false,
                );
            }
        }

        if let Some(&last_coin) = collected_coins.last() {
            if let Some(audio) = self.audio.as_mut() {
                audio.play_coin_pickup(last_coin);
            }
        }

        if let Some(camera) = self.camera.as_mut() {
            camera.update_play(dt, focus_pos, vel, airborne);
        }

        if let Some(hud) = self.hud.as_mut() {
            hud.update(
                dt,
                self.fuel.ratio(),
                self.coins.run_coins(),
                self.score.score(),
                self.distance_m,
            );
        }
    }

    fn complete_photo_capture(&mut self) {
        let photo = self
            .base()
            .get_viewport()
            .and_then(|vp| vp.get_texture())
            .and_then(|tex| tex.get_image());

        if let Some(audio) = self.audio.as_mut() {
            audio.stop_vehicle_loops();
            audio.play_shutter();
        }

        self.set_tree_paused(true);

        if let Some(go) = self.game_over_screen.as_mut() {
            go.show(photo, self.distance_m, self.score.score());
        }
        self.run_phase = RunPhase::GameOverShown;
    }
}
