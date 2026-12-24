use godot::classes::Input;
use godot::global::Key;
use godot::prelude::*;

#[derive(Default, Clone, Copy)]
pub struct DriveInput {
    pub gas: bool,
    pub brake: bool,
}

#[derive(Default)]
pub struct InputHandler {
    prev_restart: bool,
    prev_back: bool,
    prev_confirm: bool,
}

impl InputHandler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn poll_drive(&self) -> DriveInput {
        let input = Input::singleton();
        let gas = input.is_key_pressed(Key::D)
            || input.is_key_pressed(Key::RIGHT)
            || input.is_key_pressed(Key::W)
            || input.is_key_pressed(Key::UP);
        let brake = input.is_key_pressed(Key::A)
            || input.is_key_pressed(Key::LEFT)
            || input.is_key_pressed(Key::S)
            || input.is_key_pressed(Key::DOWN);

        DriveInput { gas, brake }
    }

    pub fn just_pressed_restart(&mut self, allow_space: bool) -> bool {
        let input = Input::singleton();
        let pressed =
            input.is_key_pressed(Key::R) || (allow_space && input.is_key_pressed(Key::SPACE));
        let triggered = pressed && !self.prev_restart;
        self.prev_restart = pressed;
        triggered
    }

    pub fn just_pressed_back(&mut self) -> bool {
        let input = Input::singleton();
        let pressed = input.is_key_pressed(Key::ESCAPE);
        let triggered = pressed && !self.prev_back;
        self.prev_back = pressed;
        triggered
    }

    pub fn just_pressed_confirm(&mut self) -> bool {
        let input = Input::singleton();
        let pressed = input.is_key_pressed(Key::ENTER) || input.is_key_pressed(Key::KP_ENTER);
        let triggered = pressed && !self.prev_confirm;
        self.prev_confirm = pressed;
        triggered
    }
}
