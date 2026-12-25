/// Points awarded for a single flip before continuous combo multiplication.
pub const BASE_FLIP_POINTS: i32 = 1000;
/// Points earned per meter climbed.
pub const POINTS_PER_METER: i32 = 10;

pub struct ScoreSystem {
    distance_score: i32,
    bonus_score: i32,
    continuous_flip_combo: i32,
}

impl ScoreSystem {
    pub fn new() -> Self {
        Self {
            distance_score: 0,
            bonus_score: 0,
            continuous_flip_combo: 0,
        }
    }

    pub fn reset(&mut self) {
        self.distance_score = 0;
        self.bonus_score = 0;
        self.continuous_flip_combo = 0;
    }

    pub fn score(&self) -> i32 {
        self.distance_score + self.bonus_score
    }

    /// Increases score monotonically as the player climbs farther.
    pub fn update_distance(&mut self, distance_m: f32) {
        let meters = distance_m.max(0.0).floor() as i32;
        let pts = meters * POINTS_PER_METER;
        if pts > self.distance_score {
            self.distance_score = pts;
        }
    }

    /// Call whenever the vehicle completes one or more flips while airborne.
    /// Returns the list of individual `+points` awards (with continuous multiplier applied)
    /// so the HUD can display `+score` popups for each flip.
    pub fn record_flips(&mut self, flip_count: i32) -> Vec<i32> {
        let mut awards = Vec::new();
        for _ in 0..flip_count.max(0) {
            self.continuous_flip_combo += 1;
            let pts = BASE_FLIP_POINTS * self.continuous_flip_combo;
            self.bonus_score += pts;
            awards.push(pts);
        }
        awards
    }

    pub fn current_combo(&self) -> i32 {
        self.continuous_flip_combo
    }

    /// Resets the continuous flip multiplier once the vehicle lands back on the terrain.
    pub fn on_landed(&mut self) {
        self.continuous_flip_combo = 0;
    }
}
