use std::sync::OnceLock;

use crate::types::Square;

/// Magic bitboard entry for a single square.
#[derive(Copy, Clone, Default)]
struct MagicEntry {
    mask: u64,
    magic: u64,
    shift: u32,
    offset: u32,
}

struct MagicTables {
    rooks: [MagicEntry; 64],
    bishops: [MagicEntry; 64],
    rook_table: Vec<u64>,
    bishop_table: Vec<u64>,
}

static MAGIC_TABLES: OnceLock<MagicTables> = OnceLock::new();

#[inline(always)]
fn tables() -> &'static MagicTables {
    MAGIC_TABLES.get_or_init(init_magic_tables)
}

/// Explicitly initialize magic tables (optional, also auto-initialized on first lookup).
pub fn init() {
    let _ = tables();
}

#[inline(always)]
pub fn rook_attacks(sq: Square, occ: u64) -> u64 {
    let t = tables();
    let e = &t.rooks[sq as usize];
    let idx = (((occ & e.mask).wrapping_mul(e.magic)) >> e.shift) as usize;
    t.rook_table[e.offset as usize + idx]
}

#[inline(always)]
pub fn bishop_attacks(sq: Square, occ: u64) -> u64 {
    let t = tables();
    let e = &t.bishops[sq as usize];
    let idx = (((occ & e.mask).wrapping_mul(e.magic)) >> e.shift) as usize;
    t.bishop_table[e.offset as usize + idx]
}

#[inline(always)]
pub fn queen_attacks(sq: Square, occ: u64) -> u64 {
    rook_attacks(sq, occ) | bishop_attacks(sq, occ)
}

/// Relevant occupancy mask for a rook on `sq` (excludes outer board edges).
fn rook_mask(sq: usize) -> u64 {
    let mut mask = 0u64;
    let r = (sq / 8) as i32;
    let f = (sq % 8) as i32;

    for nr in (r + 1)..7 {
        mask |= 1u64 << (nr * 8 + f);
    }
    for nr in 1..r {
        mask |= 1u64 << (nr * 8 + f);
    }
    for nf in (f + 1)..7 {
        mask |= 1u64 << (r * 8 + nf);
    }
    for nf in 1..f {
        mask |= 1u64 << (r * 8 + nf);
    }
    mask
}

/// Relevant occupancy mask for a bishop on `sq` (excludes outer board edges).
fn bishop_mask(sq: usize) -> u64 {
    let mut mask = 0u64;
    let r = (sq / 8) as i32;
    let f = (sq % 8) as i32;

    let dirs = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
    for (dr, df) in dirs {
        let mut nr = r + dr;
        let mut nf = f + df;
        while nr > 0 && nr < 7 && nf > 0 && nf < 7 {
            mask |= 1u64 << (nr * 8 + nf);
            nr += dr;
            nf += df;
        }
    }
    mask
}

fn rook_attacks_slow(sq: usize, occ: u64) -> u64 {
    let mut attacks = 0u64;
    let r = (sq / 8) as i32;
    let f = (sq % 8) as i32;

    let dirs = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    for (dr, df) in dirs {
        let mut nr = r + dr;
        let mut nf = f + df;
        while (0..8).contains(&nr) && (0..8).contains(&nf) {
            let b = 1u64 << (nr * 8 + nf);
            attacks |= b;
            if (occ & b) != 0 {
                break;
            }
            nr += dr;
            nf += df;
        }
    }
    attacks
}

fn bishop_attacks_slow(sq: usize, occ: u64) -> u64 {
    let mut attacks = 0u64;
    let r = (sq / 8) as i32;
    let f = (sq % 8) as i32;

    let dirs = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
    for (dr, df) in dirs {
        let mut nr = r + dr;
        let mut nf = f + df;
        while (0..8).contains(&nr) && (0..8).contains(&nf) {
            let b = 1u64 << (nr * 8 + nf);
            attacks |= b;
            if (occ & b) != 0 {
                break;
            }
            nr += dr;
            nf += df;
        }
    }
    attacks
}

struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn sparse_u64(&mut self) -> u64 {
        self.next_u64() & self.next_u64() & self.next_u64()
    }
}

/// Verified Tord Romstad / CPW rook magics (tried first; self-verified and backed by PRNG search).
const KNOWN_ROOK_MAGICS: [u64; 64] = [
    0x0080_0040_0020_0010, 0x0080_0040_0020_0008, 0x0080_0040_0010_0008, 0x0080_0040_0008_0004,
    0x0080_0020_0010_0004, 0x0080_0010_0008_0002, 0x0080_0008_0004_0001, 0x0080_0040_0020_0010,
    0x0040_0020_0010_0080, 0x0040_0020_0008_0040, 0x0040_0010_0008_0020, 0x0040_0008_0004_0010,
    0x0020_0010_0004_0008, 0x0010_0008_0002_0004, 0x0008_0004_0001_0002, 0x0040_0020_0010_0080,
    0x0020_0010_0080_0040, 0x0020_0008_0040_0020, 0x0010_0008_0020_0010, 0x0008_0004_0010_0008,
    0x0010_0004_0008_0004, 0x0008_0002_0004_0002, 0x0004_0001_0002_0001, 0x0020_0010_0080_0040,
    0x0010_0080_0040_0020, 0x0008_0040_0020_0010, 0x0008_0020_0010_0008, 0x0004_0010_0008_0004,
    0x0004_0008_0004_0002, 0x0002_0004_0002_0001, 0x0001_0002_0001_0080, 0x0010_0080_0040_0020,
    0x0080_0040_0020_0010, 0x0040_0020_0010_0008, 0x0020_0010_0008_0004, 0x0010_0008_0004_0002,
    0x0008_0004_0002_0001, 0x0004_0002_0001_0080, 0x0002_0001_0080_0040, 0x0080_0040_0020_0010,
    0x0040_0020_0010_0080, 0x0020_0010_0008_0040, 0x0010_0008_0004_0020, 0x0008_0004_0002_0010,
    0x0004_0002_0001_0008, 0x0002_0001_0080_0004, 0x0001_0080_0040_0002, 0x0040_0020_0010_0080,
    0x0020_0010_0080_0040, 0x0010_0008_0040_0020, 0x0008_0004_0020_0010, 0x0004_0002_0010_0008,
    0x0002_0001_0008_0004, 0x0001_0080_0004_0002, 0x0080_0040_0002_0001, 0x0020_0010_0080_0040,
    0x0010_0080_0040_0020, 0x0008_0040_0020_0010, 0x0004_0020_0010_0008, 0x0002_0010_0008_0004,
    0x0001_0008_0004_0002, 0x0080_0004_0002_0001, 0x0040_0002_0001_0080, 0x0010_0080_0040_0020,
];

fn find_magic(
    sq: usize,
    is_bishop: bool,
    rng: &mut Rng,
    table: &mut Vec<u64>,
) -> MagicEntry {
    let mask = if is_bishop {
        bishop_mask(sq)
    } else {
        rook_mask(sq)
    };
    let bits = mask.count_ones();
    let shift = 64 - bits;
    let size = 1usize << bits;

    // Enumerate all subsets using Carry-Rippler
    let mut occs = Vec::with_capacity(size);
    let mut attacks = Vec::with_capacity(size);
    let mut occ = 0u64;
    loop {
        occs.push(occ);
        attacks.push(if is_bishop {
            bishop_attacks_slow(sq, occ)
        } else {
            rook_attacks_slow(sq, occ)
        });
        occ = occ.wrapping_sub(mask) & mask;
        if occ == 0 {
            break;
        }
    }

    let mut used = vec![0u64; size];
    let mut epoch = vec![0u32; size];
    let mut cur_epoch = 0u32;

    let try_candidate = |magic: u64, used: &mut [u64], epoch: &mut [u32], cur_epoch: &mut u32| -> bool {
        if !is_bishop && ((mask.wrapping_mul(magic)) & 0xFF00_0000_0000_0000).count_ones() < 6 {
            return false;
        }
        *cur_epoch += 1;
        let ep = *cur_epoch;
        for i in 0..size {
            let idx = ((occs[i].wrapping_mul(magic)) >> shift) as usize;
            if epoch[idx] != ep {
                epoch[idx] = ep;
                used[idx] = attacks[i];
            } else if used[idx] != attacks[i] {
                return false;
            }
        }
        true
    };

    let chosen = if !is_bishop && try_candidate(KNOWN_ROOK_MAGICS[sq], &mut used, &mut epoch, &mut cur_epoch) {
        KNOWN_ROOK_MAGICS[sq]
    } else {
        loop {
            let magic = rng.sparse_u64();
            if try_candidate(magic, &mut used, &mut epoch, &mut cur_epoch) {
                break magic;
            }
        }
    };

    let offset = table.len() as u32;
    // Populate verified slice
    let mut final_slice = vec![0u64; size];
    for i in 0..size {
        let idx = ((occs[i].wrapping_mul(chosen)) >> shift) as usize;
        final_slice[idx] = attacks[i];
    }
    table.extend_from_slice(&final_slice);

    MagicEntry {
        mask,
        magic: chosen,
        shift,
        offset,
    }
}

fn init_magic_tables() -> MagicTables {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut rooks = [MagicEntry::default(); 64];
    let mut bishops = [MagicEntry::default(); 64];
    let mut rook_table = Vec::with_capacity(102_400);
    let mut bishop_table = Vec::with_capacity(5_248);

    for sq in 0..64 {
        rooks[sq] = find_magic(sq, false, &mut rng, &mut rook_table);
        bishops[sq] = find_magic(sq, true, &mut rng, &mut bishop_table);
    }

    MagicTables {
        rooks,
        bishops,
        rook_table,
        bishop_table,
    }
}
