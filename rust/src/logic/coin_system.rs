use std::f32::consts::{PI, TAU};
use std::time::{SystemTime, UNIX_EPOCH};

use godot::classes::{
    Area2D, CircleShape2D, CollisionShape2D, Engine, FileAccess, Font, FontFile, FontVariation,
    Label, Line2D, Node2D, Polygon2D, control::MouseFilter, file_access::ModeFlags,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

use super::fuel_system::FUEL_FIRST_X;

const COIN_SAVE_PATH: &str = "user://tekdi_coins.dat";
const COIN_VALUES: [i32; 4] = [10, 20, 50, 100];
const COIN_SPACING_X: f32 = 58.0;
const COIN_TOP_CLEARANCE: f32 = 72.0;
/// Minimum horizontal clearance between any coin and any fuel pickup so they never overlap.
const FUEL_CLEARANCE_X: f32 = 135.0;

struct CoinPickup {
    area: Gd<Area2D>,
    x: f32,
    value: i32,
}

/// Manages stationary monochrome coins (`10`, `20`, `50`, `100`) spawned in random
/// bunches of 4–7 coins (guaranteed never to overlap fuel pickups), per-run coin tally,
/// and persistent total saved to local storage.
pub struct CoinSystem {
    pickups: Vec<CoinPickup>,
    next_bunch_x: f32,
    run_coins: i64,
    total_coins: i64,
    rng_state: u64,
    coin_font: Option<Gd<Font>>,
}

impl CoinSystem {
    pub fn new() -> Self {
        let time_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xA076_1D64_78BD_642F);
        Self {
            pickups: Vec::new(),
            next_bunch_x: 720.0,
            run_coins: 0,
            total_coins: 0,
            rng_state: time_seed ^ 0xA076_1D64_78BD_642F,
            coin_font: None,
        }
    }

    /// Loads saved coin balance from browser `localStorage` (on Web) / `user://` storage.
    pub fn load_persistent_coins(&mut self) {
        self.total_coins = load_saved_coins();
    }

    pub fn run_coins(&self) -> i64 {
        self.run_coins
    }

    pub fn total_coins(&self) -> i64 {
        self.total_coins
    }

    /// Resets per-run coins and clears active world coins (preserves saved `total_coins`).
    pub fn reset_run(&mut self) {
        self.clear_pickups();
        self.run_coins = 0;
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.next_bunch_x = 640.0 + self.next_f32() * 280.0;
    }

    pub fn clear_pickups(&mut self) {
        for mut pickup in self.pickups.drain(..) {
            pickup.area.queue_free();
        }
    }

    /// Adds coins earned during gameplay (from pickups or flips) to BOTH the current run
    /// tally and persistent local storage immediately.
    pub fn add_coins(&mut self, amount: i64) {
        if amount <= 0 {
            return;
        }
        self.run_coins += amount;
        self.total_coins += amount;
        save_total_coins(self.total_coins);
    }

    /// Spawns upcoming stationary coin bunches (never overlapping fuel cans) and checks
    /// collection against the vehicle. Returns collected denominations for audio feedback.
    pub fn update_pickups<F>(
        &mut self,
        world_parent: &mut Node2D,
        focus_x: f32,
        surface_y: F,
        sample_ceiling: Option<fn(f32) -> f32>,
        fuel_interval_px: f32,
        is_water: bool,
    ) -> Vec<i32>
    where
        F: Fn(f32) -> f32,
    {
        while self.next_bunch_x < focus_x + 2600.0 {
            let count = 4 + ((self.next_f32() * 4.0) as usize).min(3); // 4..=7 coins
            let bunch_value = self.pick_coin_value();
            let bunch_span = ((count.saturating_sub(1)) as f32) * COIN_SPACING_X;

            // Guarantee no coin in this bunch ever overlaps any fuel pickup X location.
            let start_x = avoid_fuel_overlap(self.next_bunch_x, bunch_span, fuel_interval_px);

            // In overhead-obstacle stages (Cavern), occasionally elevate a bunch into mid-air
            // while maintaining safe clearance below the ceiling.
            let mid_air_frac = if sample_ceiling.is_some() && self.next_f32() < 0.55 {
                0.22 + self.next_f32() * 0.58
            } else {
                0.0
            };

            let font = self.ensure_coin_font();
            for idx in 0..count {
                let fx = start_x + (idx as f32) * COIN_SPACING_X;
                let norm = if count > 1 {
                    (idx as f32) / ((count - 1) as f32)
                } else {
                    0.5
                };
                // For non-helicopter scenes, place every coin at a fixed height from the surface.
                // Only the overhead-obstacle (Cavern) stage adds arc lift / aerial elevation.
                let arc_lift = if sample_ceiling.is_some() {
                    (norm * PI).sin() * 24.0
                } else {
                    0.0
                };
                let base_clearance = if is_water { 54.0 } else { 34.0 };
                let ground_coin_y = surface_y(fx) - base_clearance - arc_lift;

                let fy = if let Some(ceiling_fn) = sample_ceiling {
                    let top_safe_y = (ceiling_fn(fx) + COIN_TOP_CLEARANCE).min(ground_coin_y);
                    let elevated_y = ground_coin_y - (ground_coin_y - top_safe_y) * mid_air_frac;
                    elevated_y.max(top_safe_y)
                } else {
                    ground_coin_y
                };

                let val = if idx == count / 2 && self.next_f32() < 0.25 {
                    upgrade_coin_value(bunch_value)
                } else {
                    bunch_value
                };

                let pickup = spawn_world_coin(world_parent, Vector2::new(fx, fy), val, &font);
                self.pickups.push(pickup);
            }

            self.next_bunch_x = start_x + bunch_span + 620.0 + self.next_f32() * 640.0;
        }

        let mut collected_values = Vec::new();
        let mut gained_total = 0_i64;
        let mut i = 0;
        while i < self.pickups.len() {
            let px = self.pickups[i].x;
            let should_remove = if self.pickups[i].area.has_overlapping_bodies() {
                let val = self.pickups[i].value;
                collected_values.push(val);
                gained_total += val as i64;
                true
            } else {
                px < focus_x - 2000.0
            };

            if should_remove {
                let mut item = self.pickups.remove(i);
                item.area.queue_free();
            } else {
                i += 1;
            }
        }

        if gained_total > 0 {
            self.add_coins(gained_total);
        }

        collected_values
    }

    fn pick_coin_value(&mut self) -> i32 {
        let r = self.next_f32();
        if r < 0.38 {
            COIN_VALUES[0] // 10
        } else if r < 0.70 {
            COIN_VALUES[1] // 20
        } else if r < 0.90 {
            COIN_VALUES[2] // 50
        } else {
            COIN_VALUES[3] // 100
        }
    }

    fn ensure_coin_font(&mut self) -> Gd<Font> {
        if let Some(font) = &self.coin_font {
            return font.clone();
        }
        let font = build_bold_ui_font();
        self.coin_font = Some(font.clone());
        font
    }

    fn next_f32(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1);
        let bits = ((self.rng_state >> 40) as u32) & 0x00FF_FFFF;
        (bits as f32) / (0x0100_0000 as f32)
    }
}

/// Shifts a coin bunch's starting X past any nearby fuel pickup (`FUEL_FIRST_X + k * interval`)
/// so no coin can ever overlap or share the same horizontal zone as a fuel can.
fn avoid_fuel_overlap(mut start_x: f32, bunch_span: f32, fuel_interval_px: f32) -> f32 {
    if fuel_interval_px <= 1.0 {
        return start_x;
    }
    for _ in 0..4 {
        let end_x = start_x + bunch_span;
        let k_start = ((start_x - FUEL_CLEARANCE_X - FUEL_FIRST_X) / fuel_interval_px)
            .floor()
            .max(0.0) as i32;
        let k_end = ((end_x + FUEL_CLEARANCE_X - FUEL_FIRST_X) / fuel_interval_px)
            .ceil()
            .max(0.0) as i32;

        let mut shifted = false;
        for k in k_start..=k_end {
            let fuel_x = FUEL_FIRST_X + (k as f32) * fuel_interval_px;
            if fuel_x >= start_x - FUEL_CLEARANCE_X && fuel_x <= end_x + FUEL_CLEARANCE_X {
                start_x = fuel_x + FUEL_CLEARANCE_X + 20.0;
                shifted = true;
                break;
            }
        }
        if !shifted {
            break;
        }
    }
    start_x
}

fn upgrade_coin_value(v: i32) -> i32 {
    match v {
        10 => 20,
        20 => 50,
        50 => 100,
        _ => 100,
    }
}

const SPACE_MONO_BOLD_BYTES: &[u8] = include_bytes!("../../../assets/fonts/SpaceMono-Bold.ttf");
const SPACE_MONO_BOLD_ITALIC_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/SpaceMono-BoldItalic.ttf");

/// Bundled bold geometric monospace font (`SpaceMono-Bold.ttf`) embedded via `FontFile`
/// so it renders identically across Desktop and WebGL 2.0 builds with zero import issues.
pub fn build_bold_ui_font() -> Gd<Font> {
    let mut ff = FontFile::new_gd();
    ff.set_data(&PackedByteArray::from(SPACE_MONO_BOLD_BYTES));
    let mut var = FontVariation::new_gd();
    var.set_base_font(&ff);
    var.set_variation_embolden(0.14);
    var.upcast()
}

/// Bundled bold italic geometric monospace font (`SpaceMono-BoldItalic.ttf`) giving ornate
/// game buttons (`Start`, `Resume`, `Restart`, `Home`) a bold, fancy, arcade look.
pub fn build_fancy_button_font() -> Gd<Font> {
    let mut ff = FontFile::new_gd();
    ff.set_data(&PackedByteArray::from(SPACE_MONO_BOLD_ITALIC_BYTES));
    let mut var = FontVariation::new_gd();
    var.set_base_font(&ff);
    var.set_variation_embolden(0.18);
    var.upcast()
}

fn spawn_world_coin(
    parent: &mut Node2D,
    pos: Vector2,
    value: i32,
    font: &Gd<Font>,
) -> CoinPickup {
    let radius = match value {
        10 => 16.0,
        20 => 17.0,
        50 => 18.0,
        _ => 19.5,
    };

    let mut area = Area2D::new_alloc();
    area.set_name(&format!("Coin_{value}"));
    area.set_position(pos);
    area.set_z_index(2);
    area.set_collision_layer(8);
    area.set_collision_mask(2);

    let mut shape = CircleShape2D::new_gd();
    shape.set_radius(radius + 6.0);
    let mut collider = CollisionShape2D::new_alloc();
    collider.set_shape(&shape);
    area.add_child(&collider);

    let mut visual = Node2D::new_alloc();
    visual.set_name("CoinVisual");
    build_world_coin_visual(&mut visual, value, radius, font);
    area.add_child(&visual);

    parent.add_child(&area);
    CoinPickup {
        area,
        x: pos.x,
        value,
    }
}

/// Draws a crisp, detailed black-and-white minted coin with milled bezel ticks,
/// double-ring rim contrast, specular crescent glint, and bold mono denomination text.
pub fn build_world_coin_visual(parent: &mut Node2D, value: i32, radius: f32, font: &Gd<Font>) {
    let mut halo = Polygon2D::new_alloc();
    halo.set_color(Color::WHITE);
    halo.set_polygon(&ring_disc(radius + 2.2, 28));
    parent.add_child(&halo);

    let mut outer_rim = Polygon2D::new_alloc();
    outer_rim.set_color(Color::BLACK);
    outer_rim.set_polygon(&ring_disc(radius, 28));
    parent.add_child(&outer_rim);

    let tick_count = 12usize;
    for t in 0..tick_count {
        let a = (t as f32) * (TAU / tick_count as f32);
        let dir = Vector2::new(a.cos(), a.sin());
        let mut tick = Line2D::new_alloc();
        tick.set_default_color(Color::from_rgba(1.0, 1.0, 1.0, 0.72));
        tick.set_width(1.25);
        tick.set_points(&PackedVector2Array::from(&[
            dir * (radius - 2.3),
            dir * (radius - 0.5),
        ]));
        parent.add_child(&tick);
    }

    let mut inner_ring = Polygon2D::new_alloc();
    inner_ring.set_color(Color::WHITE);
    inner_ring.set_polygon(&ring_disc(radius - 2.6, 26));
    parent.add_child(&inner_ring);

    let mut face = Polygon2D::new_alloc();
    face.set_color(Color::BLACK);
    face.set_polygon(&ring_disc(radius - 4.1, 26));
    parent.add_child(&face);

    let mut glint_pts = Vec::with_capacity(9);
    let glint_r = radius - 5.5;
    for i in 0..=8 {
        let frac = (i as f32) / 8.0;
        let a = -2.65 + frac * 0.95;
        glint_pts.push(Vector2::new(a.cos() * glint_r, a.sin() * glint_r));
    }
    let mut glint = Line2D::new_alloc();
    glint.set_default_color(Color::from_rgba(1.0, 1.0, 1.0, 0.85));
    glint.set_width(1.3);
    glint.set_points(&PackedVector2Array::from(glint_pts.as_slice()));
    parent.add_child(&glint);

    let font_size = match value {
        100 => 10,
        50 => 12,
        _ => 11,
    };
    let mut lbl = Label::new_alloc();
    lbl.set_text(&format!("{value}"));
    lbl.set_position(Vector2::new(-radius, -radius * 0.62));
    lbl.set_size(Vector2::new(radius * 2.0, radius * 1.24));
    lbl.set_horizontal_alignment(HorizontalAlignment::CENTER);
    lbl.set_vertical_alignment(VerticalAlignment::CENTER);
    lbl.set_mouse_filter(MouseFilter::IGNORE);
    lbl.add_theme_font_override("font", font);
    lbl.add_theme_font_size_override("font_size", font_size);
    lbl.add_theme_color_override("font_color", Color::WHITE);
    parent.add_child(&lbl);
}

fn ring_disc(radius: f32, segments: usize) -> PackedVector2Array {
    let mut pts = Vec::with_capacity(segments);
    for i in 0..segments {
        let a = (i as f32) * (TAU / segments as f32);
        pts.push(Vector2::new(a.cos() * radius, a.sin() * radius));
    }
    PackedVector2Array::from(pts.as_slice())
}

/// Reads persisted coin count from browser `window.localStorage` (on Web) with fallback to `user://`.
fn load_saved_coins() -> i64 {
    let engine = Engine::singleton();
    if engine.has_singleton("JavaScriptBridge") {
        if let Some(mut js) = engine.get_singleton("JavaScriptBridge") {
            let code = GString::from(
                "(function(){try{return window.localStorage.getItem('tekdi_coins')||'';}catch(e){return '';}})()",
            );
            let res = js.call("eval", &[code.to_variant()]);
            let s = res.to_string();
            if let Ok(val) = s.trim().parse::<i64>() {
                return val.max(0);
            }
        }
    }

    if FileAccess::file_exists(COIN_SAVE_PATH) {
        if let Some(file) = FileAccess::open(COIN_SAVE_PATH, ModeFlags::READ) {
            let text = file.get_as_text().to_string();
            if let Ok(val) = text.trim().parse::<i64>() {
                return val.max(0);
            }
        }
    }
    0
}

/// Persists total coins to browser `window.localStorage` (on Web) AND `user://` local storage.
fn save_total_coins(total: i64) {
    let clamped = total.max(0);
    let engine = Engine::singleton();
    if engine.has_singleton("JavaScriptBridge") {
        if let Some(mut js) = engine.get_singleton("JavaScriptBridge") {
            let code = GString::from(&format!(
                "(function(){{try{{window.localStorage.setItem('tekdi_coins','{clamped}');}}catch(e){{}}}})()"
            ));
            js.call("eval", &[code.to_variant()]);
        }
    }

    if let Some(mut file) = FileAccess::open(COIN_SAVE_PATH, ModeFlags::WRITE) {
        file.store_string(&format!("{clamped}"));
    }
}
