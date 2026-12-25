use godot::classes::{
    CanvasLayer, CenterContainer, ColorRect, Label, Node2D, PanelContainer, StyleBox, StyleBoxFlat,
    VBoxContainer,
    box_container::AlignmentMode,
    control::LayoutPreset,
    node::ProcessMode,
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::make_tactile_button;

pub struct PauseModalCallbacks {
    pub on_resume: Callable,
    pub on_restart: Callable,
    pub on_home: Callable,
}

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

        let mut dim = ColorRect::new_alloc();
        dim.set_anchors_preset(LayoutPreset::FULL_RECT);
        dim.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.48));
        layer.add_child(&dim);

        let mut center = CenterContainer::new_alloc();
        center.set_name("PauseCenter");
        center.set_anchors_preset(LayoutPreset::FULL_RECT);

        let mut panel = PanelContainer::new_alloc();
        panel.set_name("PausePanel");
        panel.set_custom_minimum_size(Vector2::new(300.0, 290.0));

        let mut panel_style = StyleBoxFlat::new_gd();
        panel_style.set_bg_color(Color::from_rgba(0.95, 0.94, 0.91, 1.0));
        panel_style.set_border_color(Color::BLACK);
        panel_style.set_border_width_all(3);
        panel_style.set_corner_radius_all(0);
        panel_style.set_content_margin_all(26.0);
        panel_style.set_shadow_color(Color::from_rgba(0.0, 0.0, 0.0, 0.35));
        panel_style.set_shadow_size(14);
        panel.add_theme_stylebox_override("panel", &panel_style.upcast::<StyleBox>());

        let mut vbox = VBoxContainer::new_alloc();
        vbox.set_alignment(AlignmentMode::CENTER);
        vbox.add_theme_constant_override("separation", 14);

        let mut heading = Label::new_alloc();
        heading.set_text("PAUSED");
        heading.set_horizontal_alignment(HorizontalAlignment::CENTER);
        heading.add_theme_font_size_override("font_size", 28);
        heading.add_theme_color_override("font_color", Color::BLACK);
        vbox.add_child(&heading);

        let resume_btn = make_tactile_button("ResumeButton", "Resume", 230.0, 50.0, 20, cb.on_resume);
        let restart_btn =
            make_tactile_button("RestartButton", "Restart", 230.0, 50.0, 20, cb.on_restart);
        let home_btn = make_tactile_button("HomeButton", "Home", 230.0, 50.0, 20, cb.on_home);

        vbox.add_child(&resume_btn);
        vbox.add_child(&restart_btn);
        vbox.add_child(&home_btn);

        panel.add_child(&vbox);
        center.add_child(&panel);
        layer.add_child(&center);
        parent.add_child(&layer);

        Self { layer }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.layer.set_visible(visible);
    }
}
