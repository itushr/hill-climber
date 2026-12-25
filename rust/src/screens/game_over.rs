use godot::classes::{
    Button, CanvasLayer, CenterContainer, ColorRect, Image, ImageTexture, Label, Node2D,
    PanelContainer, StyleBox, StyleBoxEmpty, StyleBoxFlat, Texture2D, TextureRect, VBoxContainer,
    box_container::AlignmentMode,
    control::{FocusMode, LayoutPreset, MouseFilter},
    node::ProcessMode,
    texture_rect::{ExpandMode, StretchMode},
};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

const FLASH_DURATION: f32 = 0.22;

/// Polaroid-style Game Over overlay displaying the captured final photograph,
/// "Game Over" heading, final distance and score, and "Tap to continue" below.
/// Tapping anywhere returns to the Home screen.
pub struct GameOverScreen {
    layer: Gd<CanvasLayer>,
    modal_root: Gd<CenterContainer>,
    dim_bg: Gd<ColorRect>,
    flash_rect: Gd<ColorRect>,
    photo_rect: Gd<TextureRect>,
    stats_label: Gd<Label>,
    tap_label: Gd<Label>,
    flash_remaining: f32,
    shown_elapsed: f32,
}

impl GameOverScreen {
    pub fn new(parent: &mut Node2D, on_continue: Callable) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("GameOverLayer");
        layer.set_layer(35);
        layer.set_process_mode(ProcessMode::ALWAYS);
        layer.set_visible(false);

        let mut dim_bg = ColorRect::new_alloc();
        dim_bg.set_anchors_preset(LayoutPreset::FULL_RECT);
        dim_bg.set_color(Color::from_rgba(0.0, 0.0, 0.0, 0.56));
        dim_bg.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&dim_bg);

        let mut center = CenterContainer::new_alloc();
        center.set_name("GameOverCenter");
        center.set_anchors_preset(LayoutPreset::FULL_RECT);
        center.set_mouse_filter(MouseFilter::IGNORE);

        let mut outer_col = VBoxContainer::new_alloc();
        outer_col.set_alignment(AlignmentMode::CENTER);
        outer_col.add_theme_constant_override("separation", 18);
        outer_col.set_mouse_filter(MouseFilter::IGNORE);

        // Outer sharp-cornered white photographic print card.
        let mut card = PanelContainer::new_alloc();
        card.set_name("GameOverCard");
        card.set_mouse_filter(MouseFilter::IGNORE);
        let mut card_style = StyleBoxFlat::new_gd();
        card_style.set_bg_color(Color::WHITE);
        card_style.set_border_color(Color::BLACK);
        card_style.set_border_width_all(3);
        card_style.set_corner_radius_all(0);
        card_style.set_content_margin_all(18.0);
        card_style.set_shadow_color(Color::from_rgba(0.0, 0.0, 0.0, 0.45));
        card_style.set_shadow_size(18);
        card.add_theme_stylebox_override("panel", &card_style.upcast::<StyleBox>());

        let mut vbox = VBoxContainer::new_alloc();
        vbox.set_alignment(AlignmentMode::CENTER);
        vbox.add_theme_constant_override("separation", 12);
        vbox.set_mouse_filter(MouseFilter::IGNORE);

        // Sharp-bordered photograph frame holding the real captured viewport image.
        let mut photo_border = PanelContainer::new_alloc();
        photo_border.set_mouse_filter(MouseFilter::IGNORE);
        let mut pb_style = StyleBoxFlat::new_gd();
        pb_style.set_bg_color(Color::BLACK);
        pb_style.set_border_color(Color::BLACK);
        pb_style.set_border_width_all(2);
        pb_style.set_corner_radius_all(0);
        pb_style.set_content_margin_all(0.0);
        photo_border.add_theme_stylebox_override("panel", &pb_style.upcast::<StyleBox>());

        let mut photo_rect = TextureRect::new_alloc();
        photo_rect.set_name("CapturedPhoto");
        photo_rect.set_custom_minimum_size(Vector2::new(440.0, 248.0));
        photo_rect.set_expand_mode(ExpandMode::IGNORE_SIZE);
        photo_rect.set_stretch_mode(StretchMode::KEEP_ASPECT_COVERED);
        photo_rect.set_mouse_filter(MouseFilter::IGNORE);
        photo_border.add_child(&photo_rect);
        vbox.add_child(&photo_border);

        // "Game Over" title
        let mut title = Label::new_alloc();
        title.set_name("GameOverTitle");
        title.set_text("Game Over");
        title.set_horizontal_alignment(HorizontalAlignment::CENTER);
        title.set_mouse_filter(MouseFilter::IGNORE);
        title.add_theme_font_size_override("font_size", 34);
        title.add_theme_color_override("font_color", Color::BLACK);
        vbox.add_child(&title);

        // Distance & Score summary
        let mut stats_label = Label::new_alloc();
        stats_label.set_name("GameOverStats");
        stats_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        stats_label.set_mouse_filter(MouseFilter::IGNORE);
        stats_label.add_theme_font_size_override("font_size", 20);
        stats_label.add_theme_color_override("font_color", Color::from_rgba(0.14, 0.14, 0.14, 1.0));
        vbox.add_child(&stats_label);

        card.add_child(&vbox);
        outer_col.add_child(&card);

        // "Tap to continue" prompt cleanly below the photograph card.
        let mut tap_label = Label::new_alloc();
        tap_label.set_name("TapToContinueLabel");
        tap_label.set_text("Tap to continue");
        tap_label.set_horizontal_alignment(HorizontalAlignment::CENTER);
        tap_label.set_mouse_filter(MouseFilter::IGNORE);
        tap_label.add_theme_font_size_override("font_size", 20);
        tap_label.add_theme_color_override("font_color", Color::WHITE);
        tap_label.add_theme_color_override("font_outline_color", Color::BLACK);
        tap_label.add_theme_constant_override("outline_size", 4);
        outer_col.add_child(&tap_label);

        center.add_child(&outer_col);
        layer.add_child(&center);

        // Fullscreen transparent button capturing taps/clicks anywhere to return Home.
        let mut tap_btn = Button::new_alloc();
        tap_btn.set_name("TapToContinueButton");
        tap_btn.set_anchors_preset(LayoutPreset::FULL_RECT);
        tap_btn.set_flat(true);
        tap_btn.set_focus_mode(FocusMode::NONE);
        tap_btn.set_text("");
        let empty = StyleBoxEmpty::new_gd().upcast::<StyleBox>();
        tap_btn.add_theme_stylebox_override("normal", &empty);
        tap_btn.add_theme_stylebox_override("hover", &empty);
        tap_btn.add_theme_stylebox_override("pressed", &empty);
        tap_btn.add_theme_stylebox_override("focus", &empty);
        tap_btn.connect("pressed", &on_continue);
        layer.add_child(&tap_btn);

        // Fullscreen white camera flash overlay on top.
        let mut flash_rect = ColorRect::new_alloc();
        flash_rect.set_name("CameraFlash");
        flash_rect.set_anchors_preset(LayoutPreset::FULL_RECT);
        flash_rect.set_color(Color::from_rgba(1.0, 1.0, 1.0, 0.0));
        flash_rect.set_mouse_filter(MouseFilter::IGNORE);
        layer.add_child(&flash_rect);

        parent.add_child(&layer);

        Self {
            layer,
            modal_root: center,
            dim_bg,
            flash_rect,
            photo_rect,
            stats_label,
            tap_label,
            flash_remaining: 0.0,
            shown_elapsed: 0.0,
        }
    }

    pub fn show(&mut self, photo: Option<Gd<Image>>, distance_m: f32, score: i32) {
        if let Some(img) = photo {
            if let Some(tex) = ImageTexture::create_from_image(&img) {
                self.photo_rect.set_texture(&tex.upcast::<Texture2D>());
            }
        }
        self.stats_label
            .set_text(&format!("Distance: {distance_m:.0} m    |    Score: {score}"));
        self.flash_remaining = FLASH_DURATION;
        self.shown_elapsed = 0.0;
        self.flash_rect
            .set_color(Color::from_rgba(1.0, 1.0, 1.0, 0.92));
        self.dim_bg.set_visible(true);
        self.modal_root.set_visible(true);
        self.layer.set_visible(true);
    }

    pub fn hide(&mut self) {
        self.flash_remaining = 0.0;
        self.shown_elapsed = 0.0;
        self.flash_rect
            .set_color(Color::from_rgba(1.0, 1.0, 1.0, 0.0));
        self.layer.set_visible(false);
    }

    pub fn can_dismiss(&self) -> bool {
        self.shown_elapsed >= 0.30
    }

    pub fn update(&mut self, dt: f32) {
        self.shown_elapsed += dt;
        if self.flash_remaining > 0.0 {
            self.flash_remaining = (self.flash_remaining - dt).max(0.0);
            let alpha = (self.flash_remaining / FLASH_DURATION) * 0.92;
            self.flash_rect
                .set_color(Color::from_rgba(1.0, 1.0, 1.0, alpha));
        }
        // Subtle breathing pulse on "Tap to continue".
        let pulse = 0.72 + 0.28 * (self.shown_elapsed * 3.0).sin().abs();
        self.tap_label
            .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, pulse));
    }
}
