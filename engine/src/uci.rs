use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use crate::board::{Board, STARTPOS_FEN};
use crate::eval::evaluate_pesto;
use crate::magic;
use crate::movegen::generate_legal_moves;
use crate::nnue::NnueNetwork;
use crate::perft::perft_divide;
use crate::search::{search_limited, search_position, SearchLimits};
use crate::strength::{MAX_ELO, MIN_ELO};
use crate::tt::TranspositionTable;
use crate::types::{Color, MoveList};

pub struct UciEngine {
    board: Board,
    tt: Arc<TranspositionTable>,
    nnue: Option<Arc<NnueNetwork>>,
    use_nnue: bool,
    threads: usize,
    hash_mb: usize,
    limit_strength: bool,
    elo: u32,
    stop: Arc<AtomicBool>,
    search_thread: Option<JoinHandle<()>>,
}

impl UciEngine {
    pub fn new() -> Self {
        magic::init();
        Self {
            board: Board::startpos(),
            tt: Arc::new(TranspositionTable::new(64)),
            nnue: None,
            use_nnue: false,
            threads: 1,
            hash_mb: 64,
            limit_strength: false,
            elo: MAX_ELO,
            stop: Arc::new(AtomicBool::new(false)),
            search_thread: None,
        }
    }

    fn stop_search(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.search_thread.take() {
            let _ = handle.join();
        }
    }

    pub fn run(&mut self) {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else { break };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !self.handle_command(trimmed) {
                break;
            }
        }
        self.stop_search();
    }

    fn handle_command(&mut self, line: &str) -> bool {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            return true;
        }

        match tokens[0] {
            "uci" => {
                println!("id name Chess4Fun 0.1");
                println!("id author Chess4Fun Contributors");
                println!("option name Hash type spin default 64 min 1 max 2048");
                println!("option name Threads type spin default 1 min 1 max 64");
                println!("option name UseNNUE type check default false");
                println!("option name EvalFile type string default <empty>");
                println!("option name UCI_LimitStrength type check default false");
                println!(
                    "option name UCI_Elo type spin default {} min {} max {}",
                    MAX_ELO, MIN_ELO, MAX_ELO
                );
                println!("uciok");
                let _ = io::stdout().flush();
            }
            "isready" => {
                println!("readyok");
                let _ = io::stdout().flush();
            }
            "ucinewgame" => {
                self.stop_search();
                self.tt.clear();
                self.board = Board::startpos();
            }
            "setoption" => {
                self.stop_search();
                self.handle_setoption(&tokens[1..]);
            }
            "position" => {
                self.stop_search();
                self.handle_position(&tokens[1..]);
            }
            "go" => {
                self.stop_search();
                if tokens.len() >= 3 && tokens[1] == "perft" {
                    let depth = tokens[2].parse::<u32>().unwrap_or(1);
                    self.run_perft(depth);
                } else {
                    self.handle_go(&tokens[1..]);
                }
            }
            "stop" => {
                self.stop_search();
            }
            "quit" => {
                self.stop_search();
                return false;
            }
            // Helpful CLI / UI extension commands
            "d" => {
                print!("{}", self.board.pretty_print());
                let _ = io::stdout().flush();
            }
            "eval" => {
                let pesto = evaluate_pesto(&self.board);
                let nnue_val = self
                    .nnue
                    .as_ref()
                    .map(|n| format!(" | NNUE: {} cp", n.evaluate_board(&self.board)))
                    .unwrap_or_default();
                println!("Static eval (side to move): {} cp{}", pesto, nnue_val);
                let _ = io::stdout().flush();
            }
            "perft" => {
                let depth = tokens.get(1).and_then(|s| s.parse::<u32>().ok()).unwrap_or(4);
                self.run_perft(depth);
            }
            "bench" => {
                let depth = tokens.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(9);
                self.run_bench(depth);
            }
            "status" => {
                self.print_json_status();
            }
            _ => {}
        }
        true
    }

    fn handle_setoption(&mut self, args: &[&str]) {
        let mut name_parts = Vec::new();
        let mut val_parts = Vec::new();
        let mut in_name = false;
        let mut in_value = false;

        for &tok in args {
            if tok == "name" {
                in_name = true;
                in_value = false;
                continue;
            }
            if tok == "value" {
                in_name = false;
                in_value = true;
                continue;
            }
            if in_name {
                name_parts.push(tok);
            } else if in_value {
                val_parts.push(tok);
            }
        }

        let name = name_parts.join(" ").to_lowercase();
        let value = val_parts.join(" ");

        match name.as_str() {
            "hash" => {
                if let Ok(mb) = value.parse::<usize>() {
                    self.hash_mb = mb.clamp(1, 2048);
                    self.tt = Arc::new(TranspositionTable::new(self.hash_mb));
                }
            }
            "threads" => {
                if let Ok(t) = value.parse::<usize>() {
                    self.threads = t.clamp(1, 64);
                }
            }
            "uci_limitstrength" => {
                self.limit_strength = value.eq_ignore_ascii_case("true");
            }
            "uci_elo" => {
                if let Ok(e) = value.parse::<u32>() {
                    self.elo = e.clamp(MIN_ELO, MAX_ELO);
                }
            }
            "usennue" => {
                self.use_nnue = value.eq_ignore_ascii_case("true");
            }
            "evalfile" => {
                if value.is_empty() || value == "<empty>" {
                    self.nnue = None;
                } else {
                    match NnueNetwork::load_from_file(&value) {
                        Ok(net) => {
                            self.nnue = Some(Arc::new(net));
                            println!("info string Loaded NNUE network from {}", value);
                        }
                        Err(err) => {
                            println!("info string {}", err);
                        }
                    }
                    let _ = io::stdout().flush();
                }
            }
            _ => {}
        }
    }

    fn handle_position(&mut self, args: &[&str]) {
        if args.is_empty() {
            return;
        }
        let mut idx = 0;
        if args[0] == "startpos" {
            self.board = Board::startpos();
            idx = 1;
        } else if args[0] == "fen" {
            idx = 1;
            let mut fen_tokens = Vec::new();
            while idx < args.len() && args[idx] != "moves" {
                fen_tokens.push(args[idx]);
                idx += 1;
            }
            let fen = fen_tokens.join(" ");
            if let Ok(b) = Board::from_fen(&fen) {
                self.board = b;
            }
        }

        if idx < args.len() && args[idx] == "moves" {
            idx += 1;
            while idx < args.len() {
                if let Some(m) = self.board.parse_uci_move(args[idx]) {
                    self.board.make_move(m);
                }
                idx += 1;
            }
        }
    }

    fn handle_go(&mut self, args: &[&str]) {
        let mut limits = SearchLimits::default();
        let mut wtime: Option<u64> = None;
        let mut btime: Option<u64> = None;
        let mut winc: u64 = 0;
        let mut binc: u64 = 0;
        let mut movestogo: Option<u64> = None;

        let mut i = 0;
        while i < args.len() {
            match args[i] {
                "depth" if i + 1 < args.len() => {
                    limits.max_depth = args[i + 1].parse().unwrap_or(64).clamp(1, 64);
                    i += 2;
                }
                "nodes" if i + 1 < args.len() => {
                    limits.max_nodes = args[i + 1].parse().ok();
                    i += 2;
                }
                "movetime" if i + 1 < args.len() => {
                    if let Ok(mt) = args[i + 1].parse::<u64>() {
                        limits.move_time_ms = Some(mt);
                        limits.hard_time_ms = Some(mt.saturating_sub(15).max(10));
                        limits.soft_time_ms = Some(mt.saturating_sub(15).max(10));
                    }
                    i += 2;
                }
                "wtime" if i + 1 < args.len() => {
                    wtime = args[i + 1].parse().ok();
                    i += 2;
                }
                "btime" if i + 1 < args.len() => {
                    btime = args[i + 1].parse().ok();
                    i += 2;
                }
                "winc" if i + 1 < args.len() => {
                    winc = args[i + 1].parse().unwrap_or(0);
                    i += 2;
                }
                "binc" if i + 1 < args.len() => {
                    binc = args[i + 1].parse().unwrap_or(0);
                    i += 2;
                }
                "movestogo" if i + 1 < args.len() => {
                    movestogo = args[i + 1].parse().ok();
                    i += 2;
                }
                "infinite" => {
                    limits.infinite = true;
                    i += 1;
                }
                _ => {
                    i += 1;
                }
            }
        }

        // Compute time budget if clock parameters were supplied
        if limits.move_time_ms.is_none() && !limits.infinite {
            let (my_time, my_inc) = match self.board.side {
                Color::White => (wtime, winc),
                Color::Black => (btime, binc),
            };
            if let Some(remaining) = my_time {
                let overhead = 30u64;
                let safe = remaining.saturating_sub(overhead).max(20);
                let divisor = movestogo.unwrap_or(28).max(1);
                let base = safe / divisor + (my_inc * 3) / 4;
                let soft = base.min(safe / 2).max(15);
                let hard = (base * 3).min((safe * 3) / 4).max(soft);
                limits.soft_time_ms = Some(soft);
                limits.hard_time_ms = Some(hard);
            }
        }

        let board = self.board.clone();
        let tt = Arc::clone(&self.tt);
        let nnue = if self.use_nnue {
            self.nnue.clone()
        } else {
            None
        };
        let threads = self.threads;
        let stop = Arc::clone(&self.stop);
        let limited_elo = if self.limit_strength && self.elo < MAX_ELO {
            Some(self.elo)
        } else {
            None
        };

        self.search_thread = Some(std::thread::spawn(move || {
            let print_info = |info: &str| {
                println!("{}", info);
                let _ = io::stdout().flush();
            };
            let res = match limited_elo {
                Some(elo) => search_limited(&board, tt, nnue, elo, stop, print_info),
                None => search_position(&board, tt, nnue, limits, threads, stop, print_info),
            };
            println!("bestmove {}", res.best_move.to_uci());
            let _ = io::stdout().flush();
        }));
    }

    fn run_perft(&mut self, depth: u32) {
        let (total, breakdown, elapsed_ms) = perft_divide(&mut self.board, depth);
        for (mv, nodes) in &breakdown {
            println!("{}: {}", mv, nodes);
        }
        let nps = if elapsed_ms > 0 {
            (total as u128 * 1000) / elapsed_ms
        } else {
            total as u128 * 1000
        };
        println!(
            "perft_result depth={} nodes={} time_ms={} nps={}",
            depth, total, elapsed_ms, nps
        );
        let _ = io::stdout().flush();
    }

    fn run_bench(&mut self, depth: i32) {
        let fens = [
            STARTPOS_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r2q1rk1/ppp2ppp/2n1bn2/2bpp3/4P3/2NP1NP1/PPP2PBP/R1BQ1RK1 w - - 0 7",
            "r1bqk2r/pp1n1ppp/2pbpn2/3p4/2PP4/2N1PN2/PP2BPPP/R1BQK2R w KQkq - 2 7",
        ];
        let start = Instant::now();
        let mut total_nodes = 0u64;

        for fen in fens {
            let b = Board::from_fen(fen).unwrap();
            self.tt.clear();
            let limits = SearchLimits {
                max_depth: depth,
                ..Default::default()
            };
            let res = search_position(
                &b,
                Arc::clone(&self.tt),
                None,
                limits,
                self.threads,
                Arc::clone(&self.stop),
                |_| {},
            );
            total_nodes += res.nodes;
        }
        let elapsed_ms = start.elapsed().as_millis().max(1);
        let nps = (total_nodes as u128 * 1000) / elapsed_ms;
        println!(
            "bench depth={} positions={} nodes={} time_ms={} nps={}",
            depth,
            fens.len(),
            total_nodes,
            elapsed_ms,
            nps
        );
        let _ = io::stdout().flush();
    }

    /// Outputs single-line JSON with board state, game status, static eval, and all legal moves (UCI + SAN).
    /// Used by the interactive web UI so the Rust engine is the single source of truth for chess rules!
    fn print_json_status(&mut self) {
        let mut list = MoveList::new();
        generate_legal_moves(&mut self.board, &mut list);

        let in_check = self.board.in_check(self.board.side);
        let game_state = if list.is_empty() {
            if in_check {
                if self.board.side == Color::White {
                    "checkmate_black"
                } else {
                    "checkmate_white"
                }
            } else {
                "stalemate"
            }
        } else if self.board.halfmove_clock >= 100 {
            "draw_50"
        } else if self.board.is_threefold_repetition() {
            "draw_repetition"
        } else if self.board.is_insufficient_material() {
            "draw_insufficient"
        } else {
            "playing"
        };

        let static_eval = if self.use_nnue {
            self.nnue
                .as_ref()
                .map(|n| n.evaluate_board(&self.board))
                .unwrap_or_else(|| evaluate_pesto(&self.board))
        } else {
            evaluate_pesto(&self.board)
        };
        let eval_white = if self.board.side == Color::White {
            static_eval
        } else {
            -static_eval
        };

        let mut moves_json = Vec::with_capacity(list.len);
        for &m in list.as_slice() {
            let san = self.board.move_to_san(m);
            let uci = m.to_uci();
            let promo = m
                .promotion_piece()
                .map(|pt| format!("\"{}\"", pt.promo_char()))
                .unwrap_or_else(|| "null".to_string());
            moves_json.push(format!(
                "{{\"uci\":\"{}\",\"san\":\"{}\",\"from\":{},\"to\":{},\"capture\":{},\"promo\":{},\"castle\":{},\"ep\":{}}}",
                uci,
                san,
                m.from(),
                m.to(),
                m.is_capture(),
                promo,
                m.is_castle(),
                m.is_ep()
            ));
        }

        let side_str = if self.board.side == Color::White {
            "w"
        } else {
            "b"
        };

        println!(
            "STATUS_JSON {{\"fen\":\"{}\",\"side\":\"{}\",\"inCheck\":{},\"kingSq\":{},\"gameState\":\"{}\",\"evalWhite\":{},\"halfmove\":{},\"fullmove\":{},\"hash\":\"{:016x}\",\"legalMoves\":[{}]}}",
            self.board.to_fen(),
            side_str,
            in_check,
            self.board.king_sq(self.board.side),
            game_state,
            eval_white,
            self.board.halfmove_clock,
            self.board.fullmove_number,
            self.board.hash,
            moves_json.join(",")
        );
        let _ = io::stdout().flush();
    }
}

impl Default for UciEngine {
    fn default() -> Self {
        Self::new()
    }
}
