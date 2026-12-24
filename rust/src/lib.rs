mod app;
mod logic;
mod scenes;
mod screens;
mod vehicles;

use godot::prelude::*;

pub use app::TekdiGame;

struct TekdiExtension;

#[gdextension]
unsafe impl ExtensionLibrary for TekdiExtension {}
