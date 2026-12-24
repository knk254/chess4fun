use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::board::Board;
use crate::types::{Color, Piece, Square};

/// (768 -> 256) x 2 -> 1 perspective NNUE architecture (compatible with `bullet` trainer).
pub const INPUT_SIZE: usize = 768;
pub const HIDDEN_SIZE: usize = 256;
pub const QA: i32 = 255;
pub const QB: i32 = 64;
pub const SCALE: i32 = 400;

#[derive(Clone)]
pub struct NnueNetwork {
    pub feature_weights: Vec<i16>, // [INPUT_SIZE * HIDDEN_SIZE]
    pub feature_bias: [i16; HIDDEN_SIZE],
    pub output_weights: [i16; HIDDEN_SIZE * 2],
    pub output_bias: i16,
}

#[derive(Clone)]
pub struct Accumulator {
    pub white: [i16; HIDDEN_SIZE],
    pub black: [i16; HIDDEN_SIZE],
}

impl Default for Accumulator {
    fn default() -> Self {
        Self {
            white: [0; HIDDEN_SIZE],
            black: [0; HIDDEN_SIZE],
        }
    }
}

#[inline(always)]
pub fn feature_index(piece: Piece, sq: Square, perspective: Color) -> usize {
    let color = piece.color() as usize;
    let pt = piece.piece_type() as usize;
    match perspective {
        Color::White => (color * 6 + pt) * 64 + (sq as usize),
        Color::Black => ((color ^ 1) * 6 + pt) * 64 + ((sq ^ 56) as usize),
    }
}

#[inline(always)]
fn screlu(x: i16) -> i32 {
    let c = (x as i32).clamp(0, QA);
    c * c
}

impl NnueNetwork {
    /// Load quantized binary weights exported from `bullet` (`(768 -> 256) x 2 -> 1`, i16 little-endian).
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let mut f = File::open(path).map_err(|e| format!("Failed to open NNUE file: {}", e))?;
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)
            .map_err(|e| format!("Failed to read NNUE file: {}", e))?;

        let expected_i16s = INPUT_SIZE * HIDDEN_SIZE + HIDDEN_SIZE + HIDDEN_SIZE * 2 + 1;
        let expected_bytes = expected_i16s * 2;
        if buf.len() < expected_bytes {
            return Err(format!(
                "NNUE file too small: got {} bytes, expected at least {} bytes for (768->256)x2->1",
                buf.len(),
                expected_bytes
            ));
        }

        let mut cursor = 0usize;
        let mut read_i16 = || -> i16 {
            let v = i16::from_le_bytes([buf[cursor], buf[cursor + 1]]);
            cursor += 2;
            v
        };

        let mut feature_weights = vec![0i16; INPUT_SIZE * HIDDEN_SIZE];
        for w in &mut feature_weights {
            *w = read_i16();
        }

        let mut feature_bias = [0i16; HIDDEN_SIZE];
        for b in &mut feature_bias {
            *b = read_i16();
        }

        let mut output_weights = [0i16; HIDDEN_SIZE * 2];
        for w in &mut output_weights {
            *w = read_i16();
        }

        let output_bias = read_i16();

        Ok(NnueNetwork {
            feature_weights,
            feature_bias,
            output_weights,
            output_bias,
        })
    }

    pub fn refresh_accumulator(&self, board: &Board, acc: &mut Accumulator) {
        acc.white.copy_from_slice(&self.feature_bias);
        acc.black.copy_from_slice(&self.feature_bias);

        board.iter_pieces(|piece, sq| {
            self.add_feature(acc, piece, sq);
        });
    }

    #[inline(always)]
    pub fn add_feature(&self, acc: &mut Accumulator, piece: Piece, sq: Square) {
        let w_off = feature_index(piece, sq, Color::White) * HIDDEN_SIZE;
        let b_off = feature_index(piece, sq, Color::Black) * HIDDEN_SIZE;
        let w_weights = &self.feature_weights[w_off..w_off + HIDDEN_SIZE];
        let b_weights = &self.feature_weights[b_off..b_off + HIDDEN_SIZE];

        for i in 0..HIDDEN_SIZE {
            acc.white[i] = acc.white[i].wrapping_add(w_weights[i]);
            acc.black[i] = acc.black[i].wrapping_add(b_weights[i]);
        }
    }

    #[inline(always)]
    pub fn sub_feature(&self, acc: &mut Accumulator, piece: Piece, sq: Square) {
        let w_off = feature_index(piece, sq, Color::White) * HIDDEN_SIZE;
        let b_off = feature_index(piece, sq, Color::Black) * HIDDEN_SIZE;
        let w_weights = &self.feature_weights[w_off..w_off + HIDDEN_SIZE];
        let b_weights = &self.feature_weights[b_off..b_off + HIDDEN_SIZE];

        for i in 0..HIDDEN_SIZE {
            acc.white[i] = acc.white[i].wrapping_sub(w_weights[i]);
            acc.black[i] = acc.black[i].wrapping_sub(b_weights[i]);
        }
    }

    /// Evaluates the current accumulator from `side`'s perspective in centipawns.
    pub fn evaluate_acc(&self, acc: &Accumulator, side: Color) -> i32 {
        let (us, them) = match side {
            Color::White => (&acc.white, &acc.black),
            Color::Black => (&acc.black, &acc.white),
        };

        let mut sum = 0i32;
        for i in 0..HIDDEN_SIZE {
            sum += screlu(us[i]) * (self.output_weights[i] as i32);
            sum += screlu(them[i]) * (self.output_weights[HIDDEN_SIZE + i] as i32);
        }

        let output = (sum / QA) + (self.output_bias as i32);
        (output * SCALE) / (QA * QB)
    }

    pub fn evaluate_board(&self, board: &Board) -> i32 {
        let mut acc = Accumulator::default();
        self.refresh_accumulator(board, &mut acc);
        self.evaluate_acc(&acc, board.side)
    }
}
