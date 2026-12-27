pub mod game_over;
pub mod home;
pub mod hud;
pub mod pause_modal;
pub mod ui_components;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppScreen {
    Home,
    Playing,
}
