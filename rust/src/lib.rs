mod car;
mod game;
mod terrain;

use godot::prelude::*;

pub use game::HillClimbGame;

struct TekdiExtension;

#[gdextension]
unsafe impl ExtensionLibrary for TekdiExtension {}
