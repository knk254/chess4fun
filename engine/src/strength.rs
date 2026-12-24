//! Elo-based strength limiting (UCI_LimitStrength / UCI_Elo).
//!
//! Approach: every legal root move is scored with a depth-limited search, then a
//! random "human error" term is added before picking the best. Lower Elo means a
//! shallower search and larger noise, so weak levels miss tactics and drift,
//! while forced mates are never hidden by noise.

pub const MIN_ELO: u32 = 500;
pub const MAX_ELO: u32 = 3000;

/// Returns (search depth, noise amplitude in centipawns) for a target Elo.
pub fn elo_params(elo: u32) -> (i32, i32) {
    let elo = elo.clamp(MIN_ELO, MAX_ELO) as i32;
    let depth = if elo < 700 {
        1
    } else if elo < 1000 {
        2
    } else if elo < 1300 {
        3
    } else if elo < 1600 {
        4
    } else if elo < 1900 {
        5
    } else if elo < 2200 {
        6
    } else if elo < 2500 {
        7
    } else if elo < 2800 {
        8
    } else {
        9
    };
    // Noise = amp * (u1+u2+u3)/3, roughly bell-shaped with sd of about amp/3.
    let amp = (MAX_ELO as i32 - elo) / 4;
    (depth, amp)
}

/// Small xorshift RNG; no external crates needed.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// Uniform in [-1.0, 1.0].
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }

    /// Bell-shaped noise in [-amp, amp].
    pub fn noise(&mut self, amp: i32) -> i32 {
        if amp <= 0 {
            return 0;
        }
        let s = (self.unit() + self.unit() + self.unit()) / 3.0;
        (s * amp as f64) as i32
    }
}
