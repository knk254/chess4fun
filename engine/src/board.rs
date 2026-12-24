use crate::bitboard::{bit, king_attacks, knight_attacks, pawn_attacks, pop_lsb};
use crate::magic::{bishop_attacks, rook_attacks};
use crate::movegen::generate_legal_moves;
use crate::types::{
    make_sq, sq_file, sq_rank, sq_to_str, str_to_sq, Color, Move, MoveList, Piece, PieceType,
    Square, FLAG_KING_CASTLE, FLAG_QUEEN_CASTLE, NO_SQ,
};
use crate::zobrist::{piece_key, ZOBRIST};

pub const CASTLE_WK: u8 = 1;
pub const CASTLE_WQ: u8 = 2;
pub const CASTLE_BK: u8 = 4;
pub const CASTLE_BQ: u8 = 8;

pub const STARTPOS_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

const CASTLING_MASK: [u8; 64] = {
    let mut m = [15u8; 64];
    m[0] &= !CASTLE_WQ;  // a1
    m[4] &= !(CASTLE_WK | CASTLE_WQ); // e1
    m[7] &= !CASTLE_WK;  // h1
    m[56] &= !CASTLE_BQ; // a8
    m[60] &= !(CASTLE_BK | CASTLE_BQ); // e8
    m[63] &= !CASTLE_BK; // h8
    m
};

#[derive(Copy, Clone, Debug)]
pub struct UndoInfo {
    pub captured: Option<Piece>,
    pub castling: u8,
    pub ep_sq: u8,
    pub halfmove_clock: u16,
    pub hash: u64,
}

#[derive(Clone)]
pub struct Board {
    /// Bitboards indexed by [color][piece_type]
    pub pieces: [[u64; 6]; 2],
    /// Occupancy per color
    pub occupancy: [u64; 2],
    /// Combined occupancy of all pieces
    pub all_occ: u64,
    /// 64-square mailbox for O(1) piece lookup
    pub mailbox: [Option<Piece>; 64],
    pub side: Color,
    pub castling: u8,
    pub ep_sq: u8,
    pub halfmove_clock: u16,
    pub fullmove_number: u16,
    pub hash: u64,
    /// History of Zobrist hashes for repetition detection
    pub history: Vec<u64>,
}

impl Board {
    pub fn empty() -> Board {
        Board {
            pieces: [[0; 6]; 2],
            occupancy: [0; 2],
            all_occ: 0,
            mailbox: [None; 64],
            side: Color::White,
            castling: 0,
            ep_sq: NO_SQ,
            halfmove_clock: 0,
            fullmove_number: 1,
            hash: 0,
            history: Vec::with_capacity(512),
        }
    }

    pub fn startpos() -> Board {
        Board::from_fen(STARTPOS_FEN).expect("valid startpos FEN")
    }

    pub fn from_fen(fen: &str) -> Result<Board, String> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            return Err("FEN must have at least 4 fields".to_string());
        }

        let mut b = Board::empty();
        let ranks: Vec<&str> = parts[0].split('/').collect();
        if ranks.len() != 8 {
            return Err("FEN piece placement must have 8 ranks".to_string());
        }

        for (r_idx, rank_str) in ranks.iter().enumerate() {
            let rank = (7 - r_idx) as u8;
            let mut file = 0u8;
            for ch in rank_str.chars() {
                if let Some(d) = ch.to_digit(10) {
                    file += d as u8;
                } else if let Some(piece) = Piece::from_char(ch) {
                    if file >= 8 {
                        return Err("FEN rank overflow".to_string());
                    }
                    b.put_piece_no_hash(piece, make_sq(file, rank));
                    file += 1;
                } else {
                    return Err(format!("Invalid FEN char: {}", ch));
                }
            }
            if file != 8 {
                return Err(format!("FEN rank {} does not have 8 squares", rank + 1));
            }
        }

        b.side = match parts[1] {
            "w" => Color::White,
            "b" => Color::Black,
            _ => return Err("Invalid side to move in FEN".to_string()),
        };

        if parts[2] != "-" {
            for ch in parts[2].chars() {
                match ch {
                    'K' => b.castling |= CASTLE_WK,
                    'Q' => b.castling |= CASTLE_WQ,
                    'k' => b.castling |= CASTLE_BK,
                    'q' => b.castling |= CASTLE_BQ,
                    _ => return Err(format!("Invalid castling char: {}", ch)),
                }
            }
        }

        if parts[3] != "-" {
            b.ep_sq = str_to_sq(parts[3]).ok_or_else(|| "Invalid ep square in FEN".to_string())?;
        }

        if parts.len() >= 5 {
            b.halfmove_clock = parts[4].parse().unwrap_or(0);
        }
        if parts.len() >= 6 {
            b.fullmove_number = parts[5].parse().unwrap_or(1);
        }

        b.hash = b.compute_hash();
        Ok(b)
    }

    pub fn to_fen(&self) -> String {
        let mut fen = String::with_capacity(90);
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                let sq = make_sq(file, rank);
                if let Some(p) = self.mailbox[sq as usize] {
                    if empty > 0 {
                        fen.push(char::from_digit(empty, 10).unwrap());
                        empty = 0;
                    }
                    fen.push(p.to_char());
                } else {
                    empty += 1;
                }
            }
            if empty > 0 {
                fen.push(char::from_digit(empty, 10).unwrap());
            }
            if rank > 0 {
                fen.push('/');
            }
        }

        fen.push(' ');
        fen.push(if self.side == Color::White { 'w' } else { 'b' });
        fen.push(' ');

        if self.castling == 0 {
            fen.push('-');
        } else {
            if (self.castling & CASTLE_WK) != 0 {
                fen.push('K');
            }
            if (self.castling & CASTLE_WQ) != 0 {
                fen.push('Q');
            }
            if (self.castling & CASTLE_BK) != 0 {
                fen.push('k');
            }
            if (self.castling & CASTLE_BQ) != 0 {
                fen.push('q');
            }
        }

        fen.push(' ');
        if self.ep_sq != NO_SQ {
            fen.push_str(&sq_to_str(self.ep_sq));
        } else {
            fen.push('-');
        }

        fen.push_str(&format!(" {} {}", self.halfmove_clock, self.fullmove_number));
        fen
    }

    pub fn compute_hash(&self) -> u64 {
        let mut h = 0u64;
        for sq in 0..64u8 {
            if let Some(p) = self.mailbox[sq as usize] {
                h ^= piece_key(p, sq);
            }
        }
        if self.side == Color::Black {
            h ^= ZOBRIST.side;
        }
        h ^= ZOBRIST.castling[self.castling as usize];
        if self.ep_sq != NO_SQ {
            h ^= ZOBRIST.ep_file[sq_file(self.ep_sq) as usize];
        }
        h
    }

    #[inline(always)]
    pub fn piece_bb(&self, color: Color, pt: PieceType) -> u64 {
        self.pieces[color as usize][pt as usize]
    }

    #[inline(always)]
    pub fn king_sq(&self, color: Color) -> Square {
        self.pieces[color as usize][PieceType::King as usize].trailing_zeros() as Square
    }

    #[inline(always)]
    fn put_piece(&mut self, piece: Piece, sq: Square) {
        let b = bit(sq);
        let c = piece.color() as usize;
        let pt = piece.piece_type() as usize;
        self.pieces[c][pt] |= b;
        self.occupancy[c] |= b;
        self.all_occ |= b;
        self.mailbox[sq as usize] = Some(piece);
        self.hash ^= piece_key(piece, sq);
    }

    #[inline(always)]
    fn remove_piece(&mut self, piece: Piece, sq: Square) {
        let b = bit(sq);
        let c = piece.color() as usize;
        let pt = piece.piece_type() as usize;
        self.pieces[c][pt] ^= b;
        self.occupancy[c] ^= b;
        self.all_occ ^= b;
        self.mailbox[sq as usize] = None;
        self.hash ^= piece_key(piece, sq);
    }

    #[inline(always)]
    fn move_piece(&mut self, piece: Piece, from: Square, to: Square) {
        let from_to = bit(from) | bit(to);
        let c = piece.color() as usize;
        let pt = piece.piece_type() as usize;
        self.pieces[c][pt] ^= from_to;
        self.occupancy[c] ^= from_to;
        self.all_occ ^= from_to;
        self.mailbox[from as usize] = None;
        self.mailbox[to as usize] = Some(piece);
        self.hash ^= piece_key(piece, from) ^ piece_key(piece, to);
    }

    #[inline(always)]
    fn put_piece_no_hash(&mut self, piece: Piece, sq: Square) {
        let b = bit(sq);
        let c = piece.color() as usize;
        let pt = piece.piece_type() as usize;
        self.pieces[c][pt] |= b;
        self.occupancy[c] |= b;
        self.all_occ |= b;
        self.mailbox[sq as usize] = Some(piece);
    }

    #[inline(always)]
    fn remove_piece_no_hash(&mut self, piece: Piece, sq: Square) {
        let b = bit(sq);
        let c = piece.color() as usize;
        let pt = piece.piece_type() as usize;
        self.pieces[c][pt] ^= b;
        self.occupancy[c] ^= b;
        self.all_occ ^= b;
        self.mailbox[sq as usize] = None;
    }

    #[inline(always)]
    fn move_piece_no_hash(&mut self, piece: Piece, from: Square, to: Square) {
        let from_to = bit(from) | bit(to);
        let c = piece.color() as usize;
        let pt = piece.piece_type() as usize;
        self.pieces[c][pt] ^= from_to;
        self.occupancy[c] ^= from_to;
        self.all_occ ^= from_to;
        self.mailbox[from as usize] = None;
        self.mailbox[to as usize] = Some(piece);
    }

    #[inline(always)]
    pub fn is_square_attacked(&self, sq: Square, by: Color) -> bool {
        let c = by as usize;
        if (pawn_attacks(by.flip(), sq) & self.pieces[c][PieceType::Pawn as usize]) != 0 {
            return true;
        }
        if (knight_attacks(sq) & self.pieces[c][PieceType::Knight as usize]) != 0 {
            return true;
        }
        if (king_attacks(sq) & self.pieces[c][PieceType::King as usize]) != 0 {
            return true;
        }
        let queens = self.pieces[c][PieceType::Queen as usize];
        let diag = self.pieces[c][PieceType::Bishop as usize] | queens;
        if (bishop_attacks(sq, self.all_occ) & diag) != 0 {
            return true;
        }
        let ortho = self.pieces[c][PieceType::Rook as usize] | queens;
        if (rook_attacks(sq, self.all_occ) & ortho) != 0 {
            return true;
        }
        false
    }

    /// Returns a bitboard of all pieces (both colors) attacking `sq` with given `occ`.
    #[inline(always)]
    pub fn attackers_to(&self, sq: Square, occ: u64) -> u64 {
        let w = 0usize;
        let b = 1usize;
        let queens = self.pieces[w][PieceType::Queen as usize] | self.pieces[b][PieceType::Queen as usize];
        let rooks_queens = self.pieces[w][PieceType::Rook as usize] | self.pieces[b][PieceType::Rook as usize] | queens;
        let bishops_queens = self.pieces[w][PieceType::Bishop as usize] | self.pieces[b][PieceType::Bishop as usize] | queens;

        (pawn_attacks(Color::Black, sq) & self.pieces[w][PieceType::Pawn as usize])
            | (pawn_attacks(Color::White, sq) & self.pieces[b][PieceType::Pawn as usize])
            | (knight_attacks(sq) & (self.pieces[w][PieceType::Knight as usize] | self.pieces[b][PieceType::Knight as usize]))
            | (king_attacks(sq) & (self.pieces[w][PieceType::King as usize] | self.pieces[b][PieceType::King as usize]))
            | (bishop_attacks(sq, occ) & bishops_queens)
            | (rook_attacks(sq, occ) & rooks_queens)
    }

    #[inline(always)]
    pub fn in_check(&self, color: Color) -> bool {
        self.is_square_attacked(self.king_sq(color), color.flip())
    }

    #[inline(always)]
    pub fn has_non_pawn_material(&self, color: Color) -> bool {
        let c = color as usize;
        (self.pieces[c][PieceType::Knight as usize]
            | self.pieces[c][PieceType::Bishop as usize]
            | self.pieces[c][PieceType::Rook as usize]
            | self.pieces[c][PieceType::Queen as usize])
            != 0
    }

    /// Makes a move unconditionally and returns UndoInfo. Caller must verify legality if pseudo-legal.
    pub fn make_move(&mut self, m: Move) -> UndoInfo {
        let us = self.side;
        let them = us.flip();
        let from = m.from();
        let to = m.to();
        let moving = self.mailbox[from as usize].expect("moving piece must exist");
        let captured = if m.is_ep() {
            Some(Piece::new(them, PieceType::Pawn))
        } else {
            self.mailbox[to as usize]
        };

        let undo = UndoInfo {
            captured,
            castling: self.castling,
            ep_sq: self.ep_sq,
            halfmove_clock: self.halfmove_clock,
            hash: self.hash,
        };

        self.history.push(self.hash);

        // Update Zobrist: remove old castling and ep
        self.hash ^= ZOBRIST.castling[self.castling as usize];
        if self.ep_sq != NO_SQ {
            self.hash ^= ZOBRIST.ep_file[sq_file(self.ep_sq) as usize];
            self.ep_sq = NO_SQ;
        }

        // Halfmove clock
        if moving.piece_type() == PieceType::Pawn || m.is_capture() {
            self.halfmove_clock = 0;
        } else {
            self.halfmove_clock += 1;
        }

        if m.is_ep() {
            let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
            self.remove_piece(Piece::new(them, PieceType::Pawn), cap_sq);
            self.move_piece(moving, from, to);
        } else if m.is_castle() {
            self.move_piece(moving, from, to);
            let rook = Piece::new(us, PieceType::Rook);
            match (us, m.flags()) {
                (Color::White, FLAG_KING_CASTLE) => self.move_piece(rook, 7, 5),
                (Color::White, FLAG_QUEEN_CASTLE) => self.move_piece(rook, 0, 3),
                (Color::Black, FLAG_KING_CASTLE) => self.move_piece(rook, 63, 61),
                (Color::Black, FLAG_QUEEN_CASTLE) => self.move_piece(rook, 56, 59),
                _ => unreachable!(),
            }
        } else if let Some(promo_pt) = m.promotion_piece() {
            if let Some(cap) = captured {
                self.remove_piece(cap, to);
            }
            self.remove_piece(moving, from);
            self.put_piece(Piece::new(us, promo_pt), to);
        } else {
            if let Some(cap) = captured {
                self.remove_piece(cap, to);
            }
            self.move_piece(moving, from, to);
            if m.is_double_push() {
                self.ep_sq = (from + to) / 2;
                self.hash ^= ZOBRIST.ep_file[sq_file(self.ep_sq) as usize];
            }
        }

        self.castling &= CASTLING_MASK[from as usize] & CASTLING_MASK[to as usize];
        self.hash ^= ZOBRIST.castling[self.castling as usize];

        if us == Color::Black {
            self.fullmove_number += 1;
        }
        self.side = them;
        self.hash ^= ZOBRIST.side;

        undo
    }

    /// Tries to make a pseudo-legal move. If our king is left in check, unmakes it and returns None.
    #[inline(always)]
    pub fn try_make_move(&mut self, m: Move) -> Option<UndoInfo> {
        let us = self.side;
        let undo = self.make_move(m);
        if self.in_check(us) {
            self.unmake_move(m, undo);
            None
        } else {
            Some(undo)
        }
    }

    pub fn unmake_move(&mut self, m: Move, undo: UndoInfo) {
        self.side = self.side.flip();
        let us = self.side;
        let them = us.flip();
        let from = m.from();
        let to = m.to();

        if us == Color::Black {
            self.fullmove_number -= 1;
        }

        self.castling = undo.castling;
        self.ep_sq = undo.ep_sq;
        self.halfmove_clock = undo.halfmove_clock;
        self.hash = undo.hash;
        self.history.pop();

        if m.is_ep() {
            let pawn = Piece::new(us, PieceType::Pawn);
            self.move_piece_no_hash(pawn, to, from);
            let cap_sq = if us == Color::White { to - 8 } else { to + 8 };
            self.put_piece_no_hash(Piece::new(them, PieceType::Pawn), cap_sq);
        } else if m.is_castle() {
            let king = Piece::new(us, PieceType::King);
            self.move_piece_no_hash(king, to, from);
            let rook = Piece::new(us, PieceType::Rook);
            match (us, m.flags()) {
                (Color::White, FLAG_KING_CASTLE) => self.move_piece_no_hash(rook, 5, 7),
                (Color::White, FLAG_QUEEN_CASTLE) => self.move_piece_no_hash(rook, 3, 0),
                (Color::Black, FLAG_KING_CASTLE) => self.move_piece_no_hash(rook, 61, 63),
                (Color::Black, FLAG_QUEEN_CASTLE) => self.move_piece_no_hash(rook, 59, 56),
                _ => unreachable!(),
            }
        } else if let Some(promo_pt) = m.promotion_piece() {
            self.remove_piece_no_hash(Piece::new(us, promo_pt), to);
            self.put_piece_no_hash(Piece::new(us, PieceType::Pawn), from);
            if let Some(cap) = undo.captured {
                self.put_piece_no_hash(cap, to);
            }
        } else {
            let moving = self.mailbox[to as usize].expect("piece must be on `to` square");
            self.move_piece_no_hash(moving, to, from);
            if let Some(cap) = undo.captured {
                self.put_piece_no_hash(cap, to);
            }
        }
    }

    pub fn make_null_move(&mut self) -> (u8, u64) {
        let old_ep = self.ep_sq;
        let old_hash = self.hash;
        self.history.push(old_hash);
        if self.ep_sq != NO_SQ {
            self.hash ^= ZOBRIST.ep_file[sq_file(self.ep_sq) as usize];
            self.ep_sq = NO_SQ;
        }
        self.side = self.side.flip();
        self.hash ^= ZOBRIST.side;
        (old_ep, old_hash)
    }

    pub fn unmake_null_move(&mut self, old_ep: u8, old_hash: u64) {
        self.side = self.side.flip();
        self.ep_sq = old_ep;
        self.hash = old_hash;
        self.history.pop();
    }

    /// Repetition check for search (returns true on 2-fold repetition inside search / 3-fold overall).
    pub fn is_repetition(&self) -> bool {
        let len = self.history.len();
        let max_back = (self.halfmove_clock as usize).min(len);
        let mut idx = len;
        let mut step = 2usize;
        while step <= max_back {
            idx = len - step;
            if self.history[idx] == self.hash {
                return true;
            }
            step += 2;
        }
        let _ = idx;
        false
    }

    /// Strict 3-fold repetition check for game-over detection.
    pub fn is_threefold_repetition(&self) -> bool {
        let len = self.history.len();
        let max_back = (self.halfmove_clock as usize).min(len);
        let mut count = 1u32;
        let mut step = 2usize;
        while step <= max_back {
            if self.history[len - step] == self.hash {
                count += 1;
                if count >= 3 {
                    return true;
                }
            }
            step += 2;
        }
        false
    }

    pub fn is_insufficient_material(&self) -> bool {
        // Any pawns, rooks, or queens mean sufficient material
        if (self.pieces[0][PieceType::Pawn as usize]
            | self.pieces[1][PieceType::Pawn as usize]
            | self.pieces[0][PieceType::Rook as usize]
            | self.pieces[1][PieceType::Rook as usize]
            | self.pieces[0][PieceType::Queen as usize]
            | self.pieces[1][PieceType::Queen as usize])
            != 0
        {
            return false;
        }

        let wn = self.pieces[0][PieceType::Knight as usize].count_ones();
        let wb = self.pieces[0][PieceType::Bishop as usize].count_ones();
        let bn = self.pieces[1][PieceType::Knight as usize].count_ones();
        let bb = self.pieces[1][PieceType::Bishop as usize].count_ones();
        let total_minors = wn + wb + bn + bb;

        if total_minors <= 1 {
            return true; // K vs K, K+N vs K, K+B vs K
        }
        if total_minors == 2 && wb == 1 && bb == 1 {
            // Same-colored bishops
            let wsq = self.pieces[0][PieceType::Bishop as usize].trailing_zeros() as u8;
            let bsq = self.pieces[1][PieceType::Bishop as usize].trailing_zeros() as u8;
            let w_light = (sq_file(wsq) + sq_rank(wsq)) & 1;
            let b_light = (sq_file(bsq) + sq_rank(bsq)) & 1;
            return w_light == b_light;
        }
        false
    }

    pub fn parse_uci_move(&mut self, uci: &str) -> Option<Move> {
        let mut list = MoveList::new();
        generate_legal_moves(self, &mut list);
        for &m in list.as_slice() {
            if m.to_uci() == uci {
                return Some(m);
            }
        }
        None
    }

    /// Formats a legal move in Standard Algebraic Notation (SAN).
    pub fn move_to_san(&mut self, m: Move) -> String {
        let mut list = MoveList::new();
        generate_legal_moves(self, &mut list);

        let mut san = String::new();
        if m.flags() == FLAG_KING_CASTLE {
            san.push_str("O-O");
        } else if m.flags() == FLAG_QUEEN_CASTLE {
            san.push_str("O-O-O");
        } else {
            let moving = self.mailbox[m.from() as usize].unwrap();
            let pt = moving.piece_type();
            if pt == PieceType::Pawn {
                if m.is_capture() {
                    san.push((b'a' + sq_file(m.from())) as char);
                    san.push('x');
                }
                san.push_str(&sq_to_str(m.to()));
                if let Some(promo) = m.promotion_piece() {
                    san.push('=');
                    san.push(promo.san_char());
                }
            } else {
                san.push(pt.san_char());
                // Disambiguation
                let mut same_file = false;
                let mut same_rank = false;
                let mut ambiguous = false;
                for &other in list.as_slice() {
                    if other == m || other.to() != m.to() {
                        continue;
                    }
                    if let Some(op) = self.mailbox[other.from() as usize] {
                        if op == moving {
                            ambiguous = true;
                            if sq_file(other.from()) == sq_file(m.from()) {
                                same_file = true;
                            }
                            if sq_rank(other.from()) == sq_rank(m.from()) {
                                same_rank = true;
                            }
                        }
                    }
                }
                if ambiguous {
                    if !same_file {
                        san.push((b'a' + sq_file(m.from())) as char);
                    } else if !same_rank {
                        san.push((b'1' + sq_rank(m.from())) as char);
                    } else {
                        san.push_str(&sq_to_str(m.from()));
                    }
                }
                if m.is_capture() {
                    san.push('x');
                }
                san.push_str(&sq_to_str(m.to()));
            }
        }

        // Check / checkmate suffix
        let undo = self.make_move(m);
        if self.in_check(self.side) {
            let mut replies = MoveList::new();
            generate_legal_moves(self, &mut replies);
            if replies.is_empty() {
                san.push('#');
            } else {
                san.push('+');
            }
        }
        self.unmake_move(m, undo);

        san
    }

    pub fn pretty_print(&self) -> String {
        let mut out = String::new();
        out.push_str("  +---+---+---+---+---+---+---+---+\n");
        for rank in (0..8).rev() {
            out.push_str(&format!("{} |", rank + 1));
            for file in 0..8 {
                let sq = make_sq(file, rank);
                let ch = self.mailbox[sq as usize].map(|p| p.to_char()).unwrap_or(' ');
                out.push_str(&format!(" {} |", ch));
            }
            out.push_str("\n  +---+---+---+---+---+---+---+---+\n");
        }
        out.push_str("    a   b   c   d   e   f   g   h\n");
        out.push_str(&format!("FEN: {}\n", self.to_fen()));
        out.push_str(&format!("Key: {:016x}\n", self.hash));
        out
    }

    /// Helper to iterate all pieces of a color (used by NNUE / eval)
    #[inline(always)]
    pub fn iter_pieces<F: FnMut(Piece, Square)>(&self, mut f: F) {
        for c in 0..2 {
            let color = if c == 0 { Color::White } else { Color::Black };
            for pt in PieceType::ALL {
                let mut bb = self.pieces[c][pt as usize];
                let piece = Piece::new(color, pt);
                while bb != 0 {
                    let sq = pop_lsb(&mut bb);
                    f(piece, sq);
                }
            }
        }
    }
}
