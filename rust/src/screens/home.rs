use godot::builtin::Side;
use godot::classes::{
    Button, CanvasLayer, Control, HBoxContainer, Label, Node2D, PanelContainer, Polygon2D,
    StyleBox, StyleBoxFlat, VBoxContainer,
    box_container::AlignmentMode,
    control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags},
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

use crate::scenes::SceneConfig;
use crate::vehicles::{VehicleConfig, build_vehicle_card_preview};

const PHOTO_W: f32 = 186.0;
const PHOTO_H: f32 = 120.0;
const PHOTO_FRAME_PAD: f32 = 6.0;
const CHANGE_BAR_H: f32 = 34.0;
const PLAY_BTN_W: f32 = 188.0;
const PLAY_BTN_H: f32 = 60.0;

pub struct HomeScreenCallbacks {
    pub on_prev_vehicle: Callable,
    pub on_next_vehicle: Callable,
    pub on_prev_scene: Callable,
    pub on_next_scene: Callable,
    pub on_play: Callable,
}

pub struct HomeScreen {
    layer: Gd<CanvasLayer>,
    vehicle_photo_stage: Gd<Node2D>,
    scene_photo_stage: Gd<Node2D>,
}

impl HomeScreen {
    pub fn new(parent: &mut Node2D, cb: HomeScreenCallbacks) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("HomeScreenLayer");
        layer.set_layer(20);

        let mut root = Control::new_alloc();
        root.set_name("HomeRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&root);

        // --- Bottom-Left: Two sharp-cornered photograph cards side by side ---
        let card_total_h = PHOTO_H + PHOTO_FRAME_PAD * 2.0 + CHANGE_BAR_H + 6.0;
        let card_total_w = PHOTO_W + PHOTO_FRAME_PAD * 2.0;

        let mut left_dock = HBoxContainer::new_alloc();
        left_dock.set_name("CardsDock");
        left_dock.set_anchors_preset(LayoutPreset::BOTTOM_LEFT);
        left_dock.set_offset(Side::LEFT, 28.0);
        left_dock.set_offset(Side::RIGHT, 28.0 + card_total_w * 2.0 + 18.0);
        left_dock.set_offset(Side::TOP, -(card_total_h + 24.0));
        left_dock.set_offset(Side::BOTTOM, -24.0);
        left_dock.add_theme_constant_override("separation", 18);
        left_dock.set_mouse_filter(MouseFilter::IGNORE);

        let (vehicle_card, vehicle_photo_stage) = build_photo_selector_card(
            "VehicleCard",
            "PrevVehicleBtn",
            "NextVehicleBtn",
            cb.on_prev_vehicle,
            cb.on_next_vehicle,
        );
        left_dock.add_child(&vehicle_card);

        let (scene_card, scene_photo_stage) = build_photo_selector_card(
            "SceneCard",
            "PrevSceneBtn",
            "NextSceneBtn",
            cb.on_prev_scene,
            cb.on_next_scene,
        );
        left_dock.add_child(&scene_card);

        root.add_child(&left_dock);

        // --- Bottom-Right: Tactile in-game PLAY button (not a card) ---
        let play_wrap = build_in_game_play_button(cb.on_play);
        root.add_child(&play_wrap);

        parent.add_child(&layer);

        Self {
            layer,
            vehicle_photo_stage,
            scene_photo_stage,
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.layer.set_visible(visible);
    }

    pub fn refresh(&mut self, vehicle: VehicleConfig, scene: SceneConfig) {
        clear_children(&mut self.vehicle_photo_stage);
        build_vehicle_card_preview(
            &mut self.vehicle_photo_stage,
            vehicle,
            Vector2::new(PHOTO_W, PHOTO_H),
        );

        clear_children(&mut self.scene_photo_stage);
        (scene.drawing.build_card_preview)(
            &mut self.scene_photo_stage,
            Vector2::new(PHOTO_W, PHOTO_H),
        );
    }
}

/// Builds a sharp-cornered photograph box with a flush `<  CHANGE  >` bar beneath it.
/// Left half clicks `on_prev`, right half clicks `on_next`. Zero extra text or stats.
fn build_photo_selector_card(
    card_name: &str,
    prev_btn_name: &str,
    next_btn_name: &str,
    on_prev: Callable,
    on_next: Callable,
) -> (Gd<VBoxContainer>, Gd<Node2D>) {
    let mut column = VBoxContainer::new_alloc();
    column.set_name(card_name);
    column.add_theme_constant_override("separation", 4);

    // Sharp-cornered white photograph frame (0px corner radius).
    let mut frame = PanelContainer::new_alloc();
    frame.set_name("PhotoFrame");
    let frame_w = PHOTO_W + PHOTO_FRAME_PAD * 2.0;
    let frame_h = PHOTO_H + PHOTO_FRAME_PAD * 2.0;
    frame.set_custom_minimum_size(Vector2::new(frame_w, frame_h));

    let mut frame_style = StyleBoxFlat::new_gd();
    frame_style.set_bg_color(Color::WHITE);
    frame_style.set_border_color(Color::from_rgba(0.10, 0.10, 0.10, 1.0));
    frame_style.set_border_width_all(2);
    frame_style.set_corner_radius_all(0);
    frame_style.set_content_margin_all(PHOTO_FRAME_PAD);
    frame.add_theme_stylebox_override("panel", &frame_style.upcast::<StyleBox>());

    // Clipped sharp-cornered inner photograph viewport.
    let mut clip = Control::new_alloc();
    clip.set_name("PhotoClip");
    clip.set_clip_contents(true);
    clip.set_custom_minimum_size(Vector2::new(PHOTO_W, PHOTO_H));

    let mut stage = Node2D::new_alloc();
    stage.set_name("PhotoStage");
    clip.add_child(&stage);
    frame.add_child(&clip);
    column.add_child(&frame);

    // Sharp-cornered split-clickable `<   CHANGE   >` bar directly beneath the photograph.
    let mut bar_wrap = Control::new_alloc();
    bar_wrap.set_name("ChangeBar");
    bar_wrap.set_custom_minimum_size(Vector2::new(frame_w, CHANGE_BAR_H));

    let mut halves = HBoxContainer::new_alloc();
    halves.set_anchors_preset(LayoutPreset::FULL_RECT);
    halves.add_theme_constant_override("separation", 0);

    let left_btn = make_change_half_button(prev_btn_name, "  <", HorizontalAlignment::LEFT, on_prev);
    let right_btn =
        make_change_half_button(next_btn_name, ">  ", HorizontalAlignment::RIGHT, on_next);
    halves.add_child(&left_btn);
    halves.add_child(&right_btn);
    bar_wrap.add_child(&halves);

    // Centered "CHANGE" text layered non-interactively over the two clickable halves.
    let mut change_lbl = Label::new_alloc();
    change_lbl.set_name("ChangeLabel");
    change_lbl.set_anchors_preset(LayoutPreset::FULL_RECT);
    change_lbl.set_text("CHANGE");
    change_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
    change_lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    change_lbl.set_mouse_filter(MouseFilter::IGNORE);
    change_lbl.add_theme_font_size_override("font_size", 13);
    change_lbl.add_theme_color_override("font_color", Color::BLACK);
    bar_wrap.add_child(&change_lbl);

    // Outer sharp border around the entire CHANGE bar so it reads as one crisp button.
    let mut border_overlay = PanelContainer::new_alloc();
    border_overlay.set_anchors_preset(LayoutPreset::FULL_RECT);
    border_overlay.set_mouse_filter(MouseFilter::IGNORE);
    let mut border_style = StyleBoxFlat::new_gd();
    border_style.set_bg_color(Color::from_rgba(0.0, 0.0, 0.0, 0.0));
    border_style.set_border_color(Color::from_rgba(0.10, 0.10, 0.10, 1.0));
    border_style.set_border_width_all(2);
    border_style.set_corner_radius_all(0);
    border_overlay.add_theme_stylebox_override("panel", &border_style.upcast::<StyleBox>());
    bar_wrap.add_child(&border_overlay);

    column.add_child(&bar_wrap);

    (column, stage)
}

fn make_change_half_button(
    name: &str,
    arrow_text: &str,
    align: HorizontalAlignment,
    on_press: Callable,
) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_name(name);
    btn.set_text(arrow_text);
    btn.set_text_alignment(align);
    btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    btn.set_v_size_flags(SizeFlags::EXPAND_FILL);
    btn.set_focus_mode(FocusMode::NONE);
    btn.add_theme_font_size_override("font_size", 16);
    btn.add_theme_color_override("font_color", Color::BLACK);
    btn.add_theme_color_override("font_hover_color", Color::BLACK);
    btn.add_theme_color_override("font_pressed_color", Color::WHITE);

    let normal = make_sharp_style(Color::WHITE, 0, Color::BLACK, 2.0);
    let hover = make_sharp_style(Color::from_rgba(0.88, 0.87, 0.84, 1.0), 0, Color::BLACK, 2.0);
    let pressed = make_sharp_style(Color::BLACK, 0, Color::BLACK, 2.0);

    btn.add_theme_stylebox_override("normal", &normal.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("hover", &hover.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("pressed", &pressed.upcast::<StyleBox>());

    btn.connect("pressed", &on_press);
    btn
}

/// Builds a crisp, tactile in-game PLAY button anchored at the bottom-right edge.
fn build_in_game_play_button(on_play: Callable) -> Gd<Control> {
    let mut wrap = Control::new_alloc();
    wrap.set_name("PlayButtonAnchor");
    wrap.set_anchors_preset(LayoutPreset::BOTTOM_RIGHT);
    wrap.set_offset(Side::LEFT, -(PLAY_BTN_W + 28.0));
    wrap.set_offset(Side::RIGHT, -28.0);
    wrap.set_offset(Side::TOP, -(PLAY_BTN_H + 24.0));
    wrap.set_offset(Side::BOTTOM, -24.0);

    let mut btn = Button::new_alloc();
    btn.set_name("PlayButton");
    btn.set_anchors_preset(LayoutPreset::FULL_RECT);
    btn.set_focus_mode(FocusMode::NONE);
    btn.set_text("");

    let mut normal = StyleBoxFlat::new_gd();
    normal.set_bg_color(Color::WHITE);
    normal.set_border_color(Color::from_rgba(0.68, 0.67, 0.64, 1.0));
    normal.set_border_width(Side::LEFT, 2);
    normal.set_border_width(Side::TOP, 2);
    normal.set_border_width(Side::RIGHT, 2);
    normal.set_border_width(Side::BOTTOM, 6);
    normal.set_corner_radius_all(6);

    let mut hover = StyleBoxFlat::new_gd();
    hover.set_bg_color(Color::from_rgba(0.92, 0.91, 0.88, 1.0));
    hover.set_border_color(Color::from_rgba(0.55, 0.54, 0.50, 1.0));
    hover.set_border_width(Side::LEFT, 2);
    hover.set_border_width(Side::TOP, 2);
    hover.set_border_width(Side::RIGHT, 2);
    hover.set_border_width(Side::BOTTOM, 6);
    hover.set_corner_radius_all(6);

    let mut pressed = StyleBoxFlat::new_gd();
    pressed.set_bg_color(Color::from_rgba(0.82, 0.81, 0.78, 1.0));
    pressed.set_border_color(Color::from_rgba(0.45, 0.44, 0.41, 1.0));
    pressed.set_border_width(Side::LEFT, 2);
    pressed.set_border_width(Side::TOP, 4);
    pressed.set_border_width(Side::RIGHT, 2);
    pressed.set_border_width(Side::BOTTOM, 2);
    pressed.set_corner_radius_all(6);

    btn.add_theme_stylebox_override("normal", &normal.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("hover", &hover.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("pressed", &pressed.upcast::<StyleBox>());
    btn.connect("pressed", &on_play);

    // Drawn vector play triangle + crisp PLAY text centered inside the button.
    let mut inner = HBoxContainer::new_alloc();
    inner.set_anchors_preset(LayoutPreset::FULL_RECT);
    inner.set_alignment(AlignmentMode::CENTER);
    inner.add_theme_constant_override("separation", 12);
    inner.set_mouse_filter(MouseFilter::IGNORE);

    let mut icon_slot = Control::new_alloc();
    icon_slot.set_custom_minimum_size(Vector2::new(20.0, 22.0));
    icon_slot.set_v_size_flags(SizeFlags::SHRINK_CENTER);
    icon_slot.set_mouse_filter(MouseFilter::IGNORE);

    let mut tri = Polygon2D::new_alloc();
    tri.set_color(Color::BLACK);
    tri.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(2.0, 2.0),
        Vector2::new(19.0, 11.0),
        Vector2::new(2.0, 20.0),
    ]));
    icon_slot.add_child(&tri);
    inner.add_child(&icon_slot);

    let mut lbl = Label::new_alloc();
    lbl.set_text("PLAY");
    lbl.set_v_size_flags(SizeFlags::SHRINK_CENTER);
    lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    lbl.set_mouse_filter(MouseFilter::IGNORE);
    lbl.add_theme_font_size_override("font_size", 26);
    lbl.add_theme_color_override("font_color", Color::BLACK);
    inner.add_child(&lbl);

    btn.add_child(&inner);
    wrap.add_child(&btn);
    wrap
}

fn make_sharp_style(bg: Color, border_w: i32, border_col: Color, pad: f32) -> Gd<StyleBoxFlat> {
    let mut sb = StyleBoxFlat::new_gd();
    sb.set_bg_color(bg);
    sb.set_border_color(border_col);
    sb.set_border_width_all(border_w);
    sb.set_corner_radius_all(0);
    sb.set_content_margin_all(pad);
    sb
}

fn clear_children(node: &mut Gd<Node2D>) {
    let count = node.get_child_count();
    for i in (0..count).rev() {
        if let Some(mut child) = node.get_child(i) {
            node.remove_child(&child);
            child.queue_free();
        }
    }
}
