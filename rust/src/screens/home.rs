use std::f32::consts::PI;

use godot::builtin::Side;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, Label, Line2D, Node2D, PanelContainer,
    Polygon2D, StyleBox, StyleBoxFlat, VBoxContainer,
    box_container::AlignmentMode,
    control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags},
};
use godot::global::VerticalAlignment;
use godot::prelude::*;

use crate::logic::coin_system::{build_bold_ui_font, build_hud_coin_icon};
use crate::scenes::SceneConfig;
use crate::vehicles::{VehicleConfig, build_vehicle_card_preview, circle_points};

const PHOTO_W: f32 = 186.0;
const PHOTO_H: f32 = 120.0;
const PHOTO_FRAME_PAD: f32 = 6.0;
const CHANGE_ROW_H: f32 = 36.0;
const ARROW_BTN_W: f32 = 38.0;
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
    scene_lock_overlay: Gd<Control>,
    play_button: Gd<Button>,
    coins_label: Gd<Label>,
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
        let card_total_h = PHOTO_H + PHOTO_FRAME_PAD * 2.0 + CHANGE_ROW_H + 6.0;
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

        let (vehicle_card, vehicle_photo_stage, _unused_lock) = build_photo_selector_card(
            "VehicleCard",
            "PrevVehicleBtn",
            "ChangeVehicleBtn",
            "NextVehicleBtn",
            false,
            cb.on_prev_vehicle,
            cb.on_next_vehicle,
        );
        left_dock.add_child(&vehicle_card);

        let (scene_card, scene_photo_stage, scene_lock_overlay) = build_photo_selector_card(
            "SceneCard",
            "PrevSceneBtn",
            "ChangeSceneBtn",
            "NextSceneBtn",
            true,
            cb.on_prev_scene,
            cb.on_next_scene,
        );
        left_dock.add_child(&scene_card);

        root.add_child(&left_dock);

        // --- Top-Right: Persistent total coins saved in local storage ---
        let bold_font = build_bold_ui_font();
        let mut coins_bar = HBoxContainer::new_alloc();
        coins_bar.set_name("HomeCoinsBar");
        coins_bar.set_anchors_preset(LayoutPreset::TOP_RIGHT);
        coins_bar.set_offset(Side::LEFT, -320.0);
        coins_bar.set_offset(Side::TOP, 16.0);
        coins_bar.set_offset(Side::RIGHT, -26.0);
        coins_bar.set_offset(Side::BOTTOM, 56.0);
        coins_bar.set_alignment(AlignmentMode::END);
        coins_bar.add_theme_constant_override("separation", 8);
        coins_bar.set_mouse_filter(MouseFilter::IGNORE);

        let mut coin_slot = Control::new_alloc();
        coin_slot.set_custom_minimum_size(Vector2::new(28.0, 28.0));
        coin_slot.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        coin_slot.set_mouse_filter(MouseFilter::IGNORE);
        let mut coin_icon = Node2D::new_alloc();
        coin_icon.set_position(Vector2::new(14.0, 14.0));
        build_hud_coin_icon(&mut coin_icon, 11.5);
        coin_slot.add_child(&coin_icon);
        coins_bar.add_child(&coin_slot);

        let mut coins_label = Label::new_alloc();
        coins_label.set_name("HomeCoinsLabel");
        coins_label.set_text("0");
        coins_label.set_vertical_alignment(VerticalAlignment::CENTER);
        coins_label.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        coins_label.add_theme_font_override("font", &bold_font);
        coins_label.add_theme_font_size_override("font_size", 28);
        coins_label.add_theme_color_override("font_color", Color::BLACK);
        coins_label.add_theme_color_override("font_outline_color", Color::WHITE);
        coins_label.add_theme_constant_override("outline_size", 5);
        coins_bar.add_child(&coins_label);
        root.add_child(&coins_bar);

        // --- Bottom-Right: Tactile in-game PLAY button ---
        let (play_wrap, play_button) = build_in_game_play_button(cb.on_play);
        root.add_child(&play_wrap);

        parent.add_child(&layer);

        Self {
            layer,
            vehicle_photo_stage,
            scene_photo_stage,
            scene_lock_overlay,
            play_button,
            coins_label,
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.layer.set_visible(visible);
    }

    pub fn set_total_coins(&mut self, total: i64) {
        self.coins_label.set_text(&format!("{total}"));
    }

    pub fn refresh(&mut self, vehicle: VehicleConfig, scene: SceneConfig, scene_locked: bool) {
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

        self.scene_lock_overlay.set_visible(scene_locked);
        self.play_button.set_disabled(scene_locked);
        self.play_button.set_modulate(if scene_locked {
            Color::from_rgba(1.0, 1.0, 1.0, 0.42)
        } else {
            Color::WHITE
        });
    }
}

/// Builds a sharp-cornered photograph box with three distinct sharp-cornered buttons below:
/// [Left Vector Arrow]  [CHANGE]  [Right Vector Arrow]
fn build_photo_selector_card(
    card_name: &str,
    prev_btn_name: &str,
    change_btn_name: &str,
    next_btn_name: &str,
    with_lock_overlay: bool,
    on_prev: Callable,
    on_next: Callable,
) -> (Gd<VBoxContainer>, Gd<Node2D>, Gd<Control>) {
    let mut column = VBoxContainer::new_alloc();
    column.set_name(card_name);
    column.add_theme_constant_override("separation", 5);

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

    let mut clip = Control::new_alloc();
    clip.set_name("PhotoClip");
    clip.set_clip_contents(true);
    clip.set_custom_minimum_size(Vector2::new(PHOTO_W, PHOTO_H));

    let mut stage = Node2D::new_alloc();
    stage.set_name("PhotoStage");
    clip.add_child(&stage);

    // Crisp monochrome vector padlock overlay (shown when selected scene is locked for this vehicle).
    let mut lock_overlay = Control::new_alloc();
    lock_overlay.set_name("SceneLockOverlay");
    lock_overlay.set_anchors_preset(LayoutPreset::FULL_RECT);
    lock_overlay.set_mouse_filter(MouseFilter::IGNORE);
    lock_overlay.set_visible(false);
    if with_lock_overlay {
        build_padlock_overlay(&mut lock_overlay, Vector2::new(PHOTO_W, PHOTO_H));
    }
    clip.add_child(&lock_overlay);

    frame.add_child(&clip);
    column.add_child(&frame);

    // Three separate tactile sharp-cornered buttons below the photograph.
    let mut btn_row = HBoxContainer::new_alloc();
    btn_row.set_name("SelectorButtons");
    btn_row.set_custom_minimum_size(Vector2::new(frame_w, CHANGE_ROW_H));
    btn_row.add_theme_constant_override("separation", 4);

    let prev_btn = make_icon_arrow_button(prev_btn_name, true, on_prev);
    let change_btn = make_change_button(change_btn_name, on_next.clone());
    let next_btn = make_icon_arrow_button(next_btn_name, false, on_next);

    btn_row.add_child(&prev_btn);
    btn_row.add_child(&change_btn);
    btn_row.add_child(&next_btn);
    column.add_child(&btn_row);

    (column, stage, lock_overlay)
}

/// Draws a dimmed veil + clean vector padlock icon centered over a locked scene photograph.
fn build_padlock_overlay(parent: &mut Control, size: Vector2) {
    let mut veil = ColorRect::new_alloc();
    veil.set_anchors_preset(LayoutPreset::FULL_RECT);
    veil.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.52));
    veil.set_mouse_filter(MouseFilter::IGNORE);
    parent.add_child(&veil);

    let mut icon = Node2D::new_alloc();
    icon.set_position(size * 0.5);

    // U-shaped shackle arch (white outline + black inner stroke).
    let mut shackle_pts = Vec::with_capacity(17);
    shackle_pts.push(Vector2::new(-10.0, -2.0));
    for i in 0..=14 {
        let theta = PI + (i as f32 / 14.0) * PI;
        shackle_pts.push(Vector2::new(theta.cos() * 10.0, -11.0 + theta.sin() * 10.0));
    }
    shackle_pts.push(Vector2::new(10.0, -2.0));
    let packed_shackle = PackedVector2Array::from(shackle_pts.as_slice());

    let mut shackle_outer = Line2D::new_alloc();
    shackle_outer.set_default_color(Color::BLACK);
    shackle_outer.set_width(7.5);
    shackle_outer.set_points(&packed_shackle);
    icon.add_child(&shackle_outer);

    let mut shackle_inner = Line2D::new_alloc();
    shackle_inner.set_default_color(Color::WHITE);
    shackle_inner.set_width(3.8);
    shackle_inner.set_points(&packed_shackle);
    icon.add_child(&shackle_inner);

    // Padlock body (white fill + sharp black border).
    let body_pts = PackedVector2Array::from(&[
        Vector2::new(-16.0, -3.0),
        Vector2::new(16.0, -3.0),
        Vector2::new(16.0, 20.0),
        Vector2::new(-16.0, 20.0),
    ]);
    let mut body = Polygon2D::new_alloc();
    body.set_color(Color::WHITE);
    body.set_polygon(&body_pts);
    icon.add_child(&body);

    let mut body_outline = Line2D::new_alloc();
    body_outline.set_default_color(Color::BLACK);
    body_outline.set_width(2.4);
    body_outline.set_closed(true);
    body_outline.set_points(&body_pts);
    icon.add_child(&body_outline);

    // Keyhole (circle + slot).
    let mut keyhole_top = Polygon2D::new_alloc();
    keyhole_top.set_color(Color::BLACK);
    keyhole_top.set_polygon(&circle_points(Vector2::new(0.0, 6.0), 3.4, 12));
    icon.add_child(&keyhole_top);

    let mut keyhole_slot = Polygon2D::new_alloc();
    keyhole_slot.set_color(Color::BLACK);
    keyhole_slot.set_polygon(&PackedVector2Array::from(&[
        Vector2::new(-1.8, 7.0),
        Vector2::new(1.8, 7.0),
        Vector2::new(2.4, 14.5),
        Vector2::new(-2.4, 14.5),
    ]));
    icon.add_child(&keyhole_slot);

    parent.add_child(&icon);
}

fn make_icon_arrow_button(name: &str, point_left: bool, on_press: Callable) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_name(name);
    btn.set_text("");
    btn.set_custom_minimum_size(Vector2::new(ARROW_BTN_W, CHANGE_ROW_H));
    btn.set_focus_mode(FocusMode::NONE);
    apply_selector_button_styles(&mut btn);
    btn.connect("pressed", &on_press);

    let mut icon_wrap = Control::new_alloc();
    icon_wrap.set_anchors_preset(LayoutPreset::FULL_RECT);
    icon_wrap.set_mouse_filter(MouseFilter::IGNORE);

    let cx = ARROW_BTN_W * 0.5;
    let cy = (CHANGE_ROW_H - 2.0) * 0.5;
    let mut arrow = Polygon2D::new_alloc();
    arrow.set_color(Color::BLACK);
    let pts = if point_left {
        [
            Vector2::new(cx + 5.0, cy - 7.5),
            Vector2::new(cx - 5.5, cy),
            Vector2::new(cx + 5.0, cy + 7.5),
            Vector2::new(cx + 2.2, cy),
        ]
    } else {
        [
            Vector2::new(cx - 5.0, cy - 7.5),
            Vector2::new(cx + 5.5, cy),
            Vector2::new(cx - 5.0, cy + 7.5),
            Vector2::new(cx - 2.2, cy),
        ]
    };
    arrow.set_polygon(&PackedVector2Array::from(&pts));
    icon_wrap.add_child(&arrow);
    btn.add_child(&icon_wrap);

    btn
}

fn make_change_button(name: &str, on_press: Callable) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_name(name);
    btn.set_text("CHANGE");
    btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
    btn.set_custom_minimum_size(Vector2::new(0.0, CHANGE_ROW_H));
    btn.set_focus_mode(FocusMode::NONE);
    btn.add_theme_font_size_override("font_size", 13);
    btn.add_theme_color_override("font_color", Color::BLACK);
    btn.add_theme_color_override("font_hover_color", Color::BLACK);
    btn.add_theme_color_override("font_pressed_color", Color::BLACK);
    apply_selector_button_styles(&mut btn);
    btn.connect("pressed", &on_press);
    btn
}

fn apply_selector_button_styles(btn: &mut Gd<Button>) {
    let mut normal = StyleBoxFlat::new_gd();
    normal.set_bg_color(Color::WHITE);
    normal.set_border_color(Color::from_rgba(0.60, 0.59, 0.56, 1.0));
    normal.set_border_width(Side::LEFT, 1);
    normal.set_border_width(Side::TOP, 1);
    normal.set_border_width(Side::RIGHT, 1);
    normal.set_border_width(Side::BOTTOM, 4);
    normal.set_corner_radius_all(0);

    let mut hover = StyleBoxFlat::new_gd();
    hover.set_bg_color(Color::from_rgba(0.90, 0.89, 0.86, 1.0));
    hover.set_border_color(Color::from_rgba(0.45, 0.44, 0.41, 1.0));
    hover.set_border_width(Side::LEFT, 1);
    hover.set_border_width(Side::TOP, 1);
    hover.set_border_width(Side::RIGHT, 1);
    hover.set_border_width(Side::BOTTOM, 4);
    hover.set_corner_radius_all(0);

    let mut pressed = StyleBoxFlat::new_gd();
    pressed.set_bg_color(Color::from_rgba(0.80, 0.79, 0.76, 1.0));
    pressed.set_border_color(Color::from_rgba(0.35, 0.34, 0.31, 1.0));
    pressed.set_border_width(Side::LEFT, 1);
    pressed.set_border_width(Side::TOP, 3);
    pressed.set_border_width(Side::RIGHT, 1);
    pressed.set_border_width(Side::BOTTOM, 1);
    pressed.set_corner_radius_all(0);

    btn.add_theme_stylebox_override("normal", &normal.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("hover", &hover.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("pressed", &pressed.upcast::<StyleBox>());
}

/// Builds a crisp, tactile in-game PLAY button anchored at the bottom-right edge.
fn build_in_game_play_button(on_play: Callable) -> (Gd<Control>, Gd<Button>) {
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

    btn.add_theme_stylebox_override("normal", &normal.clone().upcast::<StyleBox>());
    btn.add_theme_stylebox_override("hover", &hover.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("pressed", &pressed.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("disabled", &normal.upcast::<StyleBox>());
    btn.connect("pressed", &on_play);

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
    (wrap, btn)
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
