use std::time::Instant;

use crate::board::Board;
use crate::movegen::generate_pseudo_legal;
use crate::types::MoveList;

pub fn perft(board: &mut Board, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }

    let mut list = MoveList::new();
    generate_pseudo_legal(board, &mut list, false);
    let us = board.side;

    if depth == 1 {
        let mut nodes = 0u64;
        for &m in list.as_slice() {
            let undo = board.make_move(m);
            if !board.in_check(us) {
                nodes += 1;
            }
            board.unmake_move(m, undo);
        }
        return nodes;
    }

    let mut nodes = 0u64;
    for &m in list.as_slice() {
        let undo = board.make_move(m);
        if !board.in_check(us) {
            nodes += perft(board, depth - 1);
        }
        board.unmake_move(m, undo);
    }
    nodes
}

pub fn perft_divide(board: &mut Board, depth: u32) -> (u64, Vec<(String, u64)>, u128) {
    let start = Instant::now();
    let mut list = MoveList::new();
    generate_pseudo_legal(board, &mut list, false);
    let us = board.side;
    let mut total = 0u64;
    let mut breakdown = Vec::new();

    for &m in list.as_slice() {
        let undo = board.make_move(m);
        if !board.in_check(us) {
            let nodes = if depth <= 1 { 1 } else { perft(board, depth - 1) };
            total += nodes;
            breakdown.push((m.to_uci(), nodes));
        }
        board.unmake_move(m, undo);
    }
    let elapsed_ms = start.elapsed().as_millis();
    (total, breakdown, elapsed_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::STARTPOS_FEN;

    #[test]
    fn perft_startpos() {
        let mut b = Board::from_fen(STARTPOS_FEN).unwrap();
        assert_eq!(perft(&mut b, 1), 20);
        assert_eq!(perft(&mut b, 2), 400);
        assert_eq!(perft(&mut b, 3), 8_902);
        assert_eq!(perft(&mut b, 4), 197_281);
        assert_eq!(perft(&mut b, 5), 4_865_609);
    }

    #[test]
    fn perft_kiwipete() {
        let mut b = Board::from_fen(
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        )
        .unwrap();
        assert_eq!(perft(&mut b, 1), 48);
        assert_eq!(perft(&mut b, 2), 2_039);
        assert_eq!(perft(&mut b, 3), 97_862);
        assert_eq!(perft(&mut b, 4), 4_085_603);
    }

    #[test]
    fn perft_position_3() {
        let mut b = Board::from_fen("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1").unwrap();
        assert_eq!(perft(&mut b, 1), 14);
        assert_eq!(perft(&mut b, 2), 191);
        assert_eq!(perft(&mut b, 3), 2_812);
        assert_eq!(perft(&mut b, 4), 43_238);
        assert_eq!(perft(&mut b, 5), 674_624);
    }

    #[test]
    fn perft_position_4() {
        let mut b = Board::from_fen(
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        )
        .unwrap();
        assert_eq!(perft(&mut b, 1), 6);
        assert_eq!(perft(&mut b, 2), 264);
        assert_eq!(perft(&mut b, 3), 9_467);
        assert_eq!(perft(&mut b, 4), 422_333);
    }

    #[test]
    fn perft_position_5() {
        let mut b = Board::from_fen(
            "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
        )
        .unwrap();
        assert_eq!(perft(&mut b, 1), 44);
        assert_eq!(perft(&mut b, 2), 1_486);
        assert_eq!(perft(&mut b, 3), 62_379);
        assert_eq!(perft(&mut b, 4), 2_103_487);
    }

    #[test]
    fn perft_position_6() {
        let mut b = Board::from_fen(
            "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
        )
        .unwrap();
        assert_eq!(perft(&mut b, 1), 46);
        assert_eq!(perft(&mut b, 2), 2_079);
        assert_eq!(perft(&mut b, 3), 89_890);
        assert_eq!(perft(&mut b, 4), 3_894_594);
    }

    #[test]
    fn zobrist_incremental_matches_full() {
        fn check_hash(board: &mut Board, depth: u32) {
            assert_eq!(board.hash, board.compute_hash(), "FEN: {}", board.to_fen());
            if depth == 0 {
                return;
            }
            let mut list = MoveList::new();
            generate_pseudo_legal(board, &mut list, false);
            let us = board.side;
            for &m in list.as_slice() {
                let undo = board.make_move(m);
                if !board.in_check(us) {
                    check_hash(board, depth - 1);
                }
                board.unmake_move(m, undo);
                assert_eq!(board.hash, board.compute_hash());
            }
        }
        let mut b = Board::from_fen(
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
        )
        .unwrap();
        check_hash(&mut b, 3);
    }
}
