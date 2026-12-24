use crate::bitboard::{
    bit, king_attacks, knight_attacks, pawn_attacks, pop_lsb, FILE_A, FILE_H, RANK_2, RANK_7,
};
use crate::board::{Board, CASTLE_BK, CASTLE_BQ, CASTLE_WK, CASTLE_WQ};
use crate::magic::{bishop_attacks, queen_attacks, rook_attacks};
use crate::types::{
    Color, Move, MoveList, PieceType, Square, FLAG_CAPTURE, FLAG_DOUBLE_PUSH, FLAG_EP_CAPTURE,
    FLAG_KING_CASTLE, FLAG_PROMO_B, FLAG_PROMO_CAP_B, FLAG_PROMO_CAP_N, FLAG_PROMO_CAP_Q,
    FLAG_PROMO_CAP_R, FLAG_PROMO_N, FLAG_PROMO_Q, FLAG_PROMO_R, FLAG_QUEEN_CASTLE, FLAG_QUIET,
    NO_SQ,
};

#[inline(always)]
fn push_promotions(list: &mut MoveList, from: Square, to: Square, is_capture: bool) {
    if is_capture {
        list.push(Move::new(from, to, FLAG_PROMO_CAP_Q));
        list.push(Move::new(from, to, FLAG_PROMO_CAP_R));
        list.push(Move::new(from, to, FLAG_PROMO_CAP_B));
        list.push(Move::new(from, to, FLAG_PROMO_CAP_N));
    } else {
        list.push(Move::new(from, to, FLAG_PROMO_Q));
        list.push(Move::new(from, to, FLAG_PROMO_R));
        list.push(Move::new(from, to, FLAG_PROMO_B));
        list.push(Move::new(from, to, FLAG_PROMO_N));
    }
}

/// Generates all pseudo-legal moves (or only captures + promotions when `captures_only` is true).
pub fn generate_pseudo_legal(board: &Board, list: &mut MoveList, captures_only: bool) {
    list.clear();
    let us = board.side;
    let them = us.flip();
    let c = us as usize;
    let us_occ = board.occupancy[c];
    let them_occ = board.occupancy[them as usize];
    let all_occ = board.all_occ;
    let empty = !all_occ;

    // 1. Pawns
    let pawns = board.pieces[c][PieceType::Pawn as usize];
    if us == Color::White {
        let promo_pawns = pawns & RANK_7;
        let normal_pawns = pawns & !RANK_7;

        // Quiet pushes (if not captures_only)
        if !captures_only {
            let mut single = (normal_pawns << 8) & empty;
            let mut double = ((single & (RANK_2 << 8)) << 8) & empty;
            while single != 0 {
                let to = pop_lsb(&mut single);
                list.push(Move::new(to - 8, to, FLAG_QUIET));
            }
            while double != 0 {
                let to = pop_lsb(&mut double);
                list.push(Move::new(to - 16, to, FLAG_DOUBLE_PUSH));
            }
        }

        // Quiet promotions (generated even in captures_only for quiescence!)
        let mut promo_push = (promo_pawns << 8) & empty;
        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            if captures_only {
                list.push(Move::new(to - 8, to, FLAG_PROMO_Q));
            } else {
                push_promotions(list, to - 8, to, false);
            }
        }

        // Normal pawn captures
        let mut cap_left = ((normal_pawns << 7) & !FILE_H) & them_occ;
        let mut cap_right = ((normal_pawns << 9) & !FILE_A) & them_occ;
        while cap_left != 0 {
            let to = pop_lsb(&mut cap_left);
            list.push(Move::new(to - 7, to, FLAG_CAPTURE));
        }
        while cap_right != 0 {
            let to = pop_lsb(&mut cap_right);
            list.push(Move::new(to - 9, to, FLAG_CAPTURE));
        }

        // Promotion captures
        let mut pcap_left = ((promo_pawns << 7) & !FILE_H) & them_occ;
        let mut pcap_right = ((promo_pawns << 9) & !FILE_A) & them_occ;
        while pcap_left != 0 {
            let to = pop_lsb(&mut pcap_left);
            push_promotions(list, to - 7, to, true);
        }
        while pcap_right != 0 {
            let to = pop_lsb(&mut pcap_right);
            push_promotions(list, to - 9, to, true);
        }

        // En passant
        if board.ep_sq != NO_SQ {
            let mut ep_attackers = pawn_attacks(Color::Black, board.ep_sq) & normal_pawns;
            while ep_attackers != 0 {
                let from = pop_lsb(&mut ep_attackers);
                list.push(Move::new(from, board.ep_sq, FLAG_EP_CAPTURE));
            }
        }
    } else {
        let promo_pawns = pawns & RANK_2;
        let normal_pawns = pawns & !RANK_2;

        if !captures_only {
            let mut single = (normal_pawns >> 8) & empty;
            let mut double = ((single & (RANK_7 >> 8)) >> 8) & empty;
            while single != 0 {
                let to = pop_lsb(&mut single);
                list.push(Move::new(to + 8, to, FLAG_QUIET));
            }
            while double != 0 {
                let to = pop_lsb(&mut double);
                list.push(Move::new(to + 16, to, FLAG_DOUBLE_PUSH));
            }
        }

        let mut promo_push = (promo_pawns >> 8) & empty;
        while promo_push != 0 {
            let to = pop_lsb(&mut promo_push);
            if captures_only {
                list.push(Move::new(to + 8, to, FLAG_PROMO_Q));
            } else {
                push_promotions(list, to + 8, to, false);
            }
        }

        let mut cap_left = ((normal_pawns >> 9) & !FILE_H) & them_occ;
        let mut cap_right = ((normal_pawns >> 7) & !FILE_A) & them_occ;
        while cap_left != 0 {
            let to = pop_lsb(&mut cap_left);
            list.push(Move::new(to + 9, to, FLAG_CAPTURE));
        }
        while cap_right != 0 {
            let to = pop_lsb(&mut cap_right);
            list.push(Move::new(to + 7, to, FLAG_CAPTURE));
        }

        let mut pcap_left = ((promo_pawns >> 9) & !FILE_H) & them_occ;
        let mut pcap_right = ((promo_pawns >> 7) & !FILE_A) & them_occ;
        while pcap_left != 0 {
            let to = pop_lsb(&mut pcap_left);
            push_promotions(list, to + 9, to, true);
        }
        while pcap_right != 0 {
            let to = pop_lsb(&mut pcap_right);
            push_promotions(list, to + 7, to, true);
        }

        if board.ep_sq != NO_SQ {
            let mut ep_attackers = pawn_attacks(Color::White, board.ep_sq) & normal_pawns;
            while ep_attackers != 0 {
                let from = pop_lsb(&mut ep_attackers);
                list.push(Move::new(from, board.ep_sq, FLAG_EP_CAPTURE));
            }
        }
    }

    let targets = if captures_only { them_occ } else { !us_occ };

    // 2. Knights
    let mut knights = board.pieces[c][PieceType::Knight as usize];
    while knights != 0 {
        let from = pop_lsb(&mut knights);
        let mut att = knight_attacks(from) & targets;
        while att != 0 {
            let to = pop_lsb(&mut att);
            let flag = if (them_occ & bit(to)) != 0 {
                FLAG_CAPTURE
            } else {
                FLAG_QUIET
            };
            list.push(Move::new(from, to, flag));
        }
    }

    // 3. Bishops
    let mut bishops = board.pieces[c][PieceType::Bishop as usize];
    while bishops != 0 {
        let from = pop_lsb(&mut bishops);
        let mut att = bishop_attacks(from, all_occ) & targets;
        while att != 0 {
            let to = pop_lsb(&mut att);
            let flag = if (them_occ & bit(to)) != 0 {
                FLAG_CAPTURE
            } else {
                FLAG_QUIET
            };
            list.push(Move::new(from, to, flag));
        }
    }

    // 4. Rooks
    let mut rooks = board.pieces[c][PieceType::Rook as usize];
    while rooks != 0 {
        let from = pop_lsb(&mut rooks);
        let mut att = rook_attacks(from, all_occ) & targets;
        while att != 0 {
            let to = pop_lsb(&mut att);
            let flag = if (them_occ & bit(to)) != 0 {
                FLAG_CAPTURE
            } else {
                FLAG_QUIET
            };
            list.push(Move::new(from, to, flag));
        }
    }

    // 5. Queens
    let mut queens = board.pieces[c][PieceType::Queen as usize];
    while queens != 0 {
        let from = pop_lsb(&mut queens);
        let mut att = queen_attacks(from, all_occ) & targets;
        while att != 0 {
            let to = pop_lsb(&mut att);
            let flag = if (them_occ & bit(to)) != 0 {
                FLAG_CAPTURE
            } else {
                FLAG_QUIET
            };
            list.push(Move::new(from, to, flag));
        }
    }

    // 6. King
    let ksq = board.king_sq(us);
    let mut katt = king_attacks(ksq) & targets;
    while katt != 0 {
        let to = pop_lsb(&mut katt);
        let flag = if (them_occ & bit(to)) != 0 {
            FLAG_CAPTURE
        } else {
            FLAG_QUIET
        };
        list.push(Move::new(ksq, to, flag));
    }

    // 7. Castling (only when not captures_only)
    if !captures_only {
        if us == Color::White {
            if (board.castling & CASTLE_WK) != 0
                && (all_occ & ((1u64 << 5) | (1u64 << 6))) == 0
                && !board.is_square_attacked(4, Color::Black)
                && !board.is_square_attacked(5, Color::Black)
                && !board.is_square_attacked(6, Color::Black)
            {
                list.push(Move::new(4, 6, FLAG_KING_CASTLE));
            }
            if (board.castling & CASTLE_WQ) != 0
                && (all_occ & ((1u64 << 1) | (1u64 << 2) | (1u64 << 3))) == 0
                && !board.is_square_attacked(4, Color::Black)
                && !board.is_square_attacked(3, Color::Black)
                && !board.is_square_attacked(2, Color::Black)
            {
                list.push(Move::new(4, 2, FLAG_QUEEN_CASTLE));
            }
        } else {
            if (board.castling & CASTLE_BK) != 0
                && (all_occ & ((1u64 << 61) | (1u64 << 62))) == 0
                && !board.is_square_attacked(60, Color::White)
                && !board.is_square_attacked(61, Color::White)
                && !board.is_square_attacked(62, Color::White)
            {
                list.push(Move::new(60, 62, FLAG_KING_CASTLE));
            }
            if (board.castling & CASTLE_BQ) != 0
                && (all_occ & ((1u64 << 57) | (1u64 << 58) | (1u64 << 59))) == 0
                && !board.is_square_attacked(60, Color::White)
                && !board.is_square_attacked(59, Color::White)
                && !board.is_square_attacked(58, Color::White)
            {
                list.push(Move::new(60, 58, FLAG_QUEEN_CASTLE));
            }
        }
    }
}

/// Generates strictly legal moves.
pub fn generate_legal_moves(board: &mut Board, out: &mut MoveList) {
    let mut pseudo = MoveList::new();
    generate_pseudo_legal(board, &mut pseudo, false);
    out.clear();
    let us = board.side;
    for &m in pseudo.as_slice() {
        let undo = board.make_move(m);
        if !board.in_check(us) {
            out.push(m);
        }
        board.unmake_move(m, undo);
    }
}
