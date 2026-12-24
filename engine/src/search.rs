use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::board::Board;
use crate::eval::{evaluate_pesto, see_ge, SEE_VALUES};
use crate::movegen::generate_pseudo_legal;
use crate::nnue::NnueNetwork;
use crate::tt::{
    TranspositionTable, BOUND_EXACT, BOUND_LOWER, BOUND_UPPER, MATE_SCORE, MATE_THRESHOLD,
};
use crate::types::{Move, MoveList, PieceType};

pub const MAX_PLY: usize = 96;
const INF: i32 = 32_000;

#[derive(Clone, Debug)]
pub struct SearchLimits {
    pub max_depth: i32,
    pub max_nodes: Option<u64>,
    pub move_time_ms: Option<u64>,
    pub soft_time_ms: Option<u64>,
    pub hard_time_ms: Option<u64>,
    pub infinite: bool,
}

impl Default for SearchLimits {
    fn default() -> Self {
        Self {
            max_depth: 64,
            max_nodes: None,
            move_time_ms: None,
            soft_time_ms: None,
            hard_time_ms: None,
            infinite: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SearchResult {
    pub best_move: Move,
    pub score: i32,
    pub depth: i32,
    pub nodes: u64,
    pub pv: Vec<Move>,
}

struct LmrTable([[i32; 64]; 64]);

fn build_lmr_table() -> LmrTable {
    let mut t = [[0i32; 64]; 64];
    for d in 1..64 {
        for m in 1..64 {
            let r = 0.75 + (d as f64).ln() * (m as f64).ln() / 2.25;
            t[d][m] = r as i32;
        }
    }
    LmrTable(t)
}

struct Worker {
    tt: Arc<TranspositionTable>,
    nnue: Option<Arc<NnueNetwork>>,
    stop: Arc<AtomicBool>,
    global_nodes: Arc<AtomicU64>,
    local_nodes: u64,
    seldepth: usize,
    start: Instant,
    hard_time_ms: Option<u64>,
    max_nodes: Option<u64>,
    aborted: bool,

    // Heuristics (zero heap alloc)
    killers: [[Move; 2]; MAX_PLY],
    history: [[[i32; 64]; 64]; 2],
    countermoves: [[Move; 64]; 64],
    pv_table: [[Move; MAX_PLY]; MAX_PLY],
    pv_len: [usize; MAX_PLY],
    lmr: LmrTable,
}

impl Worker {
    fn new(
        tt: Arc<TranspositionTable>,
        nnue: Option<Arc<NnueNetwork>>,
        stop: Arc<AtomicBool>,
        global_nodes: Arc<AtomicU64>,
        start: Instant,
        hard_time_ms: Option<u64>,
        max_nodes: Option<u64>,
    ) -> Self {
        Self {
            tt,
            nnue,
            stop,
            global_nodes,
            local_nodes: 0,
            seldepth: 0,
            start,
            hard_time_ms,
            max_nodes,
            aborted: false,
            killers: [[Move::NONE; 2]; MAX_PLY],
            history: [[[0; 64]; 64]; 2],
            countermoves: [[Move::NONE; 64]; 64],
            pv_table: [[Move::NONE; MAX_PLY]; MAX_PLY],
            pv_len: [0; MAX_PLY],
            lmr: build_lmr_table(),
        }
    }

    #[inline(always)]
    fn evaluate(&self, board: &Board) -> i32 {
        if let Some(ref net) = self.nnue {
            net.evaluate_board(board)
        } else {
            evaluate_pesto(board)
        }
    }

    #[inline(always)]
    fn check_limits(&mut self) -> bool {
        if self.aborted {
            return true;
        }
        if (self.local_nodes & 2047) == 0 {
            if self.stop.load(Ordering::Relaxed) {
                self.aborted = true;
                return true;
            }
            if let Some(hard) = self.hard_time_ms {
                if self.start.elapsed().as_millis() as u64 >= hard {
                    self.stop.store(true, Ordering::Relaxed);
                    self.aborted = true;
                    return true;
                }
            }
            if let Some(max_n) = self.max_nodes {
                let total = self.global_nodes.load(Ordering::Relaxed) + (self.local_nodes & 2047);
                if total >= max_n {
                    self.stop.store(true, Ordering::Relaxed);
                    self.aborted = true;
                    return true;
                }
            }
        }
        false
    }

    #[inline(always)]
    fn inc_nodes(&mut self) {
        self.local_nodes += 1;
        if (self.local_nodes & 1023) == 0 {
            self.global_nodes.fetch_add(1024, Ordering::Relaxed);
        }
    }

    fn flush_nodes(&mut self) {
        let rem = self.local_nodes & 1023;
        if rem > 0 {
            self.global_nodes.fetch_add(rem, Ordering::Relaxed);
            self.local_nodes -= rem;
        }
    }

    fn score_moves(
        &self,
        board: &Board,
        list: &MoveList,
        tt_move: Move,
        ply: usize,
        prev_move: Move,
        scores: &mut [i32; 256],
    ) {
        let k0 = if ply < MAX_PLY { self.killers[ply][0] } else { Move::NONE };
        let k1 = if ply < MAX_PLY { self.killers[ply][1] } else { Move::NONE };
        let cm = if !prev_move.is_none() {
            self.countermoves[prev_move.from() as usize][prev_move.to() as usize]
        } else {
            Move::NONE
        };
        let side = board.side as usize;

        for (i, &m) in list.as_slice().iter().enumerate() {
            if m == tt_move {
                scores[i] = 2_000_000;
            } else if m.is_capture() || m.is_promotion() {
                let victim_val = if m.is_ep() {
                    SEE_VALUES[PieceType::Pawn as usize]
                } else if let Some(cap) = board.mailbox[m.to() as usize] {
                    SEE_VALUES[cap.piece_type() as usize]
                } else {
                    0
                };
                let attacker_val = board.mailbox[m.from() as usize]
                    .map(|p| SEE_VALUES[p.piece_type() as usize])
                    .unwrap_or(100);
                let promo_bonus = m
                    .promotion_piece()
                    .map(|pt| SEE_VALUES[pt as usize])
                    .unwrap_or(0);
                let mvv_lva = victim_val * 10 - attacker_val + promo_bonus;

                if see_ge(board, m, 0) {
                    scores[i] = 1_000_000 + mvv_lva;
                } else {
                    scores[i] = -100_000 + mvv_lva;
                }
            } else if m == k0 {
                scores[i] = 900_000;
            } else if m == k1 {
                scores[i] = 850_000;
            } else if m == cm {
                scores[i] = 800_000;
            } else {
                scores[i] = self.history[side][m.from() as usize][m.to() as usize];
            }
        }
    }

    #[inline(always)]
    fn pick_next(list: &mut MoveList, scores: &mut [i32; 256], start: usize) -> Move {
        let mut best_idx = start;
        let mut best_score = scores[start];
        for i in (start + 1)..list.len {
            if scores[i] > best_score {
                best_score = scores[i];
                best_idx = i;
            }
        }
        if best_idx != start {
            list.moves.swap(start, best_idx);
            scores.swap(start, best_idx);
        }
        list.moves[start]
    }

    #[inline(always)]
    fn update_history(&mut self, side: usize, m: Move, bonus: i32) {
        let entry = &mut self.history[side][m.from() as usize][m.to() as usize];
        let clamped = bonus.clamp(-16_384, 16_384);
        *entry += clamped - (*entry * clamped.abs()) / 16_384;
    }

    fn qsearch(&mut self, board: &mut Board, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.inc_nodes();
        if self.check_limits() {
            return 0;
        }
        if ply > self.seldepth {
            self.seldepth = ply;
        }
        if ply >= MAX_PLY - 1 {
            return self.evaluate(board);
        }

        let in_check = board.in_check(board.side);
        let stand_pat = if !in_check {
            let eval = self.evaluate(board);
            if eval >= beta {
                return eval;
            }
            if eval > alpha {
                alpha = eval;
            }
            eval
        } else {
            -INF
        };

        let mut list = MoveList::new();
        generate_pseudo_legal(board, &mut list, !in_check);

        let mut scores = [0i32; 256];
        for (i, &m) in list.as_slice().iter().enumerate() {
            let victim = if m.is_ep() {
                SEE_VALUES[PieceType::Pawn as usize]
            } else if let Some(p) = board.mailbox[m.to() as usize] {
                SEE_VALUES[p.piece_type() as usize]
            } else {
                0
            };
            let attacker = board.mailbox[m.from() as usize]
                .map(|p| SEE_VALUES[p.piece_type() as usize])
                .unwrap_or(100);
            let promo = m
                .promotion_piece()
                .map(|pt| SEE_VALUES[pt as usize])
                .unwrap_or(0);
            scores[i] = victim * 10 - attacker + promo;
        }

        let mut best_score = stand_pat;
        let mut legal_moves = 0;

        for i in 0..list.len {
            let m = Self::pick_next(&mut list, &mut scores, i);

            if !in_check {
                // Delta pruning
                let gain = if m.is_ep() {
                    100
                } else if let Some(cap) = board.mailbox[m.to() as usize] {
                    SEE_VALUES[cap.piece_type() as usize]
                } else {
                    0
                } + if m.is_promotion() { 800 } else { 0 };

                if stand_pat + gain + 200 < alpha {
                    continue;
                }
                // SEE pruning of losing captures
                if !see_ge(board, m, 0) {
                    continue;
                }
            }

            let Some(undo) = board.try_make_move(m) else {
                continue;
            };
            legal_moves += 1;

            let score = -self.qsearch(board, -beta, -alpha, ply + 1);
            board.unmake_move(m, undo);

            if self.aborted {
                return 0;
            }

            if score > best_score {
                best_score = score;
                if score > alpha {
                    alpha = score;
                    if score >= beta {
                        break;
                    }
                }
            }
        }

        if in_check && legal_moves == 0 {
            return -MATE_SCORE + ply as i32;
        }

        best_score
    }

    #[allow(clippy::too_many_arguments)]
    fn negamax(
        &mut self,
        board: &mut Board,
        mut depth: i32,
        mut alpha: i32,
        beta: i32,
        ply: usize,
        allow_null: bool,
        prev_move: Move,
        excluded_move: Move,
    ) -> i32 {
        if ply < MAX_PLY {
            self.pv_len[ply] = 0;
        }

        let is_root = ply == 0;
        let is_pv = beta - alpha > 1;

        if !is_root {
            if board.halfmove_clock >= 100
                || board.is_repetition()
                || board.is_insufficient_material()
            {
                return 0;
            }
        }

        let in_check = board.in_check(board.side);

        // Check extension
        if in_check && depth < 64 {
            depth += 1;
        }

        if depth <= 0 || ply >= MAX_PLY - 1 {
            return self.qsearch(board, alpha, beta, ply);
        }

        self.inc_nodes();
        if self.check_limits() {
            return 0;
        }
        if ply > self.seldepth {
            self.seldepth = ply;
        }

        // Mate distance pruning
        if !is_root {
            let mating_value = MATE_SCORE - ply as i32;
            if mating_value < beta {
                if alpha >= mating_value {
                    return mating_value;
                }
            }
            let mated_value = -MATE_SCORE + ply as i32;
            if mated_value > alpha {
                if beta <= mated_value {
                    return mated_value;
                }
            }
        }

        // Transposition Table probe (skip if doing singular extension verification)
        let tt_entry = if excluded_move.is_none() {
            self.tt.probe(board.hash, ply as i32)
        } else {
            None
        };

        let mut tt_move = Move::NONE;
        if let Some(entry) = tt_entry {
            tt_move = entry.best_move;
            if !is_pv && entry.depth >= depth {
                match entry.bound {
                    BOUND_EXACT => return entry.score,
                    BOUND_LOWER if entry.score >= beta => return entry.score,
                    BOUND_UPPER if entry.score <= alpha => return entry.score,
                    _ => {}
                }
            }
        }

        let static_eval = if !in_check {
            self.evaluate(board)
        } else {
            -INF
        };

        // Reverse Futility Pruning (Static Null Move Pruning)
        if !is_pv
            && !in_check
            && excluded_move.is_none()
            && depth <= 6
            && beta.abs() < MATE_THRESHOLD
            && static_eval - 80 * depth >= beta
        {
            return static_eval;
        }

        // Null Move Pruning
        if allow_null
            && !is_pv
            && !in_check
            && excluded_move.is_none()
            && depth >= 3
            && static_eval >= beta
            && board.has_non_pawn_material(board.side)
        {
            let r = 3 + depth / 6;
            let (old_ep, old_hash) = board.make_null_move();
            let null_score = -self.negamax(
                board,
                depth - 1 - r,
                -beta,
                -beta + 1,
                ply + 1,
                false,
                Move::NONE,
                Move::NONE,
            );
            board.unmake_null_move(old_ep, old_hash);

            if self.aborted {
                return 0;
            }
            if null_score >= beta && null_score < MATE_THRESHOLD {
                return null_score;
            }
        }

        let mut list = MoveList::new();
        generate_pseudo_legal(board, &mut list, false);

        let mut scores = [0i32; 256];
        self.score_moves(board, &list, tt_move, ply, prev_move, &mut scores);

        let orig_alpha = alpha;
        let mut best_score = -INF;
        let mut best_move = Move::NONE;
        let mut moves_searched = 0usize;
        let mut quiets_tried = [Move::NONE; 64];
        let mut quiets_len = 0usize;

        for i in 0..list.len {
            let m = Self::pick_next(&mut list, &mut scores, i);
            if m == excluded_move {
                continue;
            }

            let is_quiet = !m.is_tactical();

            // Futility pruning, Late Move Pruning, and SEE pruning (non-root, non-PV)
            if !is_root && !is_pv && !in_check && moves_searched > 0 && best_score > -MATE_THRESHOLD
            {
                if is_quiet {
                    // Late Move Pruning (LMP)
                    if depth <= 3 && moves_searched >= (4 + (depth * depth) as usize) {
                        continue;
                    }
                    // Futility Pruning
                    if depth <= 3 && static_eval + 120 * depth <= alpha {
                        continue;
                    }
                } else if depth <= 4 && !see_ge(board, m, -50 * depth) {
                    continue;
                }
            }

            // Singular Extensions
            let mut extension = 0i32;
            if !is_root
                && depth >= 8
                && m == tt_move
                && excluded_move.is_none()
            {
                if let Some(entry) = tt_entry {
                    if entry.depth >= depth - 3
                        && (entry.bound == BOUND_LOWER || entry.bound == BOUND_EXACT)
                        && entry.score.abs() < MATE_THRESHOLD
                    {
                        let s_beta = (entry.score - 2 * depth).max(-MATE_THRESHOLD);
                        let s_depth = (depth - 1) / 2;
                        let s_score = self.negamax(
                            board,
                            s_depth,
                            s_beta - 1,
                            s_beta,
                            ply,
                            false,
                            prev_move,
                            m,
                        );
                        if !self.aborted && s_score < s_beta {
                            extension = 1;
                        }
                    }
                }
            }

            let Some(undo) = board.try_make_move(m) else {
                continue;
            };

            let gives_check = board.in_check(board.side);
            let new_depth = depth - 1 + extension;

            let mut score;
            if moves_searched == 0 {
                // Full window PVS search for the first move
                score = -self.negamax(
                    board,
                    new_depth,
                    -beta,
                    -alpha,
                    ply + 1,
                    true,
                    m,
                    Move::NONE,
                );
            } else {
                // Late Move Reductions (LMR)
                let mut reduction = 0i32;
                if depth >= 3 && moves_searched >= 3 && is_quiet && !in_check && !gives_check {
                    let d_idx = (depth as usize).min(63);
                    let m_idx = moves_searched.min(63);
                    reduction = self.lmr.0[d_idx][m_idx];
                    if is_pv {
                        reduction = (reduction - 1).max(0);
                    }
                    reduction = reduction.clamp(0, new_depth - 1);
                }

                // Zero-window reduced search
                score = -self.negamax(
                    board,
                    new_depth - reduction,
                    -alpha - 1,
                    -alpha,
                    ply + 1,
                    true,
                    m,
                    Move::NONE,
                );

                // Re-search at full depth if reduced search failed high
                if score > alpha && reduction > 0 {
                    score = -self.negamax(
                        board,
                        new_depth,
                        -alpha - 1,
                        -alpha,
                        ply + 1,
                        true,
                        m,
                        Move::NONE,
                    );
                }

                // Full window re-search for PV nodes if zero-window beat alpha
                if score > alpha && score < beta {
                    score = -self.negamax(
                        board,
                        new_depth,
                        -beta,
                        -alpha,
                        ply + 1,
                        true,
                        m,
                        Move::NONE,
                    );
                }
            }

            board.unmake_move(m, undo);

            if self.aborted {
                return 0;
            }

            moves_searched += 1;
            if is_quiet && quiets_len < 64 {
                quiets_tried[quiets_len] = m;
                quiets_len += 1;
            }

            if score > best_score {
                best_score = score;
                best_move = m;

                if score > alpha {
                    alpha = score;

                    // Update triangular PV table
                    if ply < MAX_PLY - 1 {
                        self.pv_table[ply][0] = m;
                        let child_len = self.pv_len[ply + 1].min(MAX_PLY - ply - 2);
                        for j in 0..child_len {
                            self.pv_table[ply][j + 1] = self.pv_table[ply + 1][j];
                        }
                        self.pv_len[ply] = child_len + 1;
                    }

                    if score >= beta {
                        // Quiet move heuristic updates (killers, countermove, history)
                        if is_quiet {
                            if ply < MAX_PLY && self.killers[ply][0] != m {
                                self.killers[ply][1] = self.killers[ply][0];
                                self.killers[ply][0] = m;
                            }
                            if !prev_move.is_none() {
                                self.countermoves[prev_move.from() as usize]
                                    [prev_move.to() as usize] = m;
                            }
                            let bonus = (depth * depth).min(400) * 16;
                            let side = board.side as usize;
                            self.update_history(side, m, bonus);
                            // History malus for previously tried quiets that failed to cut off
                            for &qm in &quiets_tried[..quiets_len.saturating_sub(1)] {
                                self.update_history(side, qm, -bonus);
                            }
                        }
                        break;
                    }
                }
            }
        }

        if moves_searched == 0 {
            if !excluded_move.is_none() {
                return alpha;
            }
            if in_check {
                return -MATE_SCORE + ply as i32;
            } else {
                return 0; // Stalemate
            }
        }

        // Store in Transposition Table
        if excluded_move.is_none() {
            let bound = if best_score >= beta {
                BOUND_LOWER
            } else if best_score > orig_alpha {
                BOUND_EXACT
            } else {
                BOUND_UPPER
            };
            self.tt
                .store(board.hash, best_move, best_score, depth, bound, ply as i32);
        }

        best_score
    }
}

pub fn format_uci_score(score: i32) -> String {
    if score > MATE_THRESHOLD {
        let plies = MATE_SCORE - score;
        let moves = (plies + 1) / 2;
        format!("mate {}", moves)
    } else if score < -MATE_THRESHOLD {
        let plies = MATE_SCORE + score;
        let moves = (plies + 1) / 2;
        format!("mate -{}", moves)
    } else {
        format!("cp {}", score)
    }
}

/// Runs Lazy SMP multi-threaded iterative deepening search with PVS + Aspiration Windows.
pub fn search_position<F>(
    board: &Board,
    tt: Arc<TranspositionTable>,
    nnue: Option<Arc<NnueNetwork>>,
    limits: SearchLimits,
    threads: usize,
    stop: Arc<AtomicBool>,
    mut on_info: F,
) -> SearchResult
where
    F: FnMut(&str),
{
    stop.store(false, Ordering::SeqCst);
    tt.new_search();

    let start = Instant::now();
    let global_nodes = Arc::new(AtomicU64::new(0));
    let num_threads = threads.max(1);

    let result = std::thread::scope(|scope| {
        // Spawn Lazy SMP helper threads sharing TT and stop flag
        for tid in 1..num_threads {
            let mut helper_board = board.clone();
            let tt_c = Arc::clone(&tt);
            let nnue_c = nnue.clone();
            let stop_c = Arc::clone(&stop);
            let nodes_c = Arc::clone(&global_nodes);
            let max_depth = limits.max_depth;
            let hard_time = limits.hard_time_ms;
            let max_nodes = limits.max_nodes;

            scope.spawn(move || {
                let mut worker =
                    Worker::new(tt_c, nnue_c, stop_c, nodes_c, start, hard_time, max_nodes);
                for depth in 1..=max_depth {
                    // Slight Lazy SMP depth staggering
                    let d = if depth > 1 && (tid % 2 == 1) {
                        depth + 1
                    } else {
                        depth
                    };
                    if d > max_depth {
                        break;
                    }
                    let _score = worker.negamax(
                        &mut helper_board,
                        d,
                        -INF,
                        INF,
                        0,
                        true,
                        Move::NONE,
                        Move::NONE,
                    );
                    if worker.aborted {
                        break;
                    }
                }
                worker.flush_nodes();
            });
        }

        // Main thread (tid 0): Iterative deepening + Aspiration Windows + UCI info
        let mut main_board = board.clone();
        let mut worker = Worker::new(
            Arc::clone(&tt),
            nnue,
            Arc::clone(&stop),
            Arc::clone(&global_nodes),
            start,
            limits.hard_time_ms,
            limits.max_nodes,
        );

        // Fallback legal move in case search aborts immediately
        let mut fallback = Move::NONE;
        {
            let mut list = MoveList::new();
            generate_pseudo_legal(&main_board, &mut list, false);
            for &m in list.as_slice() {
                if let Some(undo) = main_board.try_make_move(m) {
                    main_board.unmake_move(m, undo);
                    fallback = m;
                    break;
                }
            }
        }

        let mut best_move = fallback;
        let mut best_score = 0i32;
        let mut completed_depth = 0i32;
        let mut best_pv: Vec<Move> = if !fallback.is_none() {
            vec![fallback]
        } else {
            vec![]
        };

        for depth in 1..=limits.max_depth {
            worker.seldepth = 0;

            let mut alpha = -INF;
            let mut beta = INF;
            let mut delta = 25;

            if depth >= 4 && best_score.abs() < MATE_THRESHOLD {
                alpha = (best_score - delta).max(-INF);
                beta = (best_score + delta).min(INF);
            }

            let score = loop {
                let s = worker.negamax(
                    &mut main_board,
                    depth,
                    alpha,
                    beta,
                    0,
                    true,
                    Move::NONE,
                    Move::NONE,
                );
                if worker.aborted {
                    break s;
                }
                if s <= alpha {
                    alpha = (alpha - delta).max(-INF);
                    delta *= 2;
                    if delta > 1000 {
                        alpha = -INF;
                    }
                } else if s >= beta {
                    beta = (beta + delta).min(INF);
                    delta *= 2;
                    if delta > 1000 {
                        beta = INF;
                    }
                } else {
                    break s;
                }
            };

            if worker.aborted {
                break;
            }

            completed_depth = depth;
            best_score = score;
            if worker.pv_len[0] > 0 && !worker.pv_table[0][0].is_none() {
                best_move = worker.pv_table[0][0];
                best_pv = worker.pv_table[0][..worker.pv_len[0]].to_vec();
            }

            worker.flush_nodes();
            let elapsed_ms = start.elapsed().as_millis().max(1) as u64;
            let nodes = global_nodes.load(Ordering::Relaxed);
            let nps = (nodes * 1000) / elapsed_ms;
            let hashfull = tt.hashfull();
            let pv_str: Vec<String> = best_pv.iter().map(|m| m.to_uci()).collect();

            let info = format!(
                "info depth {} seldepth {} score {} nodes {} nps {} hashfull {} time {} pv {}",
                depth,
                worker.seldepth,
                format_uci_score(best_score),
                nodes,
                nps,
                hashfull,
                elapsed_ms,
                pv_str.join(" ")
            );
            on_info(&info);

            // Early exit on forced mate found quickly (unless infinite)
            if !limits.infinite
                && best_score.abs() > MATE_THRESHOLD
                && depth >= 4
                && limits.move_time_ms.is_none()
            {
                break;
            }

            // Soft time limit check between iterations
            if let Some(soft) = limits.soft_time_ms {
                if start.elapsed().as_millis() as u64 >= soft {
                    break;
                }
            }
        }

        // Signal all Lazy SMP helpers to stop
        stop.store(true, Ordering::SeqCst);
        worker.flush_nodes();

        SearchResult {
            best_move,
            score: best_score,
            depth: completed_depth,
            nodes: global_nodes.load(Ordering::Relaxed),
            pv: best_pv,
        }
    });

    result
}

/// Strength-limited search used when UCI_LimitStrength is on.
/// Scores every legal root move at an Elo-dependent depth, adds human-like noise,
/// and plays the move with the best noisy score.
pub fn search_limited<F>(
    board: &Board,
    tt: Arc<TranspositionTable>,
    nnue: Option<Arc<NnueNetwork>>,
    elo: u32,
    stop: Arc<AtomicBool>,
    mut on_info: F,
) -> SearchResult
where
    F: FnMut(&str),
{
    use crate::strength::{elo_params, Rng};

    stop.store(false, Ordering::SeqCst);
    tt.new_search();

    let start = Instant::now();
    let global_nodes = Arc::new(AtomicU64::new(0));
    let (depth, amp) = elo_params(elo);

    let mut worker = Worker::new(
        Arc::clone(&tt),
        nnue,
        Arc::clone(&stop),
        Arc::clone(&global_nodes),
        start,
        Some(4_000),
        None,
    );

    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678)
        ^ board.hash;
    let mut rng = Rng::new(seed);

    let mut b = board.clone();
    let mut list = MoveList::new();
    generate_pseudo_legal(&b, &mut list, false);

    let mut best_move = Move::NONE;
    let mut best_noisy = i32::MIN;
    let mut best_raw = 0i32;

    for &m in list.as_slice() {
        let Some(undo) = b.try_make_move(m) else {
            continue;
        };
        let raw = -worker.negamax(&mut b, depth - 1, -INF, INF, 1, true, m, Move::NONE);
        b.unmake_move(m, undo);

        if worker.aborted {
            if best_move.is_none() {
                best_move = m;
            }
            break;
        }

        // Never blur forced mates: weak engines still take a mate in one.
        let noisy = if raw.abs() < MATE_THRESHOLD {
            raw + rng.noise(amp)
        } else {
            raw
        };
        if noisy > best_noisy {
            best_noisy = noisy;
            best_raw = raw;
            best_move = m;
        }
    }

    worker.flush_nodes();
    let elapsed_ms = start.elapsed().as_millis().max(1) as u64;
    let nodes = global_nodes.load(Ordering::Relaxed);
    on_info(&format!(
        "info depth {} seldepth {} score {} nodes {} nps {} hashfull {} time {} pv {}",
        depth,
        worker.seldepth,
        format_uci_score(best_raw),
        nodes,
        nodes * 1000 / elapsed_ms,
        tt.hashfull(),
        elapsed_ms,
        best_move.to_uci()
    ));

    SearchResult {
        best_move,
        score: best_raw,
        depth,
        nodes,
        pv: if best_move.is_none() { vec![] } else { vec![best_move] },
    }
}
