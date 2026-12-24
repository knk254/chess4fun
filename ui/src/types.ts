export type Side = 'w' | 'b';

export type GameState =
  | 'playing'
  | 'checkmate_white'
  | 'checkmate_black'
  | 'stalemate'
  | 'draw_50'
  | 'draw_repetition'
  | 'draw_insufficient';

export interface LegalMove {
  uci: string;
  san: string;
  from: number; // 0..63 (a1 = 0, h8 = 63)
  to: number;
  capture: boolean;
  promo: 'q' | 'r' | 'b' | 'n' | null;
  castle: boolean;
  ep: boolean;
}

export interface EngineStatus {
  fen: string;
  side: Side;
  inCheck: boolean;
  kingSq: number;
  gameState: GameState;
  evalWhite: number; // centipawns from White's perspective
  halfmove: number;
  fullmove: number;
  hash: string;
  legalMoves: LegalMove[];
}

export interface SearchInfo {
  searchId: number;
  depth: number;
  seldepth: number;
  scoreType: 'cp' | 'mate';
  scoreValue: number; // raw UCI score (side-to-move POV)
  nodes: number;
  nps: number;
  hashfull: number;
  time: number;
  pv: string[];
}

export interface MoveRecord {
  uci: string;
  san: string;
  from: number;
  to: number;
  fenAfter: string;
  capture: boolean;
  castle: boolean;
  check: boolean;
}

export type PlayMode = 'white' | 'black' | 'analysis' | 'evse';
export type BoardTheme = 'walnut' | 'slate' | 'emerald';

export interface PerftResult {
  depth: number;
  nodes: number;
  timeMs: number;
  nps: number;
  breakdown: { move: string; nodes: number }[];
}
