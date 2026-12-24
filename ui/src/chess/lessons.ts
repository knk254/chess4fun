import { Side } from '../types';

export interface LessonStep {
  fen: string;
  player: Side;
  prompt: string;
  hint: string;
  /** Alternating [playerMove, opponentReply, playerMove, ...] in UCI format */
  solution: string[];
  successText: string;
}

export interface Lesson {
  id: string;
  title: string;
  level: 'Beginner' | 'Intermediate' | 'Club';
  summary: string;
  steps: LessonStep[];
}

export const LESSONS: Lesson[] = [
  {
    id: 'opening-basics',
    title: 'Opening Principles',
    level: 'Beginner',
    summary: 'Claim the center, develop knights and bishops quickly, and castle your king to safety.',
    steps: [
      {
        fen: 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
        player: 'w',
        prompt: 'Stake a claim in the center and open lines for your queen and light-squared bishop.',
        hint: 'Push the king pawn two squares forward (e2 to e4).',
        solution: ['e2e4'],
        successText: '1. e4 controls the d5 and f5 central squares and opens diagonals right away.',
      },
      {
        fen: 'rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2',
        player: 'w',
        prompt: 'Develop a knight toward the center while attacking Black’s e5 pawn.',
        hint: 'Move the kingside knight from g1 to f3.',
        solution: ['g1f3'],
        successText: '2. Nf3 develops with tempo by attacking e5 and clears the way to castle.',
      },
      {
        fen: 'r1bqk1nr/pppp1ppp/2n5/2b1p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4',
        player: 'w',
        prompt: 'Your kingside pieces are out. Tuck your king into safety and activate the rook.',
        hint: 'Castle kingside by moving your king from e1 to g1.',
        solution: ['e1g1'],
        successText: 'Castling shields your king behind pawns and brings the h1 rook toward the center.',
      },
    ],
  },
  {
    id: 'hanging-pieces',
    title: 'Spotting Hanging Pieces',
    level: 'Beginner',
    summary: 'Always check for undefended enemy pieces — free material is the fastest way to win.',
    steps: [
      {
        fen: 'r1bqk2r/pppp1ppp/2n5/2b5/4n3/5N2/PPPP1PPP/RNBQR1K1 w kq - 0 6',
        player: 'w',
        prompt: 'Black left a knight undefended in the center. Capture it cleanly!',
        hint: 'Take the e4 knight with your rook on e1.',
        solution: ['e1e4'],
        successText: 'Rxe4 wins a whole knight for free — always scan for pieces with zero defenders.',
      },
      {
        fen: 'r1bqkbnr/ppp2ppp/2n5/3p4/4P3/2N5/PPPP1PPP/R1BQKBNR w KQkq - 0 4',
        player: 'w',
        prompt: 'Black’s d5 pawn is attacked twice and only defended once. Capture with the right piece!',
        hint: 'Capture on d5 with your e4 pawn (e4xd5).',
        solution: ['e4d5'],
        successText: 'exd5 wins a central pawn! Black cannot recapture with the queen because Nxd5 would win it.',
      },
    ],
  },
  {
    id: 'knight-forks',
    title: 'The Knight Fork',
    level: 'Beginner',
    summary: 'Attack two valuable pieces at once with a knight — your opponent can only save one.',
    steps: [
      {
        fen: 'q3k3/8/8/1N6/8/8/8/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Deliver a royal fork that checks the Black king and attacks the queen at the same time.',
        hint: 'Leap the knight from b5 to c7.',
        solution: ['b5c7', 'e8d7', 'c7a8'],
        successText: 'Nc7+ forks the king and queen. Because check must be answered first, the queen is won.',
      },
      {
        fen: '4r1k1/3q1p1p/8/3N4/8/8/5PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Find the family fork that attacks the king, queen, and rook all at once.',
        hint: 'Jump your knight from d5 to f6.',
        solution: ['d5f6', 'g8h8', 'f6d7'],
        successText: 'Nf6+ forks king, queen, and rook! Black has to move the king, leaving the queen for free.',
      },
    ],
  },
  {
    id: 'pins',
    title: 'Pins & Pinned Pieces',
    level: 'Beginner',
    summary: 'Trap an enemy piece in front of the king, then pile up attackers on the immobile piece.',
    steps: [
      {
        fen: '4k3/ppp2ppp/4q3/8/8/8/PPP2PPP/3R2K1 w - - 0 1',
        player: 'w',
        prompt: 'Pin Black’s queen to the king along the open file to win it.',
        hint: 'Slide your rook to e1.',
        solution: ['d1e1', 'e8f8', 'e1e6'],
        successText: 'Re1 pins the queen to the e8 king. The queen cannot legally move off the e-file.',
      },
      {
        fen: '4k3/ppp2ppp/2n5/1B6/3P4/8/PPP2PPP/4K3 w - - 0 1',
        player: 'w',
        prompt: 'Black’s knight on c6 is already pinned by your bishop. Attack it with a pawn!',
        hint: 'Push the d4 pawn to d5.',
        solution: ['d4d5', 'e8d7', 'd5c6'],
        successText: 'Put Pressure on the Pinned Piece! The knight cannot flee, so d5 wins it.',
      },
    ],
  },
  {
    id: 'essential-mates',
    title: 'Essential Checkmates',
    level: 'Beginner',
    summary: 'Master three must-know mating patterns: Back-Rank Mate, Queen & King Mate, and the Two-Rook Ladder.',
    steps: [
      {
        fen: '6k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1',
        player: 'w',
        prompt: 'Black’s king is trapped behind its own pawns. Deliver back-rank checkmate in one.',
        hint: 'Send your rook all the way to e8.',
        solution: ['e1e8'],
        successText: 'Re8# is classic back-rank checkmate — the pawns block the king’s escape squares.',
      },
      {
        fen: 'r5k1/8/6K1/8/8/8/1Q6/8 w - - 0 1',
        player: 'w',
        prompt: 'Your king supports the g7 square. Bring the queen right in front of the enemy king for mate.',
        hint: 'Move the queen from b2 to g7.',
        solution: ['b2g7'],
        successText: 'Qg7# is checkmate! Your king defends the queen and cuts off the escape squares.',
      },
      {
        fen: '3k4/R7/1R6/8/8/8/8/4K3 w - - 0 1',
        player: 'w',
        prompt: 'Your a7 rook seals the 7th rank. Use your second rook to finish the ladder mate.',
        hint: 'Move the b6 rook to b8.',
        solution: ['b6b8'],
        successText: 'Rb8# completes the ladder mate — one rook cuts off the rank, the other delivers mate.',
      },
    ],
  },
  {
    id: 'passed-pawns',
    title: 'Passed Pawns & Breakthrough',
    level: 'Beginner',
    summary: 'A passed pawn with no enemy pawns in front of it is a race to become a new queen.',
    steps: [
      {
        fen: '8/4P1k1/8/8/8/8/5PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Your e7 pawn is one square from promotion. Push it and promote to a queen!',
        hint: 'Move the e7 pawn to e8 and choose the Queen.',
        solution: ['e7e8q'],
        successText: 'e8=Q creates a brand-new queen and immediately decides the game.',
      },
      {
        fen: '8/ppp3k1/8/PPP5/8/8/8/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Classic 3-vs-3 pawn breakthrough! Sacrifice the middle pawn to force a passed pawn through.',
        hint: 'Push b5 to b6, then push a5 to a6 after Black captures.',
        solution: ['b5b6', 'c7b6', 'a5a6'],
        successText: '1. b6! cxb6 2. a6! breaks through — after bxa6, c6–c7–c8=Q is unstoppable!',
      },
    ],
  },
  {
    id: 'skewers',
    title: 'Skewers (X-Ray Attacks)',
    level: 'Intermediate',
    summary: 'Like a reverse pin: attack the more valuable piece in front so it must step aside and expose the piece behind it.',
    steps: [
      {
        fen: '4q3/8/8/4k3/8/8/8/3R2K1 w - - 0 1',
        player: 'w',
        prompt: 'Check the Black king on the e-file to skewer the queen standing behind it.',
        hint: 'Move your rook from d1 to e1.',
        solution: ['d1e1', 'e5d6', 'e1e8'],
        successText: 'Re1+ forces the king off the e-file, letting your rook capture the queen on e8.',
      },
      {
        fen: '6r1/8/4k3/8/8/8/2B5/5K2 w - - 0 1',
        player: 'w',
        prompt: 'Use your bishop to skewer the Black king and win the rook on g8.',
        hint: 'Move the bishop from c2 to b3.',
        solution: ['c2b3', 'e6e5', 'b3g8'],
        successText: 'Bb3+ skewers the king and rook along the a2–g8 diagonal.',
      },
    ],
  },
  {
    id: 'discovered-attacks',
    title: 'Discovered Double Check',
    level: 'Intermediate',
    summary: 'Move a blocking piece to unleash a hidden slider behind it. A double check forces the king to move.',
    steps: [
      {
        fen: '4k3/5ppp/8/1q6/4B3/8/5PPP/4R1K1 w - - 0 1',
        player: 'w',
        prompt: 'Unleash a discovered double check with your bishop that also attacks Black’s queen.',
        hint: 'Move your bishop from e4 to c6.',
        solution: ['e4c6', 'e8f8', 'c6b5'],
        successText: 'Bc6+ is a double check from both the bishop and the e1 rook! Black cannot capture the bishop and loses the queen.',
      },
    ],
  },
  {
    id: 'removing-defender',
    title: 'Removing the Defender',
    level: 'Intermediate',
    summary: 'When an enemy piece is guarded by just one defender, eliminate the defender first.',
    steps: [
      {
        fen: '6k1/pp3ppp/2n5/1B2b3/8/5N2/5PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Black’s c6 knight is the only piece defending the e5 bishop. Eliminate it first!',
        hint: 'Trade your bishop for the knight on c6, then take on e5.',
        solution: ['b5c6', 'b7c6', 'f3e5'],
        successText: '1. Bxc6 bxc6 2. Nxe5 removes the lone defender and wins a full piece.',
      },
      {
        fen: 'R2r2k1/5ppp/3q4/8/8/8/3Q1PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Black’s d8 rook is the only defender of the d6 queen. Remove it for a devastating finish!',
        hint: 'Capture the d8 rook with your a8 rook.',
        solution: ['a8d8', 'd6d8', 'd2d8'],
        successText: '1. Rxd8+! Qxd8 2. Qxd8# removes the defender and delivers back-rank checkmate.',
      },
    ],
  },
  {
    id: 'decoy-deflection',
    title: 'Decoy & Deflection',
    level: 'Intermediate',
    summary: 'Sacrifice material to lure the enemy king or defender onto a fatal square.',
    steps: [
      {
        fen: '7k/3q1p1p/8/8/4N3/8/5P1P/2K3R1 w - - 0 1',
        player: 'w',
        prompt: 'Lure Black’s king onto g8 so your knight can deliver a royal fork on f6!',
        hint: 'Sacrifice the rook on g8 with check, then jump the knight to f6.',
        solution: ['g1g8', 'h8g8', 'e4f6', 'g8h8', 'f6d7'],
        successText: '1. Rg8+! Kxg8 2. Nf6+! Kh8 3. Nxd7 — a textbook decoy sacrifice into a knight fork.',
      },
      {
        fen: 'r1b2k1r/ppp1bppp/8/1B1Q4/5q2/2P5/PPP2PPP/R3R1K1 w - - 1 1',
        player: 'w',
        prompt: 'Black’s e7 bishop guards the e8 square. Deflect it to deliver checkmate in 2!',
        hint: 'Sacrifice your queen on d8 with check.',
        solution: ['d5d8', 'e7d8', 'e1e8'],
        successText: '1. Qd8+! Bxd8 2. Re8# deflects the bishop away from the back rank.',
      },
    ],
  },
  {
    id: 'rook-endgames',
    title: 'Rook Activity & 7th Rank',
    level: 'Club',
    summary: 'In rook endgames, active rooks dominate: invade the 7th rank and cut off the enemy king.',
    steps: [
      {
        fen: 'r5k1/pp3ppp/8/8/8/8/PP3PPP/3R2K1 w - - 0 1',
        player: 'w',
        prompt: 'Take control of the open d-file and invade Black’s 7th rank to target their pawns.',
        hint: 'Slide your rook all the way to d7.',
        solution: ['d1d7'],
        successText: 'Rd7 seizes the 7th rank, paralyzes Black’s rook, and attacks the b7 and f7 pawns.',
      },
      {
        fen: '1r6/5k2/8/3KP3/8/8/8/R7 w - - 0 1',
        player: 'w',
        prompt: 'Drive Black’s king back to the 8th rank with check, then advance your passed pawn!',
        hint: 'Check on a7 first, then push e5 to e6.',
        solution: ['a1a7', 'f7g8', 'e5e6'],
        successText: '1. Ra7+ Kg8 2. e6! pushes the king away and clears the path for your passed pawn.',
      },
    ],
  },
  {
    id: 'greek-gift',
    title: 'The Greek Gift Sacrifice',
    level: 'Club',
    summary: 'When the defender on f6 is missing, Bxh7+ tears open the castled king for Ng5+ and Qh5.',
    steps: [
      {
        fen: 'r1bq1rk1/pppn1ppp/4p3/4P3/8/3B1N2/PPP2PPP/R1BQ1RK1 w - - 0 10',
        player: 'w',
        prompt: 'Black has no knight on f6 defending h7. Launch the classic Greek Gift sacrifice!',
        hint: 'Capture h7 with your bishop, then jump your knight to g5 with check.',
        solution: ['d3h7', 'g8h7', 'f3g5'],
        successText: '1. Bxh7+! Kxh7 2. Ng5+! drags the king into the open — your queen is ready to join.',
      },
      {
        fen: 'r1bq1rk1/pppn1pp1/4p3/4P1N1/8/8/PPP2PPP/R1BQ1RK1 w - - 2 12',
        player: 'w',
        prompt: 'Black’s king retreated to g8. Bring your queen to the h-file to threaten mate on h7!',
        hint: 'Swing your queen from d1 to h5.',
        solution: ['d1h5'],
        successText: 'Qh5! threatens Qh7# and gives White a crushing kingside attack.',
      },
    ],
  },
  {
    id: 'en-passant',
    title: 'En Passant Capture',
    level: 'Beginner',
    summary: 'When an enemy pawn advances two squares past your pawn on the 5th rank, you may capture it “in passing” on the very next move.',
    steps: [
      {
        fen: 'rnbqkbnr/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3',
        player: 'w',
        prompt: 'Black just pushed d7–d5 right past your e5 pawn. Capture it en passant!',
        hint: 'Move your e5 pawn diagonally to the empty d6 square.',
        solution: ['e5d6'],
        successText: 'exd6 e.p. captures the d5 pawn as if it had only moved one square forward.',
      },
      {
        fen: '6k1/5ppp/8/1Pp5/8/8/5PPP/6K1 w - c6 0 1',
        player: 'w',
        prompt: 'Black tried to sneak past with c7–c5. Use en passant to create a dangerous passed pawn!',
        hint: 'Capture en passant by moving your b5 pawn to c6.',
        solution: ['b5c6'],
        successText: 'bxc6 e.p. leaves Black with no pawns on the queenside to stop your c-pawn!',
      },
    ],
  },
  {
    id: 'opening-traps',
    title: 'Classic Opening Traps',
    level: 'Beginner',
    summary: 'Learn how to shut down Scholar’s Mate as Black and how to target the weak f7 square as White.',
    steps: [
      {
        fen: 'r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 3 3',
        player: 'b',
        prompt: 'White threatens Scholar’s Mate (Qxf7#)! Defend f7 and kick the White queen away at the same time.',
        hint: 'Push the g7 pawn one square to g6.',
        solution: ['g7g6'],
        successText: '3... g6! blocks the queen’s attack on f7 and forces White’s queen to retreat.',
      },
      {
        fen: 'r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4',
        player: 'w',
        prompt: 'Launch the Knight Attack (Fried Liver setup) by attacking Black’s vulnerable f7 pawn twice!',
        hint: 'Jump your f3 knight to g5.',
        solution: ['f3g5'],
        successText: '4. Ng5! puts immediate pressure on f7 alongside the c4 bishop.',
      },
    ],
  },
  {
    id: 'queen-bishop-battery',
    title: 'Queen & Bishop Battery',
    level: 'Beginner',
    summary: 'Line up your queen and bishop on the same diagonal to double their firepower against the enemy king.',
    steps: [
      {
        fen: 'r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5Q2/PPPP1PPP/RNB1K1NR w KQkq - 4 4',
        player: 'w',
        prompt: 'Your queen and bishop both aim at f7. Finish the attack with checkmate in one!',
        hint: 'Capture the f7 pawn with your queen.',
        solution: ['f3f7'],
        successText: 'Qxf7# is checkmate — the c4 bishop protects the queen on f7.',
      },
      {
        fen: 'r4r1k/ppp2ppp/8/8/8/8/PPB2PPP/R2Q2K1 w - - 0 1',
        player: 'w',
        prompt: 'Build a queen-and-bishop battery on the b1–h7 diagonal, then deliver checkmate on h7!',
        hint: 'Move your queen to d3 in front of the c2 bishop, then capture h7.',
        solution: ['d1d3', 'f8e8', 'd3h7'],
        successText: '1. Qd3! sets up the battery with Bc2, and 2. Qxh7# finishes the mate.',
      },
    ],
  },
  {
    id: 'back-rank-luft',
    title: 'Back-Rank Defense (Luft)',
    level: 'Beginner',
    summary: 'Create an escape square (“luft”) for your castled king so enemy rooks can never trap you on the back rank.',
    steps: [
      {
        fen: '2r3k1/5ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1',
        player: 'w',
        prompt: 'Your king is boxed in on the 1st rank. Give it a safe escape square on the kingside.',
        hint: 'Push the h2 pawn one square to h3.',
        solution: ['h2h3'],
        successText: 'h3 creates “luft” so your king can step to h2 if Black ever checks on the 1st rank.',
      },
      {
        fen: 'r5k1/5ppp/8/8/8/7P/5PP1/4R1K1 b - - 0 1',
        player: 'b',
        prompt: 'White’s rook eyes the e8 square. Create luft for your Black king before it’s too late!',
        hint: 'Push the h7 pawn to h6.',
        solution: ['h7h6'],
        successText: 'h6 gives your king an escape square on h7 and neutralizes back-rank mate threats.',
      },
    ],
  },
  {
    id: 'zwischenzug',
    title: 'Zwischenzug (In-Between Move)',
    level: 'Intermediate',
    summary: 'Don’t recapture on autopilot! First look for a forcing in-between check or threat that wins extra material.',
    steps: [
      {
        fen: '4k3/pp3ppp/1qb5/3Q4/8/4B3/5PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Both queens are under attack. Insert an in-between capture with check before taking Black’s queen!',
        hint: 'Capture the c6 bishop with your queen (check!), then take the b6 queen with your bishop.',
        solution: ['d5c6', 'b7c6', 'e3b6'],
        successText: '1. Qxc6+! bxc6 2. Bxb6 wins a whole bishop thanks to the forcing in-between check.',
      },
      {
        fen: 'r5k1/4bppp/2N5/8/q2Q4/8/5PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Your queen is attacked on d4. Find the in-between knight capture with check before trading queens!',
        hint: 'Take the e7 bishop with your knight first, then trade queens on a4.',
        solution: ['c6e7', 'g8f8', 'd4a4'],
        successText: '1. Nxe7+! Kf8 2. Qxa4 wins a free bishop before resolving the queen tension.',
      },
    ],
  },
  {
    id: 'smothered-mate-lesson',
    title: 'Philidor’s Smothered Mate',
    level: 'Intermediate',
    summary: 'Learn the legendary queen sacrifice that forces the opponent’s own rook to box in their king for knight mate.',
    steps: [
      {
        fen: '6rk/6pp/8/6N1/8/8/5PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'First, spot the basic smothered mate pattern with your knight in one move.',
        hint: 'Jump the g5 knight to f7.',
        solution: ['g5f7'],
        successText: 'Nf7# — the Black rook and pawns completely smother their own king.',
      },
      {
        fen: '5rk1/5Npp/8/8/8/1Q6/5PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Philidor’s Legacy! Start with a double check, sacrifice your queen on g8, and deliver smothered mate!',
        hint: 'Play Nh6+ (double check), then Qg8+! forcing Rxg8, then Nf7#.',
        solution: ['f7h6', 'g8h8', 'b3g8', 'f8g8', 'h6f7'],
        successText: '1. Nh6+ Kh8 2. Qg8+! Rxg8 3. Nf7# — one of the most famous checkmates in chess history!',
      },
    ],
  },
  {
    id: 'king-pawn-opposition',
    title: 'King & Pawn Opposition',
    level: 'Intermediate',
    summary: 'In pawn endgames, the king leads the way: seize direct opposition to push the enemy king aside.',
    steps: [
      {
        fen: '4k3/8/3K4/4P3/8/8/8/8 w - - 0 1',
        player: 'w',
        prompt: 'Take direct opposition in front of Black’s king to force it aside and escort your pawn!',
        hint: 'Move your king to e6, then outflank to f7 when Black steps to d8.',
        solution: ['d6e6', 'e8d8', 'e6f7'],
        successText: '1. Ke6! Kd8 2. Kf7! controls the e8 promotion square — the pawn now marches home.',
      },
      {
        fen: '2k5/8/3KP3/8/8/8/8/8 w - - 0 1',
        player: 'w',
        prompt: 'Your king already controls the key squares. Push the pawn and promote to a queen!',
        hint: 'Advance e6 to e7, then promote on e8.',
        solution: ['e6e7', 'c8b7', 'e7e8q'],
        successText: '1. e7 Kb7 2. e8=Q! Clean king-and-pawn technique.',
      },
    ],
  },
  {
    id: 'classic-mating-nets',
    title: 'Boden’s & Anastasia’s Mate',
    level: 'Club',
    summary: 'Two devastating club-level queen sacrifices that unleash crisscross bishops or a rook-and-knight mating net.',
    steps: [
      {
        fen: '2kr4/pp1p4/2n5/8/5B2/2Q5/4BPPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Boden’s Mate! Sacrifice your queen on c6 to open the a6–f1 diagonal for your crisscross bishops.',
        hint: 'Capture on c6 with your queen, then deliver checkmate with Ba6#.',
        solution: ['c3c6', 'b7c6', 'e2a6'],
        successText: '1. Qxc6+! bxc6 2. Ba6# — the two bishops slice across the king from opposite diagonals!',
      },
      {
        fen: '7k/4N1pp/8/7Q/8/R7/5PPP/6K1 w - - 0 1',
        player: 'w',
        prompt: 'Anastasia’s Mate! Sacrifice your queen on h7 to drag the king onto the h-file for your rook.',
        hint: 'Play Qxh7+! forcing Kxh7, then swing the a3 rook to h3#.',
        solution: ['h5h7', 'h8h7', 'a3h3'],
        successText: '1. Qxh7+! Kxh7 2. Rh3# — the knight on e7 cuts off g8 and g6 completely.',
      },
    ],
  },
];
