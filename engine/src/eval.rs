use crate::bitboard::{pop_lsb, PASSED_PAWN_MASK};
use crate::board::Board;
use crate::magic::{bishop_attacks, rook_attacks};
use crate::types::{sq_rank, Color, Move, PieceType, Square};

pub const SEE_VALUES: [i32; 6] = [100, 320, 330, 500, 900, 20000];

// PeSTO Middlegame & Endgame material values
const MG_VALUE: [i32; 6] = [82, 337, 365, 477, 1025, 0];
const EG_VALUE: [i32; 6] = [94, 281, 297, 512, 936, 0];
const GAMEPHASE_INC: [i32; 6] = [0, 1, 1, 2, 4, 0];

// PeSTO Piece-Square Tables (indexed a8=0 .. h1=63)
#[rustfmt::skip]
const MG_PAWN_TABLE: [i32; 64] = [
      0,   0,   0,   0,   0,   0,  0,   0,
     98, 134,  61,  95,  68, 126, 34, -11,
     -6,   7,  26,  31,  65,  56, 25, -20,
    -14,  13,   6,  21,  23,  12, 17, -23,
    -27,  -2,  -5,  12,  17,   6, 10, -25,
    -26,  -4,  -4, -10,   3,   3, 33, -12,
    -35,  -1, -20, -23, -15,  24, 38, -22,
      0,   0,   0,   0,   0,   0,  0,   0,
];

#[rustfmt::skip]
const EG_PAWN_TABLE: [i32; 64] = [
      0,   0,   0,   0,   0,   0,   0,   0,
    178, 173, 158, 134, 147, 132, 165, 187,
     94, 100,  85,  67,  56,  53,  82,  84,
     32,  24,  13,   5,  -2,   4,  17,  17,
     13,   9,  -3,  -7,  -7,  -8,   3,  -1,
      4,   7,  -6,   1,   0,  -5,  -1,  -8,
     13,   8,   8,  10,  13,   0,   2,  -7,
      0,   0,   0,   0,   0,   0,   0,   0,
];

#[rustfmt::skip]
const MG_KNIGHT_TABLE: [i32; 64] = [
    -167, -89, -34, -49,  61, -97, -15, -107,
     -73, -41,  72,  36,  23,  62,   7,  -17,
     -47,  60,  37,  65,  84, 129,  73,   44,
      -9,  17,  19,  53,  37,  69,  18,   22,
     -13,   4,  16,  13,  28,  19,  21,   -8,
     -23,  -9,  12,  10,  19,  17,  25,  -16,
     -29, -53, -12,  -3,  -1,  18, -14,  -19,
    -105, -21, -58, -33, -17, -28, -19,  -23,
];

#[rustfmt::skip]
const EG_KNIGHT_TABLE: [i32; 64] = [
    -58, -38, -13, -28, -31, -27, -63, -99,
    -25,  -8, -25,  -2,  -9, -25, -24, -52,
    -24, -20,  10,   9,  -1,  -9, -19, -41,
    -17,   3,  22,  22,  22,  11,   8, -18,
    -18,  -6,  16,  25,  16,  17,   4, -18,
    -23,  -3,  -1,  15,  10,  -3, -20, -22,
    -42, -20, -10,  -5,  -2, -20, -23, -44,
    -29, -51, -23, -15, -22, -18, -50, -64,
];

#[rustfmt::skip]
const MG_BISHOP_TABLE: [i32; 64] = [
    -29,   4, -82, -37, -25, -42,   7,  -8,
    -26,  16, -18, -13,  30,  59,  18, -47,
    -16,  37,  43,  40,  35,  50,  37,  -2,
     -4,   5,  19,  50,  37,  37,   7,  -2,
     -6,  13,  13,  26,  34,  12,  10,   4,
      0,  15,  15,  15,  14,  27,  18,  10,
      4,  15,  16,   0,   7,  21,  33,   1,
    -33,  -3, -14, -21, -13, -12, -39, -21,
];

#[rustfmt::skip]
const EG_BISHOP_TABLE: [i32; 64] = [
    -14, -21, -11,  -8, -7,  -9, -17, -24,
     -8,  -4,   7, -12, -3, -13,  -4, -14,
      2,  -8,   0,  -1, -2,   6,   0,   4,
     -3,   9,  12,   9, 14,  10,   3,   2,
     -6,   3,  13,  19,  7,  10,  -3,  -9,
    -12,  -3,   8,  10, 13,   3,  -7, -15,
    -14, -18,  -7,  -1,  4,  -9, -15, -27,
    -23,  -9, -23,  -5, -9, -16,  -5, -17,
];

#[rustfmt::skip]
const MG_ROOK_TABLE: [i32; 64] = [
     32,  42,  32,  51, 63,  9,  31,  43,
     27,  32,  58,  62, 80, 67,  26,  44,
     -5,  19,  26,  36, 17, 45,  61,  16,
    -24, -11,   7,  26, 24, 35,  -8, -20,
    -36, -26, -12,  -1,  9, -7,   6, -23,
    -45, -25, -16, -17,  3,  0,  -5, -33,
    -44, -16, -20,  -9, -1, 11,  -6, -71,
    -19, -13,   1,  17, 16,  7, -37, -26,
];

#[rustfmt::skip]
const EG_ROOK_TABLE: [i32; 64] = [
    13, 10, 18, 15, 12,  12,   8,   5,
    11, 13, 13, 11, -3,   3,   8,   3,
     7,  7,  7,  5,  4,  -3,  -5,  -3,
     4,  3, 13,  1,  2,   1,  -1,   2,
     3,  5,  8,  4, -5,  -6,  -8, -11,
    -4,  0, -5, -1, -7, -12,  -8, -16,
    -6, -6,  0,  2, -9,  -9, -11,  -3,
    -9,  2,  3, -1, -5, -13,   4, -20,
];

#[rustfmt::skip]
const MG_QUEEN_TABLE: [i32; 64] = [
    -28,   0,  29,  12,  59,  44,  43,  45,
    -24, -39,  -5,   1, -16,  57,  28,  54,
    -13, -17,   7,   8,  29,  56,  47,  57,
    -27, -27, -16, -16,  -1,  17,  -2,   1,
     -9, -26,  -9, -10,  -2,  -4,   3,  -3,
    -14,   2, -11,  -2,  -5,   2,  14,   5,
    -35,  -8,  11,   2,   8,  15,  -3,   1,
     -1, -18,  -9,  10, -15, -25, -31, -50,
];

#[rustfmt::skip]
const EG_QUEEN_TABLE: [i32; 64] = [
     -9,  22,  22,  27,  27,  19,  10,  20,
    -17,  20,  32,  41,  58,  25,  30,   0,
    -20,   6,   9,  49,  47,  35,  19,   9,
      3,  22,  24,  45,  57,  40,  57,  36,
    -18,  28,  19,  47,  31,  34,  39,  23,
    -16, -27,  15,   6,   9,  17,  10,   5,
    -22, -23, -30, -16, -16, -23, -36, -32,
    -33, -28, -22, -43,  -5, -32, -20, -41,
];

#[rustfmt::skip]
const MG_KING_TABLE: [i32; 64] = [
    -65,  23,  16, -15, -56, -34,   2,  13,
     29,  -1, -20,  -7,  -8,  -4, -38, -29,
     -9,  24,   2, -16, -20,   6,  22, -22,
    -17, -20, -12, -27, -30, -25, -14, -36,
    -49,  -1, -27, -39, -46, -44, -33, -51,
    -14, -14, -22, -46, -44, -30, -15, -27,
      1,   7,  -8, -64, -43, -16,   9,   8,
    -15,  36,  12, -54,   8, -28,  24,  14,
];

#[rustfmt::skip]
const EG_KING_TABLE: [i32; 64] = [
    -74, -35, -18, -18, -11,  15,   4, -17,
    -12,  17,  14,  17,  17,  38,  23,  11,
     10,  17,  23,  15,  20,  45,  44,  13,
     -8,  22,  24,  27,  26,  33,  26,   3,
    -18,  -4,  21,  24,  27,  23,   9, -11,
    -19,  -3,  11,  21,  23,  16,   7,  -9,
    -27, -11,   4,  13,  14,   4,  -5, -17,
    -53, -34, -21, -11, -28, -14, -24, -43,
];

const MG_TABLES: [&[i32; 64]; 6] = [
    &MG_PAWN_TABLE,
    &MG_KNIGHT_TABLE,
    &MG_BISHOP_TABLE,
    &MG_ROOK_TABLE,
    &MG_QUEEN_TABLE,
    &MG_KING_TABLE,
];

const EG_TABLES: [&[i32; 64]; 6] = [
    &EG_PAWN_TABLE,
    &EG_KNIGHT_TABLE,
    &EG_BISHOP_TABLE,
    &EG_ROOK_TABLE,
    &EG_QUEEN_TABLE,
    &EG_KING_TABLE,
];

const PASSED_BONUS_MG: [i32; 8] = [0, 5, 10, 18, 32, 55, 90, 0];
const PASSED_BONUS_EG: [i32; 8] = [0, 10, 18, 32, 58, 95, 150, 0];

/// Tapered PeSTO evaluation from the perspective of the side to move (in centipawns).
pub fn evaluate_pesto(board: &Board) -> i32 {
    let mut mg = [0i32; 2];
    let mut eg = [0i32; 2];
    let mut phase = 0i32;

    for c in 0..2 {
        for pt in 0..6 {
            let mut bb = board.pieces[c][pt];
            let mg_t = MG_TABLES[pt];
            let eg_t = EG_TABLES[pt];
            let mg_v = MG_VALUE[pt];
            let eg_v = EG_VALUE[pt];
            let ph = GAMEPHASE_INC[pt];

            while bb != 0 {
                let sq = pop_lsb(&mut bb) as usize;
                let tbl_sq = if c == 0 { sq ^ 56 } else { sq };
                mg[c] += mg_v + mg_t[tbl_sq];
                eg[c] += eg_v + eg_t[tbl_sq];
                phase += ph;
            }
        }

        // Bishop pair bonus
        if board.pieces[c][PieceType::Bishop as usize].count_ones() >= 2 {
            mg[c] += 28;
            eg[c] += 45;
        }
    }

    // Passed pawn bonus
    let mut wp = board.pieces[0][PieceType::Pawn as usize];
    let bp_all = board.pieces[1][PieceType::Pawn as usize];
    while wp != 0 {
        let sq = pop_lsb(&mut wp);
        if (PASSED_PAWN_MASK[0][sq as usize] & bp_all) == 0 {
            let r = sq_rank(sq) as usize;
            mg[0] += PASSED_BONUS_MG[r];
            eg[0] += PASSED_BONUS_EG[r];
        }
    }

    let mut bp = board.pieces[1][PieceType::Pawn as usize];
    let wp_all = board.pieces[0][PieceType::Pawn as usize];
    while bp != 0 {
        let sq = pop_lsb(&mut bp);
        if (PASSED_PAWN_MASK[1][sq as usize] & wp_all) == 0 {
            let r = (7 - sq_rank(sq)) as usize;
            mg[1] += PASSED_BONUS_MG[r];
            eg[1] += PASSED_BONUS_EG[r];
        }
    }

    let us = board.side as usize;
    let them = us ^ 1;
    let mg_score = mg[us] - mg[them];
    let eg_score = eg[us] - eg[them];

    let mg_phase = phase.min(24);
    let eg_phase = 24 - mg_phase;

    ((mg_score * mg_phase + eg_score * eg_phase) / 24) + 12
}

/// Static Exchange Evaluation: returns true if the exchange on `m.to()` yields >= `threshold`.
pub fn see_ge(board: &Board, m: Move, threshold: i32) -> bool {
    let from = m.from();
    let to = m.to();

    let next_victim = if let Some(promo) = m.promotion_piece() {
        promo
    } else if let Some(p) = board.mailbox[from as usize] {
        p.piece_type()
    } else {
        return false;
    };

    let mut balance = if m.is_ep() {
        SEE_VALUES[PieceType::Pawn as usize]
    } else if let Some(cap) = board.mailbox[to as usize] {
        SEE_VALUES[cap.piece_type() as usize]
    } else {
        0
    };

    if let Some(promo) = m.promotion_piece() {
        balance += SEE_VALUES[promo as usize] - SEE_VALUES[PieceType::Pawn as usize];
    }

    balance -= threshold;
    if balance < 0 {
        return false;
    }

    balance -= SEE_VALUES[next_victim as usize];
    if balance >= 0 {
        return true;
    }

    let mut occ = board.all_occ ^ (1u64 << from) ^ (1u64 << to);
    if m.is_ep() {
        let cap_sq = if board.side == Color::White {
            to - 8
        } else {
            to + 8
        };
        occ ^= 1u64 << cap_sq;
    }

    let queens = board.pieces[0][PieceType::Queen as usize] | board.pieces[1][PieceType::Queen as usize];
    let bishops = board.pieces[0][PieceType::Bishop as usize]
        | board.pieces[1][PieceType::Bishop as usize]
        | queens;
    let rooks = board.pieces[0][PieceType::Rook as usize]
        | board.pieces[1][PieceType::Rook as usize]
        | queens;

    let mut attackers = board.attackers_to(to, occ) & occ;
    let mut side = board.side.flip();

    loop {
        let my_attackers = attackers & board.occupancy[side as usize];
        if my_attackers == 0 {
            break;
        }

        // Pick least valuable attacker
        let mut attacker_pt = PieceType::King;
        let mut attacker_sq: Square = 0;
        for pt in PieceType::ALL {
            let subset = my_attackers & board.pieces[side as usize][pt as usize];
            if subset != 0 {
                attacker_pt = pt;
                attacker_sq = subset.trailing_zeros() as Square;
                break;
            }
        }

        side = side.flip();
        balance = -balance - 1 - SEE_VALUES[attacker_pt as usize];

        if balance >= 0 {
            // If king captures while opponent still has attackers, flip back
            if attacker_pt == PieceType::King
                && (attackers & board.occupancy[side as usize]) != 0
            {
                side = side.flip();
            }
            break;
        }

        occ ^= 1u64 << attacker_sq;
        if attacker_pt == PieceType::Pawn
            || attacker_pt == PieceType::Bishop
            || attacker_pt == PieceType::Queen
        {
            attackers |= bishop_attacks(to, occ) & bishops;
        }
        if attacker_pt == PieceType::Rook || attacker_pt == PieceType::Queen {
            attackers |= rook_attacks(to, occ) & rooks;
        }
        attackers &= occ;
    }

    side != board.side
}
