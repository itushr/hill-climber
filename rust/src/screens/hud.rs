use godot::builtin::Side;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, Label, Node2D, StyleBox, StyleBoxEmpty,
    box_container::AlignmentMode,
    control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags},
    node::ProcessMode,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

use crate::logic::fuel_system::build_jerrycan_visual;

const FUEL_BAR_WIDTH: f32 = 220.0;
const POPUP_LIFETIME: f32 = 1.15;

struct FloatingPopup {
    label: Gd<Label>,
    age: f32,
}

/// Minimal in-game HUD:
/// - Top-left: black-and-white fuel tank symbol + capacity bar.
/// - Top-right: score (left of distance), distance ("xyz m"), and transparent borderless
///   pause button (right of distance), all with crisp white text-borders.
/// - Center-top floating `+score` popups on flips.
pub struct GameplayHud {
    layer: Gd<CanvasLayer>,
    popup_root: Gd<Control>,
    fuel_fill: Gd<ColorRect>,
    score_label: Gd<Label>,
    distance_label: Gd<Label>,
    popups: Vec<FloatingPopup>,
}

impl GameplayHud {
    pub fn new(parent: &mut Node2D, on_pause: Callable) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("HudLayer");
        layer.set_layer(10);
        layer.set_process_mode(ProcessMode::ALWAYS);

        // Top-left: black-and-white fuel tank symbol + fuel capacity progress bar.
        let mut fuel_icon = Node2D::new_alloc();
        fuel_icon.set_name("FuelHudIcon");
        fuel_icon.set_position(Vector2::new(36.0, 32.0));
        fuel_icon.set_scale(Vector2::new(0.75, 0.75));
        build_jerrycan_visual(&mut fuel_icon);
        layer.add_child(&fuel_icon);

        let mut fuel_outer_white = ColorRect::new_alloc();
        fuel_outer_white.set_position(Vector2::new(60.0, 20.0));
        fuel_outer_white.set_size(Vector2::new(FUEL_BAR_WIDTH + 8.0, 24.0));
        fuel_outer_white.set_color(Color::WHITE);
        layer.add_child(&fuel_outer_white);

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

        // Top-right row: [Score]   [Distance]   [Transparent Pause Button]
        let mut top_right = HBoxContainer::new_alloc();
        top_right.set_name("TopRightBar");
        top_right.set_anchors_preset(LayoutPreset::TOP_RIGHT);
        top_right.set_offset(Side::LEFT, -420.0);
        top_right.set_offset(Side::TOP, 14.0);
        top_right.set_offset(Side::RIGHT, -18.0);
        top_right.set_offset(Side::BOTTOM, 58.0);
        top_right.set_alignment(AlignmentMode::END);
        top_right.add_theme_constant_override("separation", 22);
        top_right.set_mouse_filter(MouseFilter::IGNORE);

        let mut score_label = Label::new_alloc();
        score_label.set_name("ScoreLabel");
        score_label.set_text("0");
        score_label.set_vertical_alignment(VerticalAlignment::CENTER);
        score_label.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        score_label.add_theme_font_size_override("font_size", 25);
        score_label.add_theme_color_override("font_color", Color::BLACK);
        score_label.add_theme_color_override("font_outline_color", Color::WHITE);
        score_label.add_theme_constant_override("outline_size", 4);
        top_right.add_child(&score_label);

        let mut distance_label = Label::new_alloc();
        distance_label.set_name("DistanceLabel");
        distance_label.set_text("0 m");
        distance_label.set_vertical_alignment(VerticalAlignment::CENTER);
        distance_label.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        distance_label.add_theme_font_size_override("font_size", 25);
        distance_label.add_theme_color_override("font_color", Color::BLACK);
        distance_label.add_theme_color_override("font_outline_color", Color::WHITE);
        distance_label.add_theme_constant_override("outline_size", 4);
        top_right.add_child(&distance_label);

        let pause_btn = build_transparent_pause_button(on_pause);
        top_right.add_child(&pause_btn);

        layer.add_child(&top_right);

        // Fullscreen container for floating `+score` flip popups.
        let mut popup_root = Control::new_alloc();
        popup_root.set_name("FlipPopupRoot");
        popup_root.set_anchors_preset(LayoutPreset::FULL_RECT);
        popup_root.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&popup_root);

        parent.add_child(&layer);

        Self {
            layer,
            popup_root,
            fuel_fill,
            score_label,
            distance_label,
            popups: Vec::new(),
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.layer.set_visible(visible);
    }

    pub fn clear_popups(&mut self) {
        for mut popup in self.popups.drain(..) {
            popup.label.queue_free();
        }
    }

    pub fn spawn_flip_popup(&mut self, points: i32) {
        let mut lbl = Label::new_alloc();
        lbl.set_name("FlipScorePopup");
        lbl.set_anchors_preset(LayoutPreset::CENTER_TOP);
        let stack_offset = (self.popups.len() as f32) * 34.0;
        lbl.set_offset(Side::LEFT, -120.0);
        lbl.set_offset(Side::RIGHT, 120.0);
        lbl.set_offset(Side::TOP, 96.0 + stack_offset);
        lbl.set_offset(Side::BOTTOM, 140.0 + stack_offset);
        lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
        lbl.set_text(&format!("+{points}"));
        lbl.set_mouse_filter(MouseFilter::IGNORE);
        lbl.add_theme_font_size_override("font_size", 30);
        lbl.add_theme_color_override("font_color", Color::BLACK);
        lbl.add_theme_color_override("font_outline_color", Color::WHITE);
        lbl.add_theme_constant_override("outline_size", 5);

        self.popup_root.add_child(&lbl);
        self.popups.push(FloatingPopup {
            label: lbl,
            age: 0.0,
        });
    }

    pub fn update(&mut self, dt: f32, fuel_ratio: f32, score: i32, distance_m: f32) {
        self.score_label.set_text(&format!("{score}"));
        self.distance_label.set_text(&format!("{distance_m:.0} m"));
        self.fuel_fill
            .set_size(Vector2::new(FUEL_BAR_WIDTH * fuel_ratio.clamp(0.0, 1.0), 16.0));

        let mut i = 0;
        while i < self.popups.len() {
            self.popups[i].age += dt;
            let age = self.popups[i].age;
            if age >= POPUP_LIFETIME {
                let mut done = self.popups.remove(i);
                done.label.queue_free();
            } else {
                let top = self.popups[i].label.get_offset(Side::TOP) - 42.0 * dt;
                let bottom = self.popups[i].label.get_offset(Side::BOTTOM) - 42.0 * dt;
                self.popups[i].label.set_offset(Side::TOP, top);
                self.popups[i].label.set_offset(Side::BOTTOM, bottom);

                let fade = (1.0 - (age / POPUP_LIFETIME).powf(2.0)).clamp(0.0, 1.0);
                self.popups[i]
                    .label
                    .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, fade));
                i += 1;
            }
        }
    }
}

/// Transparent, borderless pause button with crisp white-outlined black pause bars.
fn build_transparent_pause_button(on_pause: Callable) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_name("PauseButton");
    btn.set_text("");
    btn.set_flat(true);
    btn.set_custom_minimum_size(Vector2::new(36.0, 36.0));
    btn.set_v_size_flags(SizeFlags::SHRINK_CENTER);
    btn.set_focus_mode(FocusMode::NONE);

    let empty = StyleBoxEmpty::new_gd().upcast::<StyleBox>();
    btn.add_theme_stylebox_override("normal", &empty);
    btn.add_theme_stylebox_override("hover", &empty);
    btn.add_theme_stylebox_override("pressed", &empty);
    btn.add_theme_stylebox_override("focus", &empty);
    btn.connect("pressed", &on_pause);

    // Two vertical pause bars, each with a crisp white outline matching Score & Distance borders.
    for x in [9.0_f32, 21.0_f32] {
        let mut outline = ColorRect::new_alloc();
        outline.set_position(Vector2::new(x - 2.0, 6.0));
        outline.set_size(Vector2::new(9.0, 24.0));
        outline.set_color(Color::WHITE);
        outline.set_mouse_filter(MouseFilter::IGNORE);
        btn.add_child(&outline);

        let mut bar = ColorRect::new_alloc();
        bar.set_position(Vector2::new(x, 8.0));
        bar.set_size(Vector2::new(5.0, 20.0));
        bar.set_color(Color::BLACK);
        bar.set_mouse_filter(MouseFilter::IGNORE);
        btn.add_child(&bar);
    }

    btn
}
