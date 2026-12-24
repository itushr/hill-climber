use godot::builtin::Side;
use godot::classes::{
    Button, CanvasLayer, ColorRect, Control, HBoxContainer, Label, MarginContainer, Node2D,
    PanelContainer, StyleBox, StyleBoxFlat, VBoxContainer,
    box_container::AlignmentMode,
    control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags},
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use crate::scenes::{SceneId, SceneProps};
use crate::vehicles::{VehicleId, VehicleProps};

const STAT_BAR_WIDTH: f32 = 200.0;

pub struct HomeScreenCallbacks {
    pub on_prev_vehicle: Callable,
    pub on_next_vehicle: Callable,
    pub on_prev_scene: Callable,
    pub on_next_scene: Callable,
    pub on_play: Callable,
}

pub struct HomeScreen {
    layer: Gd<CanvasLayer>,
    // Vehicle card dynamic controls
    vehicle_index_label: Gd<Label>,
    vehicle_name_label: Gd<Label>,
    vehicle_tagline_label: Gd<Label>,
    power_fill: Gd<ColorRect>,
    brakes_fill: Gd<ColorRect>,
    agility_fill: Gd<ColorRect>,
    // Scene card dynamic controls
    scene_index_label: Gd<Label>,
    scene_name_label: Gd<Label>,
    scene_subtitle_label: Gd<Label>,
    scene_swatch_sky: Gd<ColorRect>,
    scene_swatch_accent: Gd<ColorRect>,
    scene_swatch_horizon: Gd<ColorRect>,
    scene_gravity_label: Gd<Label>,
    scene_grip_label: Gd<Label>,
}

impl HomeScreen {
    pub fn new(parent: &mut Node2D, cb: HomeScreenCallbacks) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("HomeScreenLayer");
        layer.set_layer(20);

        // Fullscreen container anchored across viewport.
        let mut root = Control::new_alloc();
        root.set_name("HomeRoot");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&root);

        // --- Top Game Title Banner ---
        let mut title_box = VBoxContainer::new_alloc();
        title_box.set_name("TitleBanner");
        title_box.set_anchors_preset(LayoutPreset::TOP_WIDE);
        title_box.set_offset(Side::TOP, 26.0);
        title_box.set_offset(Side::BOTTOM, 140.0);
        title_box.set_alignment(AlignmentMode::CENTER);
        title_box.add_theme_constant_override("separation", 4);
        title_box.set_mouse_filter(MouseFilter::IGNORE);

        let mut title_label = Label::new_alloc();
        title_label.set_name("GameTitle");
        title_label.set_text("TEKDI");
        title_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        title_label.add_theme_font_size_override("font_size", 62);
        title_label.add_theme_color_override("font_color", Color::BLACK);
        title_box.add_child(&title_label);

        // Crisp decorative underline under title.
        let mut rule_row = HBoxContainer::new_alloc();
        rule_row.set_alignment(AlignmentMode::CENTER);
        rule_row.set_mouse_filter(MouseFilter::IGNORE);
        let mut rule = ColorRect::new_alloc();
        rule.set_custom_minimum_size(Vector2::new(110.0, 4.0));
        rule.set_color(Color::BLACK);
        rule_row.add_child(&rule);
        title_box.add_child(&rule_row);

        let mut subtitle = Label::new_alloc();
        subtitle.set_text("SELECT YOUR RIDE & STAGE");
        subtitle.set_horizontal_alignment(HorizontalAlignment::CENTER);
        subtitle.add_theme_font_size_override("font_size", 13);
        subtitle.add_theme_color_override("font_color", Color::from_rgba(0.12, 0.12, 0.12, 0.78));
        title_box.add_child(&subtitle);

        root.add_child(&title_box);

        // --- Bottom-Edge Dock (Two Cards + Prominent Play Button) ---
        let mut bottom_margin = MarginContainer::new_alloc();
        bottom_margin.set_name("BottomDock");
        bottom_margin.set_anchors_preset(LayoutPreset::BOTTOM_WIDE);
        bottom_margin.set_offset(Side::TOP, -210.0);
        bottom_margin.set_offset(Side::BOTTOM, 0.0);
        bottom_margin.add_theme_constant_override("margin_left", 28);
        bottom_margin.add_theme_constant_override("margin_right", 28);
        bottom_margin.add_theme_constant_override("margin_bottom", 22);
        bottom_margin.add_theme_constant_override("margin_top", 8);
        bottom_margin.set_mouse_filter(MouseFilter::IGNORE);

        let mut dock_row = HBoxContainer::new_alloc();
        dock_row.set_name("DockRow");
        dock_row.set_alignment(AlignmentMode::CENTER);
        dock_row.add_theme_constant_override("separation", 18);
        dock_row.set_mouse_filter(MouseFilter::IGNORE);

        // --- Card 1: Vehicle Selector Card ---
        let (
            vehicle_card,
            vehicle_index_label,
            vehicle_name_label,
            vehicle_tagline_label,
            power_fill,
            brakes_fill,
            agility_fill,
        ) = build_vehicle_card(cb.on_prev_vehicle, cb.on_next_vehicle);
        dock_row.add_child(&vehicle_card);

        // --- Card 2: Scene Selector Card ---
        let (
            scene_card,
            scene_index_label,
            scene_name_label,
            scene_subtitle_label,
            scene_swatch_sky,
            scene_swatch_accent,
            scene_swatch_horizon,
            scene_gravity_label,
            scene_grip_label,
        ) = build_scene_card(cb.on_prev_scene, cb.on_next_scene);
        dock_row.add_child(&scene_card);

        // --- Prominent PLAY Button ---
        let play_button = build_play_button(cb.on_play);
        dock_row.add_child(&play_button);

        bottom_margin.add_child(&dock_row);
        root.add_child(&bottom_margin);
        parent.add_child(&layer);

        Self {
            layer,
            vehicle_index_label,
            vehicle_name_label,
            vehicle_tagline_label,
            power_fill,
            brakes_fill,
            agility_fill,
            scene_index_label,
            scene_name_label,
            scene_subtitle_label,
            scene_swatch_sky,
            scene_swatch_accent,
            scene_swatch_horizon,
            scene_gravity_label,
            scene_grip_label,
        }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.layer.set_visible(visible);
    }

    pub fn refresh(&mut self, vehicle: VehicleProps, scene: SceneProps) {
        let v_idx = VehicleId::ALL
            .iter()
            .position(|&id| id == vehicle.id)
            .unwrap_or(0)
            + 1;
        self.vehicle_index_label
            .set_text(&format!("{v_idx} / {}", VehicleId::ALL.len()));
        self.vehicle_name_label.set_text(vehicle.name);
        self.vehicle_tagline_label.set_text(vehicle.tagline);

        self.power_fill.set_size(Vector2::new(
            STAT_BAR_WIDTH * vehicle.stats.power.clamp(0.0, 1.0),
            7.0,
        ));
        self.brakes_fill.set_size(Vector2::new(
            STAT_BAR_WIDTH * vehicle.stats.brakes.clamp(0.0, 1.0),
            7.0,
        ));
        self.agility_fill.set_size(Vector2::new(
            STAT_BAR_WIDTH * vehicle.stats.agility.clamp(0.0, 1.0),
            7.0,
        ));

        let s_idx = SceneId::ALL
            .iter()
            .position(|&id| id == scene.id)
            .unwrap_or(0)
            + 1;
        self.scene_index_label
            .set_text(&format!("{s_idx} / {}", SceneId::ALL.len()));
        self.scene_name_label.set_text(scene.name);
        self.scene_subtitle_label.set_text(scene.subtitle);
        self.scene_swatch_sky.set_color(scene.sky_color);
        self.scene_swatch_accent.set_color(scene.accent_color);
        self.scene_swatch_horizon.set_color(scene.horizon_color);
        self.scene_gravity_label
            .set_text(&format!("GRAVITY  {}", scene.gravity_label));
        self.scene_grip_label
            .set_text(&format!("GRIP  {}", scene.grip_label));
    }
}

fn build_vehicle_card(
    on_prev: Callable,
    on_next: Callable,
) -> (
    Gd<PanelContainer>,
    Gd<Label>,
    Gd<Label>,
    Gd<Label>,
    Gd<ColorRect>,
    Gd<ColorRect>,
    Gd<ColorRect>,
) {
    let mut card = make_card_panel("VehicleCard", 310.0, 168.0);
    let mut vbox = VBoxContainer::new_alloc();
    vbox.add_theme_constant_override("separation", 8);

    // Header row: category pill + counter.
    let (header, index_label) = make_card_header("VEHICLE");
    vbox.add_child(&header);

    // Selector row: [<]   NAME / TAGLINE   [>]
    let mut sel_row = HBoxContainer::new_alloc();
    sel_row.set_alignment(AlignmentMode::CENTER);
    sel_row.add_theme_constant_override("separation", 10);

    let prev_btn = make_arrow_button("PrevVehicleBtn", "<", on_prev);
    sel_row.add_child(&prev_btn);

    let mut center_col = VBoxContainer::new_alloc();
    center_col.set_h_size_flags(SizeFlags::EXPAND_FILL);
    center_col.add_theme_constant_override("separation", 1);

    let mut name_lbl = Label::new_alloc();
    name_lbl.set_name("VehicleNameLabel");
    name_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
    name_lbl.add_theme_font_size_override("font_size", 24);
    name_lbl.add_theme_color_override("font_color", Color::BLACK);
    center_col.add_child(&name_lbl);

    let mut tag_lbl = Label::new_alloc();
    tag_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
    tag_lbl.add_theme_font_size_override("font_size", 11);
    tag_lbl.add_theme_color_override("font_color", Color::from_rgba(0.25, 0.25, 0.25, 0.9));
    center_col.add_child(&tag_lbl);

    sel_row.add_child(&center_col);

    let next_btn = make_arrow_button("NextVehicleBtn", ">", on_next);
    sel_row.add_child(&next_btn);
    vbox.add_child(&sel_row);

    // Compact property stat bars (Power, Brakes, Agility).
    let mut stats_box = VBoxContainer::new_alloc();
    stats_box.add_theme_constant_override("separation", 4);

    let (row_pwr, power_fill) = make_stat_row("POWER");
    let (row_brk, brakes_fill) = make_stat_row("BRAKE");
    let (row_agl, agility_fill) = make_stat_row("FLIP");
    stats_box.add_child(&row_pwr);
    stats_box.add_child(&row_brk);
    stats_box.add_child(&row_agl);
    vbox.add_child(&stats_box);

    card.add_child(&vbox);

    (
        card,
        index_label,
        name_lbl,
        tag_lbl,
        power_fill,
        brakes_fill,
        agility_fill,
    )
}

fn build_scene_card(
    on_prev: Callable,
    on_next: Callable,
) -> (
    Gd<PanelContainer>,
    Gd<Label>,
    Gd<Label>,
    Gd<Label>,
    Gd<ColorRect>,
    Gd<ColorRect>,
    Gd<ColorRect>,
    Gd<Label>,
    Gd<Label>,
) {
    let mut card = make_card_panel("SceneCard", 310.0, 168.0);
    let mut vbox = VBoxContainer::new_alloc();
    vbox.add_theme_constant_override("separation", 8);

    // Header row: category pill + counter.
    let (header, index_label) = make_card_header("SCENE");
    vbox.add_child(&header);

    // Selector row: [<]   NAME / SUBTITLE   [>]
    let mut sel_row = HBoxContainer::new_alloc();
    sel_row.set_alignment(AlignmentMode::CENTER);
    sel_row.add_theme_constant_override("separation", 10);

    let prev_btn = make_arrow_button("PrevSceneBtn", "<", on_prev);
    sel_row.add_child(&prev_btn);

    let mut center_col = VBoxContainer::new_alloc();
    center_col.set_h_size_flags(SizeFlags::EXPAND_FILL);
    center_col.add_theme_constant_override("separation", 1);

    let mut name_lbl = Label::new_alloc();
    name_lbl.set_name("SceneNameLabel");
    name_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
    name_lbl.add_theme_font_size_override("font_size", 22);
    name_lbl.add_theme_color_override("font_color", Color::BLACK);
    center_col.add_child(&name_lbl);

    let mut sub_lbl = Label::new_alloc();
    sub_lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
    sub_lbl.add_theme_font_size_override("font_size", 11);
    sub_lbl.add_theme_color_override("font_color", Color::from_rgba(0.25, 0.25, 0.25, 0.9));
    center_col.add_child(&sub_lbl);

    sel_row.add_child(&center_col);

    let next_btn = make_arrow_button("NextSceneBtn", ">", on_next);
    sel_row.add_child(&next_btn);
    vbox.add_child(&sel_row);

    // Scene atmosphere swatch strip (sky + horizon + black ridge accent).
    let mut swatch_row = HBoxContainer::new_alloc();
    swatch_row.add_theme_constant_override("separation", 0);
    swatch_row.set_custom_minimum_size(Vector2::new(0.0, 14.0));

    let mut sky_swatch = ColorRect::new_alloc();
    sky_swatch.set_h_size_flags(SizeFlags::EXPAND_FILL);
    sky_swatch.set_custom_minimum_size(Vector2::new(50.0, 14.0));
    swatch_row.add_child(&sky_swatch);

    let mut accent_swatch = ColorRect::new_alloc();
    accent_swatch.set_custom_minimum_size(Vector2::new(34.0, 14.0));
    swatch_row.add_child(&accent_swatch);

    let mut horizon_swatch = ColorRect::new_alloc();
    horizon_swatch.set_h_size_flags(SizeFlags::EXPAND_FILL);
    horizon_swatch.set_custom_minimum_size(Vector2::new(50.0, 14.0));
    swatch_row.add_child(&horizon_swatch);

    let mut hill_swatch = ColorRect::new_alloc();
    hill_swatch.set_custom_minimum_size(Vector2::new(72.0, 14.0));
    hill_swatch.set_color(Color::BLACK);
    swatch_row.add_child(&hill_swatch);

    vbox.add_child(&swatch_row);

    // Scene physics badges: Gravity + Grip.
    let mut prop_row = HBoxContainer::new_alloc();
    prop_row.set_alignment(AlignmentMode::CENTER);
    prop_row.add_theme_constant_override("separation", 18);

    let mut grav_lbl = Label::new_alloc();
    grav_lbl.add_theme_font_size_override("font_size", 12);
    grav_lbl.add_theme_color_override("font_color", Color::BLACK);
    prop_row.add_child(&grav_lbl);

    let mut grip_lbl = Label::new_alloc();
    grip_lbl.add_theme_font_size_override("font_size", 12);
    grip_lbl.add_theme_color_override("font_color", Color::from_rgba(0.2, 0.2, 0.2, 0.95));
    prop_row.add_child(&grip_lbl);

    vbox.add_child(&prop_row);
    card.add_child(&vbox);

    (
        card,
        index_label,
        name_lbl,
        sub_lbl,
        sky_swatch,
        accent_swatch,
        horizon_swatch,
        grav_lbl,
        grip_lbl,
    )
}

fn build_play_button(on_play: Callable) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_name("PlayButton");
    btn.set_text("PLAY  >");
    btn.set_custom_minimum_size(Vector2::new(190.0, 168.0));
    btn.set_focus_mode(FocusMode::NONE);
    btn.add_theme_font_size_override("font_size", 30);
    btn.add_theme_color_override("font_color", Color::WHITE);
    btn.add_theme_color_override("font_hover_color", Color::WHITE);
    btn.add_theme_color_override("font_pressed_color", Color::from_rgba(0.9, 0.9, 0.9, 1.0));

    let normal = make_flat_style(
        Color::from_rgba(0.07, 0.07, 0.07, 0.98),
        Color::WHITE,
        2,
        16,
        12,
        10.0,
    );
    let hover = make_flat_style(
        Color::from_rgba(0.18, 0.18, 0.18, 1.0),
        Color::WHITE,
        3,
        16,
        14,
        10.0,
    );
    let pressed = make_flat_style(
        Color::BLACK,
        Color::from_rgba(0.85, 0.85, 0.85, 1.0),
        2,
        16,
        4,
        10.0,
    );

    btn.add_theme_stylebox_override("normal", &normal.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("hover", &hover.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("pressed", &pressed.upcast::<StyleBox>());

    btn.connect("pressed", &on_play);
    btn
}

fn make_card_panel(name: &str, min_w: f32, min_h: f32) -> Gd<PanelContainer> {
    let mut card = PanelContainer::new_alloc();
    card.set_name(name);
    card.set_custom_minimum_size(Vector2::new(min_w, min_h));

    let style = make_flat_style(
        Color::from_rgba(0.98, 0.97, 0.95, 0.95),
        Color::BLACK,
        2,
        16,
        12,
        14.0,
    );
    card.add_theme_stylebox_override("panel", &style.upcast::<StyleBox>());
    card
}

fn make_card_header(category: &str) -> (Gd<HBoxContainer>, Gd<Label>) {
    let mut row = HBoxContainer::new_alloc();
    row.add_theme_constant_override("separation", 8);

    let mut cat = Label::new_alloc();
    cat.set_text(category);
    cat.set_h_size_flags(SizeFlags::EXPAND_FILL);
    cat.add_theme_font_size_override("font_size", 11);
    cat.add_theme_color_override("font_color", Color::from_rgba(0.32, 0.32, 0.32, 1.0));
    row.add_child(&cat);

    let mut idx = Label::new_alloc();
    idx.set_horizontal_alignment(HorizontalAlignment::RIGHT);
    idx.add_theme_font_size_override("font_size", 11);
    idx.add_theme_color_override("font_color", Color::from_rgba(0.32, 0.32, 0.32, 1.0));
    row.add_child(&idx);

    (row, idx)
}

fn make_arrow_button(name: &str, text: &str, on_press: Callable) -> Gd<Button> {
    let mut btn = Button::new_alloc();
    btn.set_name(name);
    btn.set_text(text);
    btn.set_custom_minimum_size(Vector2::new(36.0, 42.0));
    btn.set_focus_mode(FocusMode::NONE);
    btn.add_theme_font_size_override("font_size", 20);
    btn.add_theme_color_override("font_color", Color::WHITE);
    btn.add_theme_color_override("font_hover_color", Color::WHITE);
    btn.add_theme_color_override("font_pressed_color", Color::WHITE);

    let normal = make_flat_style(Color::BLACK, Color::BLACK, 0, 10, 0, 4.0);
    let hover = make_flat_style(
        Color::from_rgba(0.22, 0.22, 0.22, 1.0),
        Color::BLACK,
        0,
        10,
        0,
        4.0,
    );
    let pressed = make_flat_style(
        Color::from_rgba(0.35, 0.35, 0.35, 1.0),
        Color::BLACK,
        0,
        10,
        0,
        4.0,
    );
    btn.add_theme_stylebox_override("normal", &normal.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("hover", &hover.upcast::<StyleBox>());
    btn.add_theme_stylebox_override("pressed", &pressed.upcast::<StyleBox>());

    btn.connect("pressed", &on_press);
    btn
}

fn make_stat_row(label: &str) -> (Gd<HBoxContainer>, Gd<ColorRect>) {
    let mut row = HBoxContainer::new_alloc();
    row.set_alignment(AlignmentMode::BEGIN);
    row.add_theme_constant_override("separation", 10);

    let mut lbl = Label::new_alloc();
    lbl.set_text(label);
    lbl.set_custom_minimum_size(Vector2::new(50.0, 12.0));
    lbl.add_theme_font_size_override("font_size", 10);
    lbl.add_theme_color_override("font_color", Color::from_rgba(0.22, 0.22, 0.22, 1.0));
    row.add_child(&lbl);

    // Track bar with dark fill inside.
    let mut track = Control::new_alloc();
    track.set_custom_minimum_size(Vector2::new(STAT_BAR_WIDTH, 9.0));

    let mut bg = ColorRect::new_alloc();
    bg.set_position(Vector2::new(0.0, 1.0));
    bg.set_size(Vector2::new(STAT_BAR_WIDTH, 7.0));
    bg.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.14));
    track.add_child(&bg);

    let mut fill = ColorRect::new_alloc();
    fill.set_position(Vector2::new(0.0, 1.0));
    fill.set_size(Vector2::new(STAT_BAR_WIDTH * 0.5, 7.0));
    fill.set_custom_minimum_size(Vector2::new(STAT_BAR_WIDTH * 0.5, 7.0));
    fill.set_color(Color::BLACK);
    track.add_child(&fill);

    row.add_child(&track);
    (row, fill)
}

fn make_flat_style(
    bg: Color,
    border: Color,
    border_width: i32,
    radius: i32,
    shadow_size: i32,
    padding: f32,
) -> Gd<StyleBoxFlat> {
    let mut sb = StyleBoxFlat::new_gd();
    sb.set_bg_color(bg);
    sb.set_border_color(border);
    sb.set_border_width_all(border_width);
    sb.set_corner_radius_all(radius);
    sb.set_content_margin_all(padding);
    if shadow_size > 0 {
        sb.set_shadow_color(Color::from_rgba(0.0, 0.0, 0.0, 0.22));
        sb.set_shadow_size(shadow_size);
        sb.set_shadow_offset(Vector2::new(0.0, 5.0));
    }
    sb
}
