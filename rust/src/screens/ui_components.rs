use std::f32::consts::TAU;

use godot::classes::{
    BackBufferCopy, Button, CanvasLayer, ColorRect, Control, Image, ImageTexture, Material, Node2D,
    Polygon2D, Shader, ShaderMaterial, StyleBox, StyleBoxTexture, Texture2D,
    back_buffer_copy::CopyMode,
    control::{FocusMode, LayoutPreset, MouseFilter, SizeFlags},
    image::Format as ImageFormat,
};
use godot::prelude::*;

use crate::logic::coin_system::{build_bold_ui_font, build_fancy_button_font};

/// Builds a fullscreen milky frosted-glass blur backdrop that works reliably on both
/// Desktop OpenGL Compatibility and WebGL 2.0 (multi-tap Gaussian blur + milky veil).
pub fn add_milky_blur_backdrop(parent: &mut CanvasLayer) -> Gd<ColorRect> {
    let mut copy = BackBufferCopy::new_alloc();
    copy.set_name("ModalBackBufferCopy");
    copy.set_copy_mode(CopyMode::VIEWPORT);
    parent.add_child(&copy);

    let mut shader = Shader::new_gd();
    shader.set_code(
        r#"shader_type canvas_item;
uniform sampler2D screen_texture : hint_screen_texture, repeat_disable, filter_linear;
uniform float blur_radius = 9.0;
uniform float milk_strength = 0.50;

void fragment() {
    vec2 px = SCREEN_PIXEL_SIZE * blur_radius;
    vec3 acc = texture(screen_texture, SCREEN_UV).rgb * 0.10;
    float wsum = 0.10;

    // Smooth 3-ring rotated Gaussian disc (36 taps) for creamy frosted glass with no ring ghosting.
    for (int ring = 1; ring <= 3; ring++) {
        float rf = float(ring) / 3.0;
        float w = exp(-rf * rf * 2.2);
        float angle_offset = float(ring) * 0.52359877;
        for (int i = 0; i < 12; i++) {
            float a = angle_offset + float(i) * 0.52359877;
            vec2 off = vec2(cos(a), sin(a)) * px * rf;
            acc += texture(screen_texture, SCREEN_UV + off).rgb * w;
            wsum += w;
        }
    }

    vec3 blurred = acc / wsum;
    vec3 milky = mix(blurred, vec3(0.95, 0.96, 0.98), milk_strength);
    COLOR = vec4(milky, 1.0);
}
"#,
    );

    let mut mat = ShaderMaterial::new_gd();
    mat.set_shader(&shader);

    let mut rect = ColorRect::new_alloc();
    rect.set_name("MilkyBlurBackdrop");
    rect.set_anchors_preset(LayoutPreset::FULL_RECT);
    rect.set_color(Color::from_rgba(0.95, 0.96, 0.98, 0.72));
    rect.set_material(&mat.upcast::<Material>());
    parent.add_child(&rect);
    rect
}

#[derive(Clone, Copy)]
enum ButtonVisualState {
    Normal,
    Hover,
    Pressed,
}

/// Reusable ornate winged game button (curved outer wing brackets, 4 corner crest peaks,
/// pointed diamond side caps with faceted gems, beveled metallic frame, glossy shaded inner
/// pill with top highlight & specular flare). Used for Start, Resume, Restart, and Home.
pub fn build_ornate_button(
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
    btn.set_clip_contents(false);

    let fancy_font = build_fancy_button_font();
    btn.add_theme_font_override("font", &fancy_font);
    btn.add_theme_font_size_override("font_size", font_size);
    btn.add_theme_color_override("font_color", Color::from_rgba(0.99, 0.99, 0.99, 1.0));
    btn.add_theme_color_override("font_hover_color", Color::WHITE);
    btn.add_theme_color_override("font_pressed_color", Color::from_rgba(0.88, 0.89, 0.92, 1.0));
    btn.add_theme_color_override("font_disabled_color", Color::from_rgba(0.70, 0.70, 0.72, 0.75));
    btn.add_theme_color_override("font_outline_color", Color::from_rgba(0.06, 0.07, 0.09, 0.92));
    btn.add_theme_constant_override("outline_size", 4);

    let tw = (width * 2.0).round() as i32;
    let th = (height * 2.0).round() as i32;

    let normal_sb = make_texture_stylebox(render_ornate_button_texture(
        tw,
        th,
        ButtonVisualState::Normal,
        true,
    ));
    let hover_sb = make_texture_stylebox(render_ornate_button_texture(
        tw,
        th,
        ButtonVisualState::Hover,
        true,
    ));
    let pressed_sb = make_texture_stylebox(render_ornate_button_texture(
        tw,
        th,
        ButtonVisualState::Pressed,
        true,
    ));

    btn.add_theme_stylebox_override("normal", &normal_sb.clone());
    btn.add_theme_stylebox_override("hover", &hover_sb);
    btn.add_theme_stylebox_override("pressed", &pressed_sb);
    btn.add_theme_stylebox_override("disabled", &normal_sb);
    btn.connect("pressed", &on_press);
    btn
}

/// Simpler streamlined version of the ornate game button (beveled metallic frame + glossy inner
/// pill with top highlight, without protruding outer wings) used for Home screen CHANGE buttons.
pub fn build_simple_ornate_button(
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
    if width > 0.0 {
        btn.set_custom_minimum_size(Vector2::new(width, height));
    } else {
        btn.set_h_size_flags(SizeFlags::EXPAND_FILL);
        btn.set_custom_minimum_size(Vector2::new(0.0, height));
    }
    btn.set_focus_mode(FocusMode::NONE);

    let bold_font = build_bold_ui_font();
    btn.add_theme_font_override("font", &bold_font);
    btn.add_theme_font_size_override("font_size", font_size);
    btn.add_theme_color_override("font_color", Color::WHITE);
    btn.add_theme_color_override("font_hover_color", Color::WHITE);
    btn.add_theme_color_override("font_pressed_color", Color::from_rgba(0.86, 0.87, 0.90, 1.0));
    btn.add_theme_color_override("font_disabled_color", Color::from_rgba(0.74, 0.76, 0.80, 0.85));
    btn.add_theme_color_override("font_outline_color", Color::from_rgba(0.05, 0.06, 0.08, 0.9));
    btn.add_theme_constant_override("outline_size", 3);

    let tex_w = if width > 0.0 { (width * 2.0).round() as i32 } else { 220 };
    let tex_h = (height * 2.0).round() as i32;

    let normal_sb = make_texture_stylebox(render_ornate_button_texture(
        tex_w,
        tex_h,
        ButtonVisualState::Normal,
        false,
    ));
    let hover_sb = make_texture_stylebox(render_ornate_button_texture(
        tex_w,
        tex_h,
        ButtonVisualState::Hover,
        false,
    ));
    let pressed_sb = make_texture_stylebox(render_ornate_button_texture(
        tex_w,
        tex_h,
        ButtonVisualState::Pressed,
        false,
    ));

    btn.add_theme_stylebox_override("normal", &normal_sb.clone());
    btn.add_theme_stylebox_override("hover", &hover_sb);
    btn.add_theme_stylebox_override("pressed", &pressed_sb);
    btn.add_theme_stylebox_override("disabled", &normal_sb);
    btn.connect("pressed", &on_press);
    btn
}

/// Simpler ornate arrow button (`<` or `>`) matching the streamlined CHANGE button style.
pub fn build_simple_ornate_arrow_button(
    name: &str,
    point_left: bool,
    width: f32,
    height: f32,
    on_press: Callable,
) -> Gd<Button> {
    let mut btn = build_simple_ornate_button(name, "", width, height, 13, on_press);

    let mut icon_wrap = Control::new_alloc();
    icon_wrap.set_anchors_preset(LayoutPreset::FULL_RECT);
    icon_wrap.set_mouse_filter(MouseFilter::IGNORE);

    let cx = width * 0.5;
    let cy = height * 0.5;
    let mut arrow = Polygon2D::new_alloc();
    arrow.set_color(Color::WHITE);
    let pts = if point_left {
        [
            Vector2::new(cx + 4.5, cy - 6.8),
            Vector2::new(cx - 5.2, cy),
            Vector2::new(cx + 4.5, cy + 6.8),
            Vector2::new(cx + 2.0, cy),
        ]
    } else {
        [
            Vector2::new(cx - 4.5, cy - 6.8),
            Vector2::new(cx + 5.2, cy),
            Vector2::new(cx - 4.5, cy + 6.8),
            Vector2::new(cx - 2.0, cy),
        ]
    };
    arrow.set_polygon(&PackedVector2Array::from(&pts));
    icon_wrap.add_child(&arrow);
    btn.add_child(&icon_wrap);
    btn
}

fn make_texture_stylebox(tex: Gd<Texture2D>) -> Gd<StyleBox> {
    let mut sb = StyleBoxTexture::new_gd();
    sb.set_texture(&tex);
    sb.upcast()
}

/// Procedurally renders a 2x-supersampled anti-aliased ornate game button texture:
/// - `full_winged = true`: curved outer flanking wings with mid notch, 4 corner crest peaks,
///   pointed diamond end-caps with faceted inset gems, metallic silver-ivory beveled frame,
///   and glossy sculpted obsidian-charcoal inner pill with top specular highlight & sparkle glint.
/// - `full_winged = false`: streamlined beveled metallic frame + glossy shaded inner pill.
fn render_ornate_button_texture(
    width: i32,
    height: i32,
    state: ButtonVisualState,
    full_winged: bool,
) -> Gd<Texture2D> {
    let w = width.max(32) as usize;
    let h = height.max(24) as usize;
    let mut rgba = vec![0u8; w * h * 4];

    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let press_dy = match state {
        ButtonVisualState::Pressed => 2.2,
        _ => 0.0,
    };
    let brightness = match state {
        ButtonVisualState::Normal => 1.0,
        ButtonVisualState::Hover => 1.12,
        ButtonVisualState::Pressed => 0.90,
    };

    // Proportions in pixels (at 2x supersampled resolution)
    let wing_margin = if full_winged { hf * 0.36 } else { 4.0 };
    let v_margin = if full_winged { hf * 0.13 } else { 4.0 };

    // Outer metallic frame half-extents (before pointed end caps)
    let frame_hx = (cx - wing_margin).max(12.0);
    let frame_hy = (cy - v_margin).max(8.0);
    let frame_r = if full_winged { frame_hy * 0.52 } else { frame_hy * 0.42 };

    // Inner glossy pill half-extents
    let inset_x = if full_winged { frame_hy * 0.36 } else { 8.0 };
    let inset_y = if full_winged { frame_hy * 0.20 } else { 6.5 };
    let inner_hx = (frame_hx - inset_x).max(6.0);
    let inner_hy = (frame_hy - inset_y).max(5.0);
    let inner_r = if full_winged { inner_hy * 0.45 } else { inner_hy * 0.32 };

    // Gem centers (in mirrored positive-x space)
    let gem_x = frame_hx + frame_hy * 0.14;
    let gem_r = frame_hy * 0.22;

    // Corner crest peak x-position
    let peak_x = (inner_hx - frame_hy * 0.08).max(inner_hx * 0.5);

    for py in 0..h {
        let y_raw = (py as f32 + 0.5) - cy - press_dy;
        let ay = y_raw.abs();
        let ny = (y_raw / frame_hy).clamp(-1.5, 1.5); // -1 at top, +1 at bottom

        for px in 0..w {
            let x_raw = (px as f32 + 0.5) - cx;
            let ax = x_raw.abs();

            // --- 1. Main beveled frame SDF (rounded box + pointed chevron ends + 4 corner peaks) ---
            let d_box = sdf_rounded_box(ax, ay, frame_hx, frame_hy, frame_r);

            // Pointed diamond side end-caps extending smoothly from left & right ends
            let cap_ext = if full_winged { frame_hy * 0.50 } else { frame_hy * 0.14 };
            let d_cap = if full_winged {
                // Diamond point at (frame_hx + cap_ext, 0)
                let tip_x = frame_hx + cap_ext;
                let slope = 0.92;
                let d_diag = ((ax - (tip_x - ay * slope)) * 0.72).max(ay - frame_hy * 0.72);
                d_diag.max(frame_hx - frame_hy * 0.55 - ax)
            } else {
                1e6
            };

            // 4 subtle sharp triangular crest peaks along top and bottom shoulders
            let d_peak = if full_winged {
                let dx_p = (ax - peak_x).abs();
                let dy_p = ay - frame_hy;
                // Triangle protruding upward/downward by `frame_hy * 0.18`
                let peak_h = frame_hy * 0.18;
                let tri = (dy_p + dx_p * 0.72 - peak_h).max(-dy_p - 4.0);
                tri
            } else {
                1e6
            };

            let d_frame = d_box.min(d_cap).min(d_peak);

            // --- 2. Flanking curved wing brackets (full_winged only) ---
            let d_wing = if full_winged {
                // Curved outer crescent bracket flanking each end, split by a crisp center notch!
                let wing_outer_hx = frame_hx + frame_hy * 0.66;
                let wing_outer_hy = frame_hy * 0.86;
                let outer_ell = sdf_rounded_box(ax, ay, wing_outer_hx, wing_outer_hy, wing_outer_hy * 0.88);
                let inner_cut = sdf_rounded_box(
                    ax,
                    ay,
                    frame_hx + frame_hy * 0.44,
                    frame_hy * 0.68,
                    frame_hy * 0.52,
                );
                let bracket = outer_ell.max(-inner_cut);
                // Keep only the outer left/right flanks beyond the shoulder + carve crisp mid-wing notch
                let flank_mask = (frame_hx - frame_hy * 0.18) - ax;
                let mid_notch = frame_hy * 0.24 - ay;
                bracket.max(flank_mask).max(mid_notch)
            } else {
                1e6
            };

            let d_outer = d_frame.min(d_wing);

            // --- 3. Inner glossy pill SDF ---
            let d_inner = sdf_rounded_box(ax, ay, inner_hx, inner_hy, inner_r);

            // --- 4. Faceted side diamond gem SDF ---
            let d_gem = if full_winged {
                ((ax - gem_x).abs() * 1.15 + ay * 1.0) - gem_r
            } else {
                1e6
            };
            let d_gem_bezel = if full_winged {
                ((ax - gem_x).abs() * 1.15 + ay * 1.0) - (gem_r + 4.5)
            } else {
                1e6
            };

            // --- Compose RGBA color with smooth anti-aliasing ---
            let mut col = [0.0_f32; 4];

            // Soft drop shadow / ambient grounding behind the button
            let shadow_d = d_outer - 1.5;
            if shadow_d < 9.0 {
                let s_alpha = ((1.0 - (shadow_d.max(0.0) / 9.0)).powf(2.0) * 0.34).clamp(0.0, 0.34);
                col = over(col, [0.04, 0.05, 0.07, s_alpha]);
            }

            // Outer dark outline rim around entire winged frame for crisp pop on light skies & milky blur
            let rim_outline_alpha = smoothstep(2.6, 0.8, d_outer);
            if rim_outline_alpha > 0.001 {
                col = over(col, [0.06, 0.07, 0.09, rim_outline_alpha]);
            }

            // Metallic silver-ivory beveled frame + wing brackets
            let metal_alpha = smoothstep(0.9, -0.9, d_outer);
            if metal_alpha > 0.001 {
                // Rich metallic vertical gradient: bright pearl-white highlight near top, cool silver
                // body, darker slate-silver bevel along bottom edge!
                let top_sheen = (-ny * 0.5 + 0.5).clamp(0.0, 1.0);
                let bevel_band = (1.0 - (d_outer.abs() / 6.0).clamp(0.0, 1.0)) * 0.14;
                let mut lum = 0.72 + 0.27 * top_sheen.powf(0.85) + bevel_band;
                if d_wing < d_frame {
                    // Wings slightly sleeker metallic silver
                    lum *= 0.94;
                }
                if ny > 0.55 {
                    lum *= 0.86;
                }
                // Subtle etched chevron accent on the pointed end-caps
                if full_winged && ax > inner_hx + 3.0 && d_gem_bezel < 2.2 && d_gem_bezel > -1.2 {
                    lum *= 0.42;
                }
                lum = (lum * brightness).clamp(0.0, 1.0);
                col = over(col, [lum, lum, (lum * 1.01).min(1.0), metal_alpha]);
            }

            // Faceted side diamond gem accent (left & right pointed end-caps)
            if full_winged && d_gem < 2.0 {
                let gem_a = smoothstep(1.0, -0.8, d_gem);
                if gem_a > 0.001 {
                    let gx = (ax - gem_x) / gem_r;
                    let gy = y_raw / gem_r;
                    // Top-left bright facet vs bottom-right obsidian facet
                    let facet_lum = if gx + gy < -0.15 {
                        0.96
                    } else if gy < 0.0 {
                        0.58
                    } else {
                        0.16
                    };
                    let l = (facet_lum * brightness).clamp(0.0, 1.0);
                    col = over(col, [l, l, l, gem_a]);
                }
            }

            // Crisp dark recessed channel right outside the inner pill
            let groove_alpha = smoothstep(3.8, 1.4, d_inner) * smoothstep(-0.8, 1.0, d_inner);
            if groove_alpha > 0.001 {
                col = over(col, [0.10, 0.11, 0.14, groove_alpha * 0.88]);
            }

            // Glossy obsidian-charcoal inner pill plaque
            let inner_alpha = smoothstep(0.9, -0.9, d_inner);
            if inner_alpha > 0.001 {
                let in_ny = (y_raw / inner_hy).clamp(-1.0, 1.0);
                // Deep sculpted obsidian vertical gradient with warm subtle studio bounce at bottom
                let mut base = if in_ny < 0.0 {
                    0.18 + 0.10 * (-in_ny)
                } else {
                    0.10 + 0.09 * in_ny * in_ny
                };

                // Subtle inner-edge bevel highlight
                let edge_dist = (-d_inner).max(0.0);
                if edge_dist < 4.5 {
                    let rim = 1.0 - edge_dist / 4.5;
                    base += if in_ny < 0.0 { rim * 0.14 } else { rim * 0.06 };
                }

                // Crisp glossy curved top glass highlight strip (just like the reference image!)
                let gloss_bar = smoothstep(-0.18, -0.78, in_ny)
                    * smoothstep(1.0, 0.84, ax / inner_hx)
                    * 0.24;
                base += gloss_bar;

                // Subtle bright specular star-flare pinpoint near upper-center-left
                let fx = (x_raw + inner_hx * 0.12) / (inner_hy * 0.85);
                let fy = (y_raw + inner_hy * 0.78) / (inner_hy * 0.36);
                let flare_d = (fx * fx + fy * fy).sqrt();
                let flare = (1.0 - flare_d.clamp(0.0, 1.0)).powf(3.0) * 0.72;
                base += flare;

                // Subtle faint geometric side chevrons inside the glossy pill (reference detail!)
                if full_winged && ax > inner_hx * 0.56 {
                    let chev = ((ax - inner_hx * 0.74 - ay * 0.85).abs() / 7.0).clamp(0.0, 1.0);
                    base += (1.0 - chev) * 0.045;
                }

                let l = (base * brightness).clamp(0.0, 1.0);
                col = over(col, [l, l, (l * 1.02).min(1.0), inner_alpha]);
            }

            let idx = (py * w + px) * 4;
            rgba[idx] = (col[0].clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 1] = (col[1].clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 2] = (col[2].clamp(0.0, 1.0) * 255.0) as u8;
            rgba[idx + 3] = (col[3].clamp(0.0, 1.0) * 255.0) as u8;
        }
    }

    let img = Image::create_from_data(
        width,
        height,
        false,
        ImageFormat::RGBA8,
        &PackedByteArray::from(rgba.as_slice()),
    )
    .expect("Failed to create procedural button image");
    ImageTexture::create_from_image(&img)
        .expect("Failed to create procedural button texture")
        .upcast()
}

fn sdf_rounded_box(ax: f32, ay: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let rad = r.min(hx).min(hy);
    let qx = ax - (hx - rad);
    let qy = ay - (hy - rad);
    let out_len = Vector2::new(qx.max(0.0), qy.max(0.0)).length();
    out_len + qx.max(qy).min(0.0) - rad
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let sa = src[3];
    let da = dst[3];
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        return [0.0; 4];
    }
    let inv = 1.0 / out_a;
    [
        (src[0] * sa + dst[0] * da * (1.0 - sa)) * inv,
        (src[1] * sa + dst[1] * da * (1.0 - sa)) * inv,
        (src[2] * sa + dst[2] * da * (1.0 - sa)) * inv,
        out_a,
    ]
}

/// Builds the crisp vector speaker icon used by the Home screen Sound toggle button.
/// Returns `(button, unmuted_waves_node, muted_cross_node)`.
pub fn build_sound_toggle_button(on_toggle: Callable) -> (Gd<Button>, Gd<Node2D>, Gd<Node2D>) {
    use godot::classes::{Line2D, StyleBoxEmpty};

    let mut btn = Button::new_alloc();
    btn.set_name("SoundToggleButton");
    btn.set_text("");
    btn.set_flat(true);
    btn.set_custom_minimum_size(Vector2::new(42.0, 42.0));
    btn.set_focus_mode(FocusMode::NONE);

    let empty = StyleBoxEmpty::new_gd().upcast::<StyleBox>();
    btn.add_theme_stylebox_override("normal", &empty);
    btn.add_theme_stylebox_override("hover", &empty);
    btn.add_theme_stylebox_override("pressed", &empty);
    btn.add_theme_stylebox_override("focus", &empty);
    btn.connect("pressed", &on_toggle);

    let mut icon_root = Node2D::new_alloc();
    icon_root.set_position(Vector2::new(21.0, 21.0));

    // Speaker body (white outer stroke + solid black inner cone)
    let speaker_outer_pts = PackedVector2Array::from(&[
        Vector2::new(-14.5, -6.5),
        Vector2::new(-7.5, -6.5),
        Vector2::new(1.5, -13.5),
        Vector2::new(1.5, 13.5),
        Vector2::new(-7.5, 6.5),
        Vector2::new(-14.5, 6.5),
    ]);
    let mut speaker_outline = Polygon2D::new_alloc();
    speaker_outline.set_color(Color::WHITE);
    speaker_outline.set_polygon(&speaker_outer_pts);
    icon_root.add_child(&speaker_outline);

    let speaker_pts = PackedVector2Array::from(&[
        Vector2::new(-12.5, -4.5),
        Vector2::new(-6.8, -4.5),
        Vector2::new(-0.3, -10.2),
        Vector2::new(-0.3, 10.2),
        Vector2::new(-6.8, 4.5),
        Vector2::new(-12.5, 4.5),
    ]);
    let mut speaker = Polygon2D::new_alloc();
    speaker.set_color(Color::BLACK);
    speaker.set_polygon(&speaker_pts);
    icon_root.add_child(&speaker);

    // Unmuted sound waves (two curved arcs with white outline + black inner stroke)
    let mut waves_node = Node2D::new_alloc();
    waves_node.set_name("SoundWaves");
    for (r, half_span) in [(6.5_f32, 0.78_f32), (11.5_f32, 0.86_f32)] {
        let mut pts = Vec::with_capacity(11);
        for i in 0..=10 {
            let frac = (i as f32) / 10.0;
            let a = -half_span + frac * (half_span * 2.0);
            pts.push(Vector2::new(2.0 + a.cos() * r, a.sin() * r));
        }
        let packed = PackedVector2Array::from(pts.as_slice());

        let mut arc_out = Line2D::new_alloc();
        arc_out.set_default_color(Color::WHITE);
        arc_out.set_width(5.8);
        arc_out.set_points(&packed);
        waves_node.add_child(&arc_out);

        let mut arc_in = Line2D::new_alloc();
        arc_in.set_default_color(Color::BLACK);
        arc_in.set_width(2.8);
        arc_in.set_points(&packed);
        waves_node.add_child(&arc_in);
    }
    icon_root.add_child(&waves_node);

    // Muted X cross (hidden when sound is enabled, shown when muted)
    let mut muted_node = Node2D::new_alloc();
    muted_node.set_name("MutedCross");
    muted_node.set_visible(false);
    for (a, b) in [
        (Vector2::new(4.0, -5.5), Vector2::new(14.0, 5.5)),
        (Vector2::new(14.0, -5.5), Vector2::new(4.0, 5.5)),
    ] {
        let packed = PackedVector2Array::from(&[a, b]);
        let mut x_out = Line2D::new_alloc();
        x_out.set_default_color(Color::WHITE);
        x_out.set_width(6.2);
        x_out.set_points(&packed);
        muted_node.add_child(&x_out);

        let mut x_in = Line2D::new_alloc();
        x_in.set_default_color(Color::BLACK);
        x_in.set_width(3.0);
        x_in.set_points(&packed);
        muted_node.add_child(&x_in);
    }
    icon_root.add_child(&muted_node);

    btn.add_child(&icon_root);
    (btn, waves_node, muted_node)
}

#[allow(dead_code)]
fn _keep_tau() -> f32 {
    TAU
}
