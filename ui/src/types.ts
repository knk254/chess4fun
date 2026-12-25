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
  legalMoves: LegalMove[];
}

export interface MoveRecord {
  uci: string;
  san: string;
  from: number;
  to: number;
}
