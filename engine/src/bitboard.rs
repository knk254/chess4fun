use crate::types::{Color, Square};

pub const FILE_A: u64 = 0x0101_0101_0101_0101;
pub const FILE_B: u64 = FILE_A << 1;
pub const FILE_G: u64 = FILE_A << 6;
pub const FILE_H: u64 = FILE_A << 7;

pub const RANK_1: u64 = 0x0000_0000_0000_00FF;
pub const RANK_2: u64 = RANK_1 << 8;
pub const RANK_3: u64 = RANK_1 << 16;
pub const RANK_4: u64 = RANK_1 << 24;
pub const RANK_5: u64 = RANK_1 << 32;
pub const RANK_6: u64 = RANK_1 << 40;
pub const RANK_7: u64 = RANK_1 << 48;
pub const RANK_8: u64 = RANK_1 << 56;

/// Returns the lowest set square and removes it from the board.
#[inline(always)]
pub fn pop_lsb(bb: &mut u64) -> Square {
    let sq = bb.trailing_zeros() as Square;
    *bb &= *bb - 1;
    sq
}

#[inline(always)]
pub const fn bit(sq: Square) -> u64 {
    1u64 << sq
}

/// All squares attacked by a set of knights (a1 = bit 0, h8 = bit 63).
#[inline(always)]
pub const fn knight_attacks_bb(n: u64) -> u64 {
    let l1 = (n >> 1) & !FILE_H;
    let l2 = (n >> 2) & !(FILE_G | FILE_H);
    let r1 = (n << 1) & !FILE_A;
    let r2 = (n << 2) & !(FILE_A | FILE_B);
    let one = l1 | r1;
    let two = l2 | r2;
    (one << 16) | (one >> 16) | (two << 8) | (two >> 8)
}

/// All squares attacked by a set of kings.
#[inline(always)]
pub const fn king_attacks_bb(mut k: u64) -> u64 {
    let mut attacks = ((k << 1) & !FILE_A) | ((k >> 1) & !FILE_H);
    k |= attacks;
    attacks |= (k << 8) | (k >> 8);
    attacks
}

#[inline(always)]
pub const fn white_pawn_attacks_bb(pawns: u64) -> u64 {
    ((pawns << 7) & !FILE_H) | ((pawns << 9) & !FILE_A)
}

#[inline(always)]
pub const fn black_pawn_attacks_bb(pawns: u64) -> u64 {
    ((pawns >> 9) & !FILE_H) | ((pawns >> 7) & !FILE_A)
}

pub const KNIGHT_ATTACKS: [u64; 64] = {
    let mut table = [0u64; 64];
    let mut sq = 0;
    while sq < 64 {
        table[sq] = knight_attacks_bb(1u64 << sq);
        sq += 1;
    }
    table
};

pub const KING_ATTACKS: [u64; 64] = {
    let mut table = [0u64; 64];
    let mut sq = 0;
    while sq < 64 {
        table[sq] = king_attacks_bb(1u64 << sq);
        sq += 1;
    }
    table
};

pub const PAWN_ATTACKS: [[u64; 64]; 2] = {
    let mut table = [[0u64; 64]; 2];
    let mut sq = 0;
    while sq < 64 {
        let b = 1u64 << sq;
        table[0][sq] = white_pawn_attacks_bb(b);
        table[1][sq] = black_pawn_attacks_bb(b);
        sq += 1;
    }
    table
};

#[inline(always)]
pub const fn knight_attacks(sq: Square) -> u64 {
    KNIGHT_ATTACKS[sq as usize]
}

#[inline(always)]
pub const fn king_attacks(sq: Square) -> u64 {
    KING_ATTACKS[sq as usize]
}

#[inline(always)]
pub const fn pawn_attacks(color: Color, sq: Square) -> u64 {
    PAWN_ATTACKS[color as usize][sq as usize]
}

/// File masks for pawn evaluation (passed/isolated pawns)
pub const FILE_MASKS: [u64; 8] = {
    let mut m = [0u64; 8];
    let mut f = 0;
    while f < 8 {
        m[f] = FILE_A << f;
        f += 1;
    }
    m
};

pub const ADJACENT_FILES: [u64; 8] = {
    let mut m = [0u64; 8];
    let mut f = 0;
    while f < 8 {
        let mut adj = 0u64;
        if f > 0 {
            adj |= FILE_A << (f - 1);
        }
        if f < 7 {
            adj |= FILE_A << (f + 1);
        }
        m[f] = adj;
        f += 1;
    }
    m
};

pub const PASSED_PAWN_MASK: [[u64; 64]; 2] = {
    let mut table = [[0u64; 64]; 2];
    let mut sq = 0;
    while sq < 64 {
        let f = sq & 7;
        let r = sq >> 3;
        let files = FILE_MASKS[f] | ADJACENT_FILES[f];

        // White: ranks strictly above r
        let mut white_ranks = 0u64;
        let mut rr = r + 1;
        while rr < 8 {
            white_ranks |= RANK_1 << (rr * 8);
            rr += 1;
        }
        table[0][sq] = files & white_ranks;

        // Black: ranks strictly below r
        let mut black_ranks = 0u64;
        let mut rr = 0;
        while rr < r {
            black_ranks |= RANK_1 << (rr * 8);
            rr += 1;
        }
        table[1][sq] = files & black_ranks;

        sq += 1;
    }
    table
};
