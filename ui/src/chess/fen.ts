export const STARTPOS_FEN =
  'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1';

/**
 * Parses FEN piece placement into a 64-element array indexed a1=0 .. h8=63.
 */
export function fenToBoardArray(fen: string): (string | null)[] {
  const squares: (string | null)[] = new Array(64).fill(null);
  const placement = fen.split(' ')[0] || '';
  const ranks = placement.split('/');
  if (ranks.length !== 8) return squares;

  for (let rIdx = 0; rIdx < 8; rIdx++) {
    const rank = 7 - rIdx;
    let file = 0;
    for (const ch of ranks[rIdx]) {
      const digit = Number(ch);
      if (!Number.isNaN(digit) && digit >= 1 && digit <= 8) {
        file += digit;
      } else if (file < 8) {
        squares[rank * 8 + file] = ch;
        file++;
      }
    }
  }
  return squares;
}

export function sqToAlgebraic(sq: number): string {
  const file = String.fromCharCode(97 + (sq & 7));
  const rank = String((sq >> 3) + 1);
  return file + rank;
}

export function algebraicToSq(s: string): number {
  if (s.length < 2) return -1;
  const f = s.charCodeAt(0) - 97;
  const r = s.charCodeAt(1) - 49;
  if (f < 0 || f > 7 || r < 0 || r > 7) return -1;
  return r * 8 + f;
}

export function parseUciSquares(uci: string): { from: number; to: number } | null {
  if (!uci || uci.length < 4) return null;
  const from = algebraicToSq(uci.slice(0, 2));
  const to = algebraicToSq(uci.slice(2, 4));
  if (from < 0 || to < 0) return null;
  return { from, to };
}

export function formatNumber(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 10_000) return `${(n / 1_000).toFixed(1)}k`;
  return n.toLocaleString();
}
