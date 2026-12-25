/// Points awarded for a single flip before continuous combo multiplication.
pub const BASE_FLIP_POINTS: i32 = 1000;

pub struct ScoreSystem {
    score: i32,
    continuous_flip_combo: i32,
}

impl ScoreSystem {
    pub fn new() -> Self {
        Self {
            score: 0,
            continuous_flip_combo: 0,
        }
    }

    pub fn reset(&mut self) {
        self.score = 0;
        self.continuous_flip_combo = 0;
    }

    pub fn score(&self) -> i32 {
        self.score
    }

    /// Call whenever the vehicle completes one or more flips while airborne.
    /// Returns the list of individual `+points` awards (with continuous multiplier applied)
    /// so the HUD can display `+score` popups for each flip.
    pub fn record_flips(&mut self, flip_count: i32) -> Vec<i32> {
        let mut awards = Vec::new();
        for _ in 0..flip_count.max(0) {
            self.continuous_flip_combo += 1;
            let pts = BASE_FLIP_POINTS * self.continuous_flip_combo;
            self.score += pts;
            awards.push(pts);
        }
        awards
    }

    /// Resets the continuous flip multiplier once the vehicle lands back on the terrain.
    pub fn on_landed(&mut self) {
        self.continuous_flip_combo = 0;
    }
}
