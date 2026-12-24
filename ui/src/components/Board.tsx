import React, { useRef, useState } from 'react';
import { BoardTheme, LegalMove, Side } from '../types';
import { fenToBoardArray } from '../chess/fen';
import { PieceSvg } from './Pieces';

interface BoardProps {
  fen: string;
  side: Side;
  flipped: boolean;
  theme: BoardTheme;
  legalMoves: LegalMove[];
  canInteract: boolean;
  inCheck: boolean;
  kingSq: number;
  lastMove: { from: number; to: number } | null;
  bestMoveArrow: { from: number; to: number } | null;
  onMove: (move: LegalMove) => void;
}

const THEME_COLORS: Record<
  BoardTheme,
  { light: string; dark: string; lastLight: string; lastDark: string; coordLight: string; coordDark: string }
> = {
  walnut: {
    light: '#ead9be',
    dark: '#b38862',
    lastLight: '#f3e57c',
    lastDark: '#cfb448',
    coordLight: '#8c623d',
    coordDark: '#f3e4cc',
  },
  emerald: {
    light: '#ebecd0',
    dark: '#739552',
    lastLight: '#f6f669',
    lastDark: '#baca2b',
    coordLight: '#5a783d',
    coordDark: '#f2f3df',
  },
  slate: {
    light: '#cbd5e1',
    dark: '#64748b',
    lastLight: '#93c5fd',
    lastDark: '#3b82f6',
    coordLight: '#475569',
    coordDark: '#e2e8f0',
  },
};

export const Board: React.FC<BoardProps> = ({
  fen,
  side,
  flipped,
  theme,
  legalMoves,
  canInteract,
  inCheck,
  kingSq,
  lastMove,
  bestMoveArrow,
  onMove,
}) => {
  const boardRef = useRef<HTMLDivElement>(null);
  const [selectedSq, setSelectedSq] = useState<number | null>(null);
  const [dragState, setDragState] = useState<{
    from: number;
    piece: string;
    x: number;
    y: number;
    moved: boolean;
  } | null>(null);
  const [pendingPromo, setPendingPromo] = useState<{
    from: number;
    to: number;
    moves: LegalMove[];
  } | null>(null);

  const pieces = fenToBoardArray(fen);
  const palette = THEME_COLORS[theme];

  const movesFromSelected =
    selectedSq !== null ? legalMoves.filter((m) => m.from === selectedSq) : [];

  const targetSqMap = new Map<number, LegalMove[]>();
  for (const m of movesFromSelected) {
    const arr = targetSqMap.get(m.to) || [];
    arr.push(m);
    targetSqMap.set(m.to, arr);
  }

  const isOwnPiece = (piece: string | null) => {
    if (!piece) return false;
    return side === 'w' ? piece === piece.toUpperCase() : piece === piece.toLowerCase();
  };

  const commitMove = (from: number, to: number) => {
    const matching = legalMoves.filter((m) => m.from === from && m.to === to);
    if (matching.length === 0) return false;
    if (matching.length === 1) {
      setSelectedSq(null);
      setPendingPromo(null);
      onMove(matching[0]);
      return true;
    }
    // Promotion choice!
    setPendingPromo({ from, to, moves: matching });
    setSelectedSq(null);
    return true;
  };

  const clientPointToSquare = (clientX: number, clientY: number): number | null => {
    const el = boardRef.current;
    if (!el) return null;
    const rect = el.getBoundingClientRect();
    const relX = clientX - rect.left;
    const relY = clientY - rect.top;
    if (relX < 0 || relY < 0 || relX >= rect.width || relY >= rect.height) return null;
    const col = Math.floor((relX / rect.width) * 8);
    const row = Math.floor((relY / rect.height) * 8);
    const file = flipped ? 7 - col : col;
    const rank = flipped ? row : 7 - row;
    return rank * 8 + file;
  };

  const handlePointerDown = (sq: number, e: React.PointerEvent) => {
    if (!canInteract || pendingPromo) return;
    if (e.button !== 0) return;

    const piece = pieces[sq];

    // If a piece is already selected and user clicks a legal destination square
    if (selectedSq !== null && selectedSq !== sq && targetSqMap.has(sq)) {
      commitMove(selectedSq, sq);
      return;
    }

    if (piece && isOwnPiece(piece)) {
      setSelectedSq(sq);
      setDragState({
        from: sq,
        piece,
        x: e.clientX,
        y: e.clientY,
        moved: false,
      });
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } else {
      setSelectedSq(null);
    }
  };

  const handlePointerMove = (e: React.PointerEvent) => {
    if (!dragState) return;
    setDragState((prev) =>
      prev
        ? {
            ...prev,
            x: e.clientX,
            y: e.clientY,
            moved:
              prev.moved ||
              Math.hypot(e.clientX - prev.x, e.clientY - prev.y) > 4,
          }
        : null
    );
  };

  const handlePointerUp = (e: React.PointerEvent) => {
    if (!dragState) return;
    const dropSq = clientPointToSquare(e.clientX, e.clientY);
    const fromSq = dragState.from;
    const didMove = dragState.moved;
    setDragState(null);

    if (dropSq !== null && dropSq !== fromSq) {
      commitMove(fromSq, dropSq);
    } else if (!didMove) {
      // Keep square selected for click-to-move
      setSelectedSq(fromSq);
    }
  };

  // Compute SVG arrow center coordinates (0..800 viewBox) in unrotated board space
  const sqToSvgCenter = (sq: number) => {
    const file = sq & 7;
    const rank = sq >> 3;
    return { x: file * 100 + 50, y: (7 - rank) * 100 + 50 };
  };

  // Fixed White-bottom square order so CSS rotate(180deg) animates flips smoothly
  const squaresOrder: number[] = [];
  for (let row = 0; row < 8; row++) {
    for (let col = 0; col < 8; col++) {
      squaresOrder.push((7 - row) * 8 + col);
    }
  }

  return (
    <div className="board-shell">
      <div
        ref={boardRef}
        className={`chess-board ${flipped ? 'flipped' : ''}`}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
      >
        {squaresOrder.map((sq) => {
          const file = sq & 7;
          const rank = sq >> 3;
          const isLight = (file + rank) % 2 === 1;
          const piece = pieces[sq];
          const isSelected = selectedSq === sq;
          const isLast = lastMove && (lastMove.from === sq || lastMove.to === sq);
          const isTarget = targetSqMap.has(sq);
          const isCheckKing = inCheck && kingSq === sq;
          const isDraggingThis = dragState?.from === sq && dragState.moved;

          const showRankCoord = flipped ? file === 7 : file === 0;
          const showFileCoord = flipped ? rank === 7 : rank === 0;

          let bg = isLight ? palette.light : palette.dark;
          if (isLast) {
            bg = isLight ? palette.lastLight : palette.lastDark;
          }

          return (
            <div
              key={sq}
              className={`square ${isSelected ? 'selected' : ''} ${
                isCheckKing ? 'in-check' : ''
              } ${canInteract && piece && isOwnPiece(piece) ? 'draggable' : ''}`}
              style={{ backgroundColor: bg }}
              onPointerDown={(e) => handlePointerDown(sq, e)}
            >
              {showRankCoord && (
                <span
                  className="coord coord-rank"
                  style={{ color: isLight ? palette.coordLight : palette.coordDark }}
                >
                  {rank + 1}
                </span>
              )}
              {showFileCoord && (
                <span
                  className="coord coord-file"
                  style={{ color: isLight ? palette.coordLight : palette.coordDark }}
                >
                  {String.fromCharCode(97 + file)}
                </span>
              )}

              {isTarget && !piece && <span className="legal-dot" />}
              {isTarget && piece && <span className="legal-ring" />}

              {piece && (
                <div className={`piece-wrap ${isDraggingThis ? 'dragging-source' : ''}`}>
                  <PieceSvg piece={piece} />
                </div>
              )}
            </div>
          );
        })}

        {/* Best Move / PV Arrow Overlay */}
        {bestMoveArrow && (() => {
          const p1 = sqToSvgCenter(bestMoveArrow.from);
          const p2 = sqToSvgCenter(bestMoveArrow.to);
          const dx = p2.x - p1.x;
          const dy = p2.y - p1.y;
          const len = Math.hypot(dx, dy);
          if (len < 1) return null;
          const ux = dx / len;
          const uy = dy / len;
          const endX = p2.x - ux * 20;
          const endY = p2.y - uy * 20;
          return (
            <svg className="board-arrow-layer" viewBox="0 0 800 800">
              <defs>
                <marker
                  id="pv-arrowhead"
                  markerWidth="4.2"
                  markerHeight="4.2"
                  refX="2.2"
                  refY="2.1"
                  orient="auto"
                >
                  <polygon points="0 0, 4.2 2.1, 0 4.2" fill="rgba(16, 185, 129, 0.88)" />
                </marker>
              </defs>
              <line
                x1={p1.x}
                y1={p1.y}
                x2={endX}
                y2={endY}
                stroke="rgba(16, 185, 129, 0.82)"
                strokeWidth="15"
                strokeLinecap="round"
                markerEnd="url(#pv-arrowhead)"
              />
            </svg>
          );
        })()}

        {/* Promotion Picker Overlay */}
        {pendingPromo && (
          <div className="promo-backdrop" onClick={() => setPendingPromo(null)}>
            <div className="promo-modal" onClick={(e) => e.stopPropagation()}>
              <div className="promo-title">Promote Pawn</div>
              <div className="promo-choices">
                {(['q', 'r', 'b', 'n'] as const).map((pt) => {
                  const mv = pendingPromo.moves.find((m) => m.promo === pt);
                  if (!mv) return null;
                  const pieceChar = side === 'w' ? pt.toUpperCase() : pt;
                  return (
                    <button
                      key={pt}
                      className="promo-btn"
                      onClick={() => {
                        setPendingPromo(null);
                        onMove(mv);
                      }}
                    >
                      <PieceSvg piece={pieceChar} />
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Floating dragged piece */}
      {dragState && dragState.moved && (
        <div
          className="drag-ghost"
          style={{
            left: dragState.x,
            top: dragState.y,
          }}
        >
          <PieceSvg piece={dragState.piece} />
        </div>
      )}
    </div>
  );
};
