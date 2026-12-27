use godot::classes::{
    CanvasLayer, CenterContainer, Label, Node2D, VBoxContainer,
    box_container::AlignmentMode,
    control::{LayoutPreset, MouseFilter},
    node::ProcessMode,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use crate::logic::coin_system::build_bold_ui_font;

use super::ui_components::{add_milky_blur_backdrop, build_ornate_button};

pub struct PauseModalCallbacks {
    pub on_resume: Callable,
    pub on_restart: Callable,
    pub on_home: Callable,
}

/// Borderless, background-free Pause overlay floating directly over a full-screen
/// milky blurred backdrop with ornate game buttons for Resume, Restart, and Home.
pub struct PauseModal {
    layer: Gd<CanvasLayer>,
}

impl PauseModal {
    pub fn new(parent: &mut Node2D, cb: PauseModalCallbacks) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("PauseModalLayer");
        layer.set_layer(30);
        layer.set_process_mode(ProcessMode::ALWAYS);
        layer.set_visible(false);

        let _backdrop = add_milky_blur_backdrop(&mut layer);

        let mut center = CenterContainer::new_alloc();
        center.set_name("PauseCenter");
        center.set_anchors_preset(LayoutPreset::FULL_RECT);
        center.set_mouse_filter(MouseFilter::IGNORE);

        // Inner modal has NO background box and NO border — buttons float cleanly on the milky blur.
        let mut vbox = VBoxContainer::new_alloc();
        vbox.set_name("PausePanel");
        vbox.set_alignment(AlignmentMode::CENTER);
        vbox.add_theme_constant_override("separation", 18);
        vbox.set_mouse_filter(MouseFilter::IGNORE);

        let bold_font = build_bold_ui_font();
        let mut heading = Label::new_alloc();
        heading.set_text("PAUSED");
        heading.set_horizontal_alignment(HorizontalAlignment::CENTER);
        heading.set_mouse_filter(MouseFilter::IGNORE);
        heading.add_theme_font_override("font", &bold_font);
        heading.add_theme_font_size_override("font_size", 32);
        heading.add_theme_color_override("font_color", Color::BLACK);
        heading.add_theme_color_override("font_outline_color", Color::WHITE);
        heading.add_theme_constant_override("outline_size", 5);
        vbox.add_child(&heading);

        let resume_btn =
            build_ornate_button("ResumeButton", "Resume", 260.0, 62.0, 23, cb.on_resume);
        let restart_btn =
            build_ornate_button("RestartButton", "Restart", 260.0, 62.0, 23, cb.on_restart);
        let home_btn = build_ornate_button("HomeButton", "Home", 260.0, 62.0, 23, cb.on_home);

        vbox.add_child(&resume_btn);
        vbox.add_child(&restart_btn);
        vbox.add_child(&home_btn);

        center.add_child(&vbox);
        layer.add_child(&center);
        parent.add_child(&layer);

        Self { layer }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.layer.set_visible(visible);
    }
}
