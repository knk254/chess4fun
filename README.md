# Chess4Fun — Rust Bitboard Chess Engine & Interactive Studio

A high-performance chess engine written from scratch in pure Rust (zero external crate dependencies) paired with a real-time interactive web UI communicating directly over the **UCI protocol**.

## Architecture

### Rust Engine (`engine/`)
| Component | Implementation | File |
|---|---|---|
| **Board Representation** | 12 Piece Bitboards (`u64`) + 64-square Mailbox (`[Option<Piece>; 64]`) | `engine/src/board.rs` |
| **Bitboard Primitives** | `pop_lsb` (`trailing_zeros`), `knight_attacks`, `king_attacks`, `pawn_attacks`, passed pawn masks | `engine/src/bitboard.rs` |
| **Sliding Pieces** | Self-verifying **Magic Bitboards** for Rook, Bishop, and Queen attacks | `engine/src/magic.rs` |
| **Move Generation** | Stack-allocated `MoveList` (`[Move; 256]`, zero heap allocation), castling, en passant, promotions | `engine/src/movegen.rs` |
| **Zobrist Hashing** | Deterministic SplitMix64 incremental keys + 3-fold repetition detection | `engine/src/zobrist.rs` |
| **Perft Verification** | Exact Perft + Divide test suite (Startpos, Kiwipete, Positions 3–6) | `engine/src/perft.rs` |
| **Transposition Table** | Lockless `AtomicU64` XOR table safe for concurrent Lazy SMP threads | `engine/src/tt.rs` |
| **Search** | Iterative Deepening, Principal Variation Search (PVS), Aspiration Windows, Quiescence Search (delta + SEE pruning), Move Ordering (TT, MVV-LVA + SEE, Killers, Countermoves, History), Reverse Futility Pruning, Null Move Pruning, Futility Pruning, Late Move Pruning, Late Move Reductions (LMR), Check & Singular Extensions, **Lazy SMP** multi-threading | `engine/src/search.rs` |
| **Evaluation** | Tapered **PeSTO** Piece-Square Tables + Bishop Pair + Passed Pawns + X-Ray **SEE** | `engine/src/eval.rs` |
| **NNUE Support** | `(768 -> 256) x 2 -> 1` perspective network with SCReLU activation & incremental accumulator, compatible with weights trained via `bullet` | `engine/src/nnue.rs` |
| **Protocol** | Standard **UCI** (`uci`, `isready`, `setoption`, `ucinewgame`, `position`, `go`, `stop`, `quit`) + `perft`, `bench`, `d`, `eval`, `status` | `engine/src/uci.rs` |

### Interactive Web UI (`ui/`)
- **Native UCI Bridge (`ui/server.mjs`)**: Spawns the compiled Rust `chess4fun.exe` directly over stdin/stdout and streams live UCI `info` updates via Server-Sent Events (SSE).
- **Single Source of Truth**: Every legal move highlight, capture ring, promotion, check indicator, repetition/50-move draw, and SAN notation comes directly from the Perft-verified Rust move generator.
- **Features**: One clean screen. Drag-and-drop or click-to-move, an **opponent Elo slider from 500 to Max**, play as White, Black, or Random, Undo, Flip, Resign, a move list, and **fullscreen** (button or press `F`).

### Elo strength levels
Set with standard UCI options: `setoption name UCI_LimitStrength value true` and `setoption name UCI_Elo value <500-3000>`. Below 3000 the engine scores every root move at a shallow depth (depth 1 at 500 Elo up to depth 9 near 2900) and adds random "human error" noise that shrinks as Elo rises. It always takes a forced mate. At 3000 (Max) it switches to the full PVS + Lazy SMP search. The Elo numbers are approximate; they haven't been calibrated against rated opponents.

## Quick Start

### 1. Build & Run Everything
```powershell
.\scripts\start.ps1
```
Then open **http://127.0.0.1:3456** in your browser!

### 2. Run Rust Perft & Search Tests
```powershell
cd engine
cargo test --release
```

### 3. Run the Engine Directly via UCI CLI
```powershell
.\engine\target\release\chess4fun.exe
```
Example commands:
```
uci
setoption name Threads value 4
setoption name Hash value 128
position startpos
go depth 12
bench 10
perft 5
quit
```

## Training & Loading an NNUE Network (`bullet`)
The engine supports `(768 -> 256) x 2 -> 1` SCReLU quantized `i16` weights (`QA=255, QB=64, SCALE=400`):
```
setoption name EvalFile value path/to/quantised.bin
setoption name UseNNUE value true
```

## SPRT Strength Testing (`fastchess`)
When iterating on search/eval changes, compare `chess4fun_new.exe` against `chess4fun_old.exe` with `fastchess`:
```powershell
fastchess -engine cmd=chess4fun_new.exe name=New -engine cmd=chess4fun_old.exe name=Old `
  -each tc=8+0.08 -rounds 500 -concurrency 4 `
  -sprt elo0=0 elo1=5 alpha=0.05 beta=0.05
```
