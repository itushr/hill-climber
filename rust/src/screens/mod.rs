pub mod game_over;
pub mod home;
pub mod hud;
pub mod pause_modal;

use godot::builtin::Side;
use godot::classes::{
    Button, StyleBox, StyleBoxFlat,
    control::FocusMode,
};
use godot::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppScreen {
    Home,
    Playing,
}

/// Shared tactile beveled game-button builder used by Pause modal and Game Over buttons.
pub fn make_tactile_button(
    name: &str,
    text: &str,
    width: f32,
    height: f32,
    font_size: i32,
    on_press: Callable,
) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_name(name);
    btn.set_text(text);
    btn.set_custom_minimum_size(Vector2::new(width, height));
    btn.set_focus_mode(FocusMode::NONE);
    btn.add_theme_font_size_override("font_size", font_size);
    btn.add_theme_color_override("font_color", Color::BLACK);
    btn.add_theme_color_override("font_hover_color", Color::BLACK);
    btn.add_theme_color_override("font_pressed_color", Color::BLACK);

    let mut normal = StyleBoxFlat::new_gd();
    normal.set_bg_color(Color::WHITE);
    normal.set_border_color(Color::from_rgba(0.12, 0.12, 0.12, 1.0));
    normal.set_border_width(Side::LEFT, 2);
    normal.set_border_width(Side::TOP, 2);
    normal.set_border_width(Side::RIGHT, 2);
    normal.set_border_width(Side::BOTTOM, 5);
    normal.set_corner_radius_all(6);

    let mut hover = StyleBoxFlat::new_gd();
    hover.set_bg_color(Color::from_rgba(0.91, 0.90, 0.87, 1.0));
    hover.set_border_color(Color::BLACK);
    hover.set_border_width(Side::LEFT, 2);
    hover.set_border_width(Side::TOP, 2);
    hover.set_border_width(Side::RIGHT, 2);
    hover.set_border_width(Side::BOTTOM, 5);
    hover.set_corner_radius_all(6);

    let mut pressed = StyleBoxFlat::new_gd();
    pressed.set_bg_color(Color::from_rgba(0.82, 0.81, 0.78, 1.0));
    pressed.set_border_color(Color::BLACK);
    pressed.set_border_width(Side::LEFT, 2);
    pressed.set_border_width(Side::TOP, 4);
    pressed.set_border_width(Side::RIGHT, 2);
    pressed.set_border_width(Side::BOTTOM, 2);
    pressed.set_corner_radius_all(6);

    btn.add_theme_stylebox_override("normal", &normal.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("hover", &hover.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("pressed", &pressed.upcast::<StyleBox>());

    btn.connect("pressed", &on_press);
    btn
}
