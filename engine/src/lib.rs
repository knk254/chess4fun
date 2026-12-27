pub mod bitboard;
pub mod board;
pub mod eval;
pub mod magic;
pub mod movegen;
pub mod nnue;
pub mod perft;
pub mod search;
pub mod strength;
pub mod tt;
pub mod types;
pub mod uci;
pub mod web;
pub mod zobrist;

#[cfg(test)]
mod search_tests {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    use crate::board::Board;
    use crate::eval::see_ge;
    use crate::search::{search_position, SearchLimits};
    use crate::tt::TranspositionTable;

    #[test]
    fn finds_mate_in_one() {
        // White to move: Qh7# or similar - classic back-rank mate: Re8#
        let board = Board::from_fen("6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(16));
        let stop = Arc::new(AtomicBool::new(false));
        let res = search_position(
            &board,
            tt,
            None,
            SearchLimits {
                max_depth: 5,
                ..Default::default()
            },
            1,
            stop,
            |_| {},
        );
        assert_eq!(res.best_move.to_uci(), "e1e8");
        assert!(res.score > 29_000, "Expected mate score, got {}", res.score);
    }

    #[test]
    fn finds_mate_in_two() {
        // Famous mate in 2: 1. Qxh7+ Kxh7 2. Rh5# -> FEN: 5rk1/pp3ppp/8/8/8/1B6/PP3PPP/3Q2KR w - - 0 1 (or simpler: 2bqkbn1/2pppp2/np2N3/r3P1p1/p2N2B1/5Q2/PPPPKPP1/RNB2r2 w - - 0 1)
        // Classic Paul Morphy / simple Mate in 2:
        // White: Kg1, Qd1, Re1; Black: Kg8, pawns f7, g7, h7, rook a8 -> wait:
        // Let's use 1. Qa8+ Bxa8 (none) -> better:
        // FEN: r1b2k1r/ppp1bppp/8/1B1Q4/5q2/2P5/PPP2PPP/R3R1K1 w - - 1 1 -> 1. Qd8+ Bxd8 2. Re8#
        let board =
            Board::from_fen("r1b2k1r/ppp1bppp/8/1B1Q4/5q2/2P5/PPP2PPP/R3R1K1 w - - 1 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(16));
        let stop = Arc::new(AtomicBool::new(false));
        let res = search_position(
            &board,
            tt,
            None,
            SearchLimits {
                max_depth: 6,
                ..Default::default()
            },
            2, // Test Lazy SMP with 2 threads too!
            stop,
            |_| {},
        );
        assert_eq!(res.best_move.to_uci(), "d5d8");
        assert!(res.score > 29_000, "Expected mate score, got {}", res.score);
    }

    #[test]
    fn limited_search_returns_legal_moves_and_takes_mate() {
        use crate::search::search_limited;
        // Every Elo level must return a legal move from the start position.
        for elo in [500u32, 1200, 2000, 2900] {
            let mut board = Board::startpos();
            let tt = Arc::new(TranspositionTable::new(16));
            let stop = Arc::new(AtomicBool::new(false));
            let res = search_limited(&board, tt, None, elo, stop, |_| {});
            assert!(board.parse_uci_move(&res.best_move.to_uci()).is_some(), "elo {}", elo);
        }
        // Even the weakest level takes a mate in one.
        let board = Board::from_fen("6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1").unwrap();
        let tt = Arc::new(TranspositionTable::new(16));
        let stop = Arc::new(AtomicBool::new(false));
        let res = search_limited(&board, tt, None, 500, stop, |_| {});
        assert_eq!(res.best_move.to_uci(), "e1e8");
    }

    #[test]
    fn see_distinguishes_winning_and_losing_captures() {
        // White queen on d1, white pawn on e4; black pawn on d5 defended by black pawn on e6
        let mut board = Board::from_fen("4k3/8/4p3/3p4/4P3/8/8/3QK3 w - - 0 1").unwrap();
        let exd5 = board.parse_uci_move("e4d5").unwrap();
        let qxd5 = board.parse_uci_move("d1d5").unwrap();
        assert!(see_ge(&board, exd5, 0), "exd5 should have SEE >= 0");
        assert!(!see_ge(&board, qxd5, 0), "Qxd5 should lose material (SEE < 0)");
    }
}
