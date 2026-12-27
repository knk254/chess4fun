# Chess4Fun

A fast bitboard chess engine written from scratch in pure Rust (zero external crate dependencies) with a built-in interactive chess game—all packed into a single standalone `.exe`.

## Easy Way to Play (No Setup Needed)

1. Go to the **[Latest Release](https://github.com/knk254/chess4fun/releases/latest)** and download **`chess4fun-windows-x86_64.exe`**.
2. **Double-click** `chess4fun-windows-x86_64.exe`.
3. Your browser opens automatically with the full game ready to play—no Rust, no Node.js, and no extra files required.
4. Keep the small console window open while you play; close it (or press `Ctrl+C`) when you’re done.

> **Tip:** Press **`F`** (or click the top-right fullscreen icon) anytime to play in fullscreen.

### What You Can Do
- **Play vs Engine**: Choose opponent strength from **500 Elo to Max**, play as White, Black, or Random, with Undo, Flip, Resign, and a clean move list.
- **2 Players (Pass & Play)**: Play locally with a friend, including optional smooth 180° auto-flip after each turn.
- **Lessons**: **20 interactive lessons** (41 guided steps) across Beginner, Intermediate, and Club levels.
- **Tactics**: **12 interactive puzzles** filterable by theme (Checkmate, Fork, Pin & Skewer, Sacrifice) with board hints.

---

## Build From Source

If you want to build or modify the project yourself:

```powershell
# 1. Build the frontend (so it gets embedded into the .exe)
cd ui
npm install
npm run build

# 2. Build the standalone Rust executable
cd ..\engine
cargo build --release

# 3. Launch the game
.\target\release\chess4fun.exe
```

Or run the all-in-one PowerShell helper:
```powershell
.\scripts\start.ps1
```

### Run Tests (Perft & Search)
```powershell
cd engine
cargo test --release
```

---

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
| **Elo Strength Limiter** | Standard `UCI_LimitStrength` / `UCI_Elo` (500–3000) | `engine/src/strength.rs` |
| **Evaluation** | Tapered **PeSTO** Piece-Square Tables + Bishop Pair + Passed Pawns + X-Ray **SEE** | `engine/src/eval.rs` |
| **NNUE Support** | `(768 -> 256) x 2 -> 1` perspective network with SCReLU activation & incremental accumulator, compatible with weights trained via `bullet` | `engine/src/nnue.rs` |
| **Built-in Game Server** | Pure-Rust HTTP + SSE server serving the embedded `ui/dist/` bundle | `engine/src/web.rs`, `engine/build.rs` |
| **Protocol** | Standard **UCI** (`uci`, `isready`, `setoption`, `ucinewgame`, `position`, `go`, `stop`, `quit`) + `perft`, `bench`, `d`, `eval`, `status` | `engine/src/uci.rs` |

### Elo Strength Levels
Set with standard UCI options: `setoption name UCI_LimitStrength value true` and `setoption name UCI_Elo value <500-3000>`. Below 3000 the engine scores every root move at a shallow depth (depth 1 at 500 Elo up to depth 9 near 2900) and adds random "human error" noise that shrinks as Elo rises. It always takes a forced mate. At 3000 (Max) it switches to the full PVS + Lazy SMP search. The Elo numbers are approximate and have not been calibrated against rated opponents.

---

## Using as a UCI Engine (CLI / Chess GUIs)

When launched by a UCI GUI (CuteChess, FastChess, Arena) or via piped stdin, `chess4fun.exe` automatically runs in UCI mode. To open UCI mode manually in a terminal, pass `--uci`:

```powershell
.\engine\target\release\chess4fun.exe --uci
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

### Training & Loading an NNUE Network (`bullet`)
The engine supports `(768 -> 256) x 2 -> 1` SCReLU quantized `i16` weights (`QA=255, QB=64, SCALE=400`):
```
setoption name EvalFile value path/to/quantised.bin
setoption name UseNNUE value true
```

### SPRT Strength Testing (`fastchess`)
When iterating on search/eval changes, compare `chess4fun_new.exe` against `chess4fun_old.exe` with `fastchess`:
```powershell
fastchess -engine cmd=chess4fun_new.exe name=New -engine cmd=chess4fun_old.exe name=Old `
  -each tc=8+0.08 -rounds 500 -concurrency 4 `
  -sprt elo0=0 elo1=5 alpha=0.05 beta=0.05
```
