import { Side } from '../types';

export type TacticTheme = 'Checkmate' | 'Fork' | 'Pin & Skewer' | 'Sacrifice';

export interface TacticPuzzle {
  id: string;
  title: string;
  theme: TacticTheme;
  rating: number;
  fen: string;
  player: Side;
  goal: string;
  hint: string;
  /** Alternating [playerMove, opponentReply, playerMove, ...] in UCI format */
  solution: string[];
  explanation: string;
}

export const TACTICS: TacticPuzzle[] = [
  {
    id: 'back-rank-1',
    title: 'Back-Rank Strike',
    theme: 'Checkmate',
    rating: 600,
    fen: '6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Checkmate in 1',
    hint: 'Use the open d-file to reach the 8th rank.',
    solution: ['d1d8'],
    explanation: 'Rd8# traps the king behind its own f7–h7 pawn shield.',
  },
  {
    id: 'pawn-fork',
    title: 'Little Pawn, Big Fork',
    theme: 'Fork',
    rating: 700,
    fen: '6k1/5ppp/8/2n1b3/8/8/3P1PPP/6K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Win a piece',
    hint: 'Push a central pawn two squares to attack both minor pieces.',
    solution: ['d2d4', 'e5d6', 'd4c5'],
    explanation: 'd4 forks the knight on c5 and bishop on e5, winning a full piece.',
  },
  {
    id: 'royal-fork',
    title: 'Royal Knight Fork',
    theme: 'Fork',
    rating: 750,
    fen: 'q3k3/p4ppp/8/1N6/8/8/5PPP/6K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Win the queen',
    hint: 'Jump your knight to check the king and attack a8.',
    solution: ['b5c7', 'e8d7', 'c7a8'],
    explanation: 'Nc7+ checks the king while attacking the queen on a8.',
  },
  {
    id: 'bishop-pin',
    title: 'Fatal Diagonal Pin',
    theme: 'Pin & Skewer',
    rating: 850,
    fen: '6k1/5qpp/8/8/8/8/5PPP/3B2K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Win the queen',
    hint: 'Pin the queen to the g8 king along the a2–g8 diagonal.',
    solution: ['d1b3', 'g8f8', 'b3f7'],
    explanation: 'Bb3 pins Black’s queen to the king so it cannot escape.',
  },
  {
    id: 'smothered-1',
    title: 'Smothered Mate',
    theme: 'Checkmate',
    rating: 900,
    fen: '6rk/6pp/8/6N1/8/8/5PPP/6K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Checkmate in 1',
    hint: 'The Black king is completely boxed in. Deliver check with the knight.',
    solution: ['g5f7'],
    explanation: 'Nf7# is smothered mate — the king’s own rook and pawns seal every escape square.',
  },
  {
    id: 'arabian-mate',
    title: 'Arabian Mate',
    theme: 'Checkmate',
    rating: 950,
    fen: '7k/R7/5N2/8/8/8/8/6K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Checkmate in 1',
    hint: 'Your knight covers g8 and defends h7.',
    solution: ['a7h7'],
    explanation: 'Rh7# is the classic Arabian Mate, combining rook and knight against a cornered king.',
  },
  {
    id: 'rook-skewer',
    title: 'File Skewer',
    theme: 'Pin & Skewer',
    rating: 1000,
    fen: '4r3/8/4k3/8/8/8/5PPP/3R2K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Win the rook',
    hint: 'Check the king on the e-file to expose the rook behind it.',
    solution: ['d1e1', 'e6d7', 'e1e8'],
    explanation: 'Re1+ forces the king off the e-file, leaving the e8 rook undefended.',
  },
  {
    id: 'queen-sac-mate2',
    title: 'Queen Sacrifice Mate',
    theme: 'Sacrifice',
    rating: 1150,
    fen: 'r1b2k1r/ppp1bppp/8/1B1Q4/5q2/2P5/PPP2PPP/R3R1K1 w - - 1 1',
    player: 'w',
    goal: 'White to move — Checkmate in 2',
    hint: 'Sacrifice the queen on d8 to deflect the bishop guarding e8.',
    solution: ['d5d8', 'e7d8', 'e1e8'],
    explanation: '1. Qd8+! Bxd8 2. Re8# deflects the e7 bishop from the back rank.',
  },
  {
    id: 'double-check-black',
    title: 'Double Check Ambush',
    theme: 'Pin & Skewer',
    rating: 1250,
    fen: '4r1k1/5ppp/8/4n3/1Q6/8/5PPP/4K3 b - - 0 1',
    player: 'b',
    goal: 'Black to move — Win the White queen',
    hint: 'Jump the knight to give double check while attacking b4.',
    solution: ['e5d3', 'e1f1', 'd3b4'],
    explanation: 'Nd3+ gives double check from the knight and e8 rook, so White cannot save the queen.',
  },
  {
    id: 'opera-mate',
    title: 'The Opera Game Finish',
    theme: 'Sacrifice',
    rating: 1350,
    fen: '4kb1r/p2n1ppp/4q3/4p1B1/4P3/1Q6/PPP2PPP/2KR4 w k - 1 16',
    player: 'w',
    goal: 'White to move — Checkmate in 2 (Paul Morphy, 1858)',
    hint: 'Sacrifice the queen on b8 to open the d-file for your rook.',
    solution: ['b3b8', 'd7b8', 'd1d8'],
    explanation: 'Morphy’s immortal finish: 16. Qb8+! Nxb8 17. Rd8#!',
  },
  {
    id: 'anastasia-mate',
    title: 'Anastasia’s Mate',
    theme: 'Sacrifice',
    rating: 1450,
    fen: '7k/4N1pp/8/7Q/8/R7/5PPP/6K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Checkmate in 2',
    hint: 'Sacrifice the queen on h7 to drag the king onto the h-file for your rook.',
    solution: ['h5h7', 'h8h7', 'a3h3'],
    explanation: '1. Qxh7+! Kxh7 2. Rh3# — the knight on e7 seals g8 and g6.',
  },
  {
    id: 'promotion-mate',
    title: 'Clearing the Promotion Square',
    theme: 'Sacrifice',
    rating: 1550,
    fen: '2r1r1k1/3P1ppp/8/8/8/8/5PPP/4R1K1 w - - 0 1',
    player: 'w',
    goal: 'White to move — Checkmate in 2',
    hint: 'Trade rooks on e8 first, then capture and promote with checkmate!',
    solution: ['e1e8', 'c8e8', 'd7e8q'],
    explanation: '1. Rxe8+! Rxe8 2. dxe8=Q# clears the promotion square with a lethal back-rank mate.',
  },
];
