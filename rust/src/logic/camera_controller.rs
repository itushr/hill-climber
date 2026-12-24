use godot::classes::{Camera2D, Node2D};
use godot::prelude::*;

pub struct CameraController {
    camera: Gd<Camera2D>,
}

impl CameraController {
    pub fn new(parent: &mut Node2D) -> Self {
        let mut camera = Camera2D::new_alloc();
        camera.set_name("FollowCamera");
        camera.set_enabled(true);
        camera.set_zoom(Vector2::new(0.95, 0.95));
        parent.add_child(&camera);
        Self { camera }
    }

    pub fn snap_for_home(&mut self, vehicle_pos: Vector2) {
        self.camera.set_position(vehicle_pos + Vector2::new(25.0, 58.0));
        self.camera.set_zoom(Vector2::new(1.06, 1.06));
    }

    pub fn update_home(&mut self, dt: f32, vehicle_pos: Vector2) {
        let target = vehicle_pos + Vector2::new(25.0, 58.0);
        let cur = self.camera.get_position();
        self.camera
            .set_position(cur.lerp(target, (dt * 6.0).clamp(0.0, 1.0)));

        let cur_zoom = self.camera.get_zoom();
        let target_zoom = Vector2::new(1.06, 1.06);
        self.camera
            .set_zoom(cur_zoom.lerp(target_zoom, (dt * 4.0).clamp(0.0, 1.0)));
    }

    pub fn snap_for_play(&mut self, vehicle_pos: Vector2) {
        self.camera
            .set_position(vehicle_pos + Vector2::new(160.0, -40.0));
        self.camera.set_zoom(Vector2::new(0.9, 0.9));
    }

    pub fn update_play(
        &mut self,
        dt: f32,
        vehicle_pos: Vector2,
        vehicle_vel: Vector2,
        airborne: bool,
    ) {
        let look_ahead_x = 180.0 + (vehicle_vel.x * 0.25).clamp(-90.0, 260.0);
        let look_ahead_y = -45.0 + (vehicle_vel.y * 0.08).clamp(-80.0, 90.0);
        let target_pos = vehicle_pos + Vector2::new(look_ahead_x, look_ahead_y);

        let cur_pos = self.camera.get_position();
        let pos_alpha = (dt * 7.5).clamp(0.0, 1.0);
        self.camera.set_position(cur_pos.lerp(target_pos, pos_alpha));

        let speed_factor = (vehicle_vel.length() / 900.0).clamp(0.0, 1.0);
        let air_zoom = if airborne { 0.07 } else { 0.0 };
        let target_zoom_val = (0.92 - speed_factor * 0.18 - air_zoom).clamp(0.66, 0.94);
        let target_zoom = Vector2::new(target_zoom_val, target_zoom_val);
        let cur_zoom = self.camera.get_zoom();
        let zoom_alpha = (dt * 2.8).clamp(0.0, 1.0);
        self.camera.set_zoom(cur_zoom.lerp(target_zoom, zoom_alpha));
    }
}
