use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};

use crate::types::Move;

pub const BOUND_NONE: u8 = 0;
pub const BOUND_EXACT: u8 = 1;
pub const BOUND_LOWER: u8 = 2; // Beta cutoff (score >= beta)
pub const BOUND_UPPER: u8 = 3; // Fail-low (score <= alpha)

pub const MATE_SCORE: i32 = 30_000;
pub const MATE_THRESHOLD: i32 = 29_000;

#[derive(Copy, Clone, Debug)]
pub struct TTEntry {
    pub best_move: Move,
    pub score: i32,
    pub depth: i32,
    pub bound: u8,
}

struct AtomicSlot {
    key_xor: AtomicU64,
    data: AtomicU64,
}

impl AtomicSlot {
    fn new() -> Self {
        Self {
            key_xor: AtomicU64::new(0),
            data: AtomicU64::new(0),
        }
    }
}

/// Lockless shared Transposition Table safe for Lazy SMP multi-threading.
pub struct TranspositionTable {
    slots: Vec<AtomicSlot>,
    mask: usize,
    age: AtomicU8,
}

impl TranspositionTable {
    pub fn new(mb: usize) -> Self {
        let bytes = mb.max(1) * 1024 * 1024;
        let entry_size = std::mem::size_of::<AtomicSlot>();
        let mut count = (bytes / entry_size).max(1024);
        // Power of two for fast bitmask indexing
        count = count.next_power_of_two() >> 1;
        if count < 1024 {
            count = 1024;
        }
        let mut slots = Vec::with_capacity(count);
        for _ in 0..count {
            slots.push(AtomicSlot::new());
        }
        Self {
            slots,
            mask: count - 1,
            age: AtomicU8::new(1),
        }
    }

    pub fn resize(&mut self, mb: usize) {
        *self = Self::new(mb);
    }

    pub fn clear(&self) {
        for slot in &self.slots {
            slot.key_xor.store(0, Ordering::Relaxed);
            slot.data.store(0, Ordering::Relaxed);
        }
        self.age.store(1, Ordering::Relaxed);
    }

    pub fn new_search(&self) {
        let cur = self.age.load(Ordering::Relaxed);
        let next = (cur.wrapping_add(1)) & 0x3F;
        self.age.store(if next == 0 { 1 } else { next }, Ordering::Relaxed);
    }

    #[inline(always)]
    fn pack(best_move: Move, score: i32, depth: i32, bound: u8, age: u8) -> u64 {
        let m = best_move.0 as u64;
        let s = (score.clamp(-32_000, 32_000) as i16 as u16) as u64;
        let d = (depth.clamp(0, 255) as u8) as u64;
        let b = (bound & 3) as u64;
        let a = (age & 0x3F) as u64;
        m | (s << 16) | (d << 32) | (b << 40) | (a << 42)
    }

    #[inline(always)]
    fn unpack(data: u64) -> (Move, i32, i32, u8, u8) {
        let best_move = Move((data & 0xFFFF) as u16);
        let score = (((data >> 16) & 0xFFFF) as u16 as i16) as i32;
        let depth = ((data >> 32) & 0xFF) as i32;
        let bound = ((data >> 40) & 3) as u8;
        let age = ((data >> 42) & 0x3F) as u8;
        (best_move, score, depth, bound, age)
    }

    #[inline(always)]
    pub fn probe(&self, key: u64, ply: i32) -> Option<TTEntry> {
        let idx = (key as usize) & self.mask;
        let slot = &self.slots[idx];
        let data = slot.data.load(Ordering::Relaxed);
        let key_xor = slot.key_xor.load(Ordering::Relaxed);
        if data == 0 || (key_xor ^ data) != key {
            return None;
        }
        let (best_move, raw_score, depth, bound, _age) = Self::unpack(data);
        if bound == BOUND_NONE {
            return None;
        }
        Some(TTEntry {
            best_move,
            score: score_from_tt(raw_score, ply),
            depth,
            bound,
        })
    }

    #[inline(always)]
    pub fn store(&self, key: u64, best_move: Move, score: i32, depth: i32, bound: u8, ply: i32) {
        let idx = (key as usize) & self.mask;
        let slot = &self.slots[idx];
        let age = self.age.load(Ordering::Relaxed);

        // Replacement policy: always replace if empty, different age, exact bound, or depth >= existing - 2
        let old_data = slot.data.load(Ordering::Relaxed);
        if old_data != 0 {
            let old_key = slot.key_xor.load(Ordering::Relaxed) ^ old_data;
            let (old_move, _, old_depth, _, old_age) = Self::unpack(old_data);
            if old_key == key && bound != BOUND_EXACT && depth + 2 < old_depth && old_age == age {
                return;
            }
            // Preserve existing TT move if new entry has no move for same key
            let mv = if best_move.is_none() && old_key == key {
                old_move
            } else {
                best_move
            };
            let packed = Self::pack(mv, score_to_tt(score, ply), depth, bound, age);
            slot.key_xor.store(key ^ packed, Ordering::Relaxed);
            slot.data.store(packed, Ordering::Relaxed);
            return;
        }

        let packed = Self::pack(best_move, score_to_tt(score, ply), depth, bound, age);
        slot.key_xor.store(key ^ packed, Ordering::Relaxed);
        slot.data.store(packed, Ordering::Relaxed);
    }

    /// Returns hash usage in permille (0..1000) for UCI info.
    pub fn hashfull(&self) -> usize {
        let age = self.age.load(Ordering::Relaxed);
        let sample = 1000.min(self.slots.len());
        let mut used = 0usize;
        for i in 0..sample {
            let data = self.slots[i].data.load(Ordering::Relaxed);
            if data != 0 {
                let (_, _, _, bound, entry_age) = Self::unpack(data);
                if bound != BOUND_NONE && entry_age == age {
                    used += 1;
                }
            }
        }
        (used * 1000) / sample
    }
}

#[inline(always)]
fn score_to_tt(score: i32, ply: i32) -> i32 {
    if score > MATE_THRESHOLD {
        score + ply
    } else if score < -MATE_THRESHOLD {
        score - ply
    } else {
        score
    }
}

#[inline(always)]
fn score_from_tt(score: i32, ply: i32) -> i32 {
    if score > MATE_THRESHOLD {
        score - ply
    } else if score < -MATE_THRESHOLD {
        score + ply
    } else {
        score
    }
}
