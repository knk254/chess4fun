use crate::types::{Piece, Square};

/// Deterministic SplitMix64 generator for Zobrist hashing keys.
const fn splitmix64(mut x: u64) -> (u64, u64) {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x, z ^ (z >> 31))
}

pub struct ZobristKeys {
    pub piece_sq: [[u64; 64]; 12],
    pub side: u64,
    pub castling: [u64; 16],
    pub ep_file: [u64; 8],
}

pub const ZOBRIST: ZobristKeys = {
    let mut seed = 0x517C_C1B7_2722_0A95u64;
    let mut piece_sq = [[0u64; 64]; 12];
    let mut p = 0;
    while p < 12 {
        let mut sq = 0;
        while sq < 64 {
            let (ns, val) = splitmix64(seed);
            seed = ns;
            piece_sq[p][sq] = val;
            sq += 1;
        }
        p += 1;
    }

    let (ns, side) = splitmix64(seed);
    seed = ns;

    let mut castling = [0u64; 16];
    let mut c = 0;
    while c < 16 {
        let (ns, val) = splitmix64(seed);
        seed = ns;
        castling[c] = val;
        c += 1;
    }

    let mut ep_file = [0u64; 8];
    let mut f = 0;
    while f < 8 {
        let (ns, val) = splitmix64(seed);
        seed = ns;
        ep_file[f] = val;
        f += 1;
    }

    ZobristKeys {
        piece_sq,
        side,
        castling,
        ep_file,
    }
};

#[inline(always)]
pub const fn piece_key(piece: Piece, sq: Square) -> u64 {
    ZOBRIST.piece_sq[piece as usize][sq as usize]
}
