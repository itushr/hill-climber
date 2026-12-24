use godot::builtin::Side;
use godot::classes::{CanvasLayer, ColorRect, Label, Node2D, control::LayoutPreset};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use crate::logic::fuel_system::build_jerrycan_visual;

const FUEL_BAR_WIDTH: f32 = 220.0;

/// Minimal in-game HUD: top-left black-and-white fuel tank symbol + capacity bar,
/// top-right distance ("xyz m"), nothing else.
pub struct GameplayHud {
    layer: Gd<CanvasLayer>,
    fuel_fill: Gd<ColorRect>,
    distance_label: Gd<Label>,
}

impl GameplayHud {
    pub fn new(parent: &mut Node2D) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("HudLayer");
        layer.set_layer(10);

        // Top-left: black-and-white fuel tank symbol + fuel capacity progress bar.
        let mut fuel_icon = Node2D::new_alloc();
        fuel_icon.set_name("FuelHudIcon");
        fuel_icon.set_position(Vector2::new(36.0, 32.0));
        fuel_icon.set_scale(Vector2::new(0.75, 0.75));
        build_jerrycan_visual(&mut fuel_icon);
        layer.add_child(&fuel_icon);

        let mut fuel_border = ColorRect::new_alloc();
        fuel_border.set_position(Vector2::new(62.0, 22.0));
        fuel_border.set_size(Vector2::new(FUEL_BAR_WIDTH + 4.0, 20.0));
        fuel_border.set_color(Color::BLACK);
        layer.add_child(&fuel_border);

        let mut fuel_track = ColorRect::new_alloc();
        fuel_track.set_position(Vector2::new(64.0, 24.0));
        fuel_track.set_size(Vector2::new(FUEL_BAR_WIDTH, 16.0));
        fuel_track.set_color(Color::WHITE);
        layer.add_child(&fuel_track);

        let mut fuel_fill = ColorRect::new_alloc();
        fuel_fill.set_position(Vector2::new(64.0, 24.0));
        fuel_fill.set_size(Vector2::new(FUEL_BAR_WIDTH, 16.0));
        fuel_fill.set_color(Color::BLACK);
        layer.add_child(&fuel_fill);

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
        layer.add_child(&distance_label);

        parent.add_child(&layer);

        Self {
            layer,
            fuel_fill,
            distance_label,
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.layer.set_visible(visible);
    }

    pub fn update(&mut self, fuel_ratio: f32, distance_m: f32) {
        self.distance_label.set_text(&format!("{distance_m:.0} m"));
        self.fuel_fill
            .set_size(Vector2::new(FUEL_BAR_WIDTH * fuel_ratio.clamp(0.0, 1.0), 16.0));
    }
}
