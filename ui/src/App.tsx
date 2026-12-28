import React, { useCallback, useEffect, useRef, useState } from 'react';
import { EngineStatus, GameState, LegalMove, MoveRecord, Side } from './types';
import { parseUciSquares, STARTPOS_FEN } from './chess/fen';
import { playMoveSound } from './chess/sound';
import { LESSONS, Lesson } from './chess/lessons';
import { TACTICS, TacticTheme } from './chess/tactics';
import { Board } from './components/Board';

const MIN_ELO = 500;
const MAX_ELO = 3000;
const MIN_ENGINE_DELAY_MS = 450;

type Tab = 'home' | 'play' | 'lessons' | 'tactics';
type GameMode = 'engine' | 'two-player';
type ColorChoice = 'w' | 'random' | 'b';
type DrillFeedback = { kind: 'idle' | 'wrong' | 'good' | 'solved'; text: string };

function eloLabel(elo: number): string {
  if (elo >= MAX_ELO) return 'Maximum strength';
  if (elo < 800) return 'Beginner';
  if (elo < 1200) return 'Casual';
  if (elo < 1600) return 'Intermediate';
  if (elo < 2000) return 'Club player';
  if (elo < 2400) return 'Expert';
  return 'Master';
}

function resultFor(
  state: GameState,
  player: Side,
  isTwoPlayer: boolean
): { title: string; sub: string } | null {
  switch (state) {
    case 'checkmate_white':
      return {
        title: isTwoPlayer ? 'White wins!' : player === 'w' ? 'You won!' : 'You lost',
        sub: 'Checkmate · White wins',
      };
    case 'checkmate_black':
      return {
        title: isTwoPlayer ? 'Black wins!' : player === 'b' ? 'You won!' : 'You lost',
        sub: 'Checkmate · Black wins',
      };
    case 'stalemate':
      return { title: 'Draw', sub: 'Stalemate' };
    case 'draw_50':
      return { title: 'Draw', sub: '50-move rule' };
    case 'draw_repetition':
      return { title: 'Draw', sub: 'Threefold repetition' };
    case 'draw_insufficient':
      return { title: 'Draw', sub: 'Insufficient material' };
    default:
      return null;
  }
}

function loadSet(key: string): string[] {
  try {
    const raw = localStorage.getItem(key);
    const parsed = raw ? JSON.parse(raw) : [];
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

const sideAfter = (plies: number): Side => (plies % 2 === 0 ? 'w' : 'b');

export const App: React.FC = () => {
  const [tab, setTab] = useState<Tab>('home');

  // ---------- Play tab state ----------
  const [gameMode, setGameMode] = useState<GameMode>('engine');
  const [autoFlip2P, setAutoFlip2P] = useState(false);
  const [history, setHistory] = useState<MoveRecord[]>([]);
  const [status, setStatus] = useState<EngineStatus | null>(null);
  const [player, setPlayer] = useState<Side>('w');
  const [colorChoice, setColorChoice] = useState<ColorChoice>('w');
  const [elo, setElo] = useState<number>(() => {
    const saved = Number(localStorage.getItem('c4f-elo'));
    return saved >= MIN_ELO && saved <= MAX_ELO ? saved : 1200;
  });
  const [flipped, setFlipped] = useState(false);
  const [thinking, setThinking] = useState(false);
  const [resignedSide, setResignedSide] = useState<Side | null>(null);
  const [connected, setConnected] = useState(false);
  const [isFullscreen, setIsFullscreen] = useState<boolean>(!!document.fullscreenElement);

  // ---------- Lessons & Tactics state ----------
  const [levelFilter, setLevelFilter] = useState<Lesson['level'] | 'All'>('All');
  const [lessonId, setLessonId] = useState<string>(LESSONS[0].id);
  const [stepIdx, setStepIdx] = useState(0);
  const [completedLessons, setCompletedLessons] = useState<string[]>(() =>
    loadSet('c4f-lessons-done')
  );

  const [themeFilter, setThemeFilter] = useState<TacticTheme | 'All'>('All');
  const [tacticId, setTacticId] = useState<string>(TACTICS[0].id);
  const [solvedTactics, setSolvedTactics] = useState<string[]>(() =>
    loadSet('c4f-tactics-done')
  );

  // Active drill board state (shared cleanly by Lessons & Tactics)
  const [drillStatus, setDrillStatus] = useState<EngineStatus | null>(null);
  const [drillMoves, setDrillMoves] = useState<string[]>([]);
  const [drillLastMove, setDrillLastMove] = useState<{ from: number; to: number } | null>(null);
  const [drillBusy, setDrillBusy] = useState(false);
  const [showHint, setShowHint] = useState(false);
  const [feedback, setFeedback] = useState<DrillFeedback>({ kind: 'idle', text: '' });

  // Refs for SSE callbacks
  const historyRef = useRef<MoveRecord[]>([]);
  const statusRef = useRef<EngineStatus | null>(null);
  const playerRef = useRef<Side>('w');
  const eloRef = useRef<number>(elo);
  const gameModeRef = useRef<GameMode>(gameMode);
  const autoFlipRef = useRef<boolean>(autoFlip2P);
  const tokenCounter = useRef(0);
  const activeToken = useRef(0);
  const searchStart = useRef(0);
  const flipTimerRef = useRef<number | null>(null);
  const moveListRef = useRef<HTMLDivElement>(null);

  const clearFlipTimer = useCallback(() => {
    if (flipTimerRef.current !== null) {
      window.clearTimeout(flipTimerRef.current);
      flipTimerRef.current = null;
    }
  }, []);

  historyRef.current = history;
  statusRef.current = status;
  playerRef.current = player;
  eloRef.current = elo;
  gameModeRef.current = gameMode;
  autoFlipRef.current = autoFlip2P;

  useEffect(() => {
    localStorage.setItem('c4f-elo', String(elo));
  }, [elo]);

  useEffect(() => {
    localStorage.setItem('c4f-lessons-done', JSON.stringify(completedLessons));
  }, [completedLessons]);

  useEffect(() => {
    localStorage.setItem('c4f-tactics-done', JSON.stringify(solvedTactics));
  }, [solvedTactics]);

  useEffect(() => {
    moveListRef.current?.scrollTo({ top: moveListRef.current.scrollHeight });
  }, [history.length]);

  // ---------- Server helpers ----------
  const fetchStatus = useCallback(async (fen: string, moves: string[]) => {
    const res = await fetch('/api/status', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ fen, moves }),
    });
    if (!res.ok) throw new Error('Engine query failed');
    return (await res.json()) as EngineStatus;
  }, []);

  const queryPlayPosition = useCallback(
    async (moves: string[]) => {
      const data = await fetchStatus(STARTPOS_FEN, moves);
      setStatus(data);
      statusRef.current = data;
      return data;
    },
    [fetchStatus]
  );

  const stopEngine = useCallback(async () => {
    activeToken.current = 0;
    setThinking(false);
    await fetch('/api/stop', { method: 'POST' }).catch(() => {});
  }, []);

  const startEngine = useCallback(async (moves: string[]) => {
    const token = ++tokenCounter.current;
    activeToken.current = token;
    searchStart.current = performance.now();
    setThinking(true);
    await fetch('/api/go', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        fen: STARTPOS_FEN,
        moves,
        elo: eloRef.current,
        movetime: 1500,
        token,
      }),
    }).catch(() => setThinking(false));
  }, []);

  const applyPlayMove = useCallback(
    async (mv: LegalMove, prevHistory: MoveRecord[]) => {
      const moves = [...prevHistory.map((h) => h.uci), mv.uci];
      const next = await queryPlayPosition(moves);
      const record: MoveRecord = {
        uci: mv.uci,
        san: mv.san,
        from: mv.from,
        to: mv.to,
      };
      const nextHistory = [...prevHistory, record];
      setHistory(nextHistory);
      historyRef.current = nextHistory;

      playMoveSound({
        capture: mv.capture,
        castle: mv.castle,
        check: next.inCheck,
        gameOver: next.gameState !== 'playing',
      });

      if (next.gameState !== 'playing') {
        setThinking(false);
        return;
      }
      if (gameModeRef.current === 'two-player') {
        if (autoFlipRef.current) {
          clearFlipTimer();
          flipTimerRef.current = window.setTimeout(() => {
            setFlipped(next.side === 'b');
            flipTimerRef.current = null;
          }, 340);
        }
        return;
      }
      if (next.side !== playerRef.current) {
        await startEngine(moves);
      }
    },
    [queryPlayPosition, startEngine]
  );

  // ---------- SSE stream ----------
  useEffect(() => {
    const es = new EventSource('/api/events');
    es.addEventListener('ready', () => setConnected(true));
    es.onerror = () => setConnected(false);

    es.addEventListener('bestmove', (ev) => {
      const data: { bestmove: string; token: number } = JSON.parse((ev as MessageEvent).data);
      if (data.token !== activeToken.current || !data.bestmove || data.bestmove === '0000') return;

      const wait = Math.max(0, MIN_ENGINE_DELAY_MS - (performance.now() - searchStart.current));
      setTimeout(() => {
        if (data.token !== activeToken.current) return;
        activeToken.current = 0;
        setThinking(false);
        const mv = statusRef.current?.legalMoves.find((m) => m.uci === data.bestmove);
        if (mv) applyPlayMove(mv, historyRef.current).catch(console.error);
      }, wait);
    });

    return () => es.close();
  }, [applyPlayMove]);

  // Initial load
  useEffect(() => {
    (async () => {
      await fetch('/api/options', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ threads: 2, hash: 64 }),
      }).catch(() => {});
      await queryPlayPosition([]).catch(console.error);
    })();
  }, [queryPlayPosition]);

  // ---------- Active Lesson / Tactic ----------
  const filteredLessons =
    levelFilter === 'All' ? LESSONS : LESSONS.filter((l) => l.level === levelFilter);
  const activeLesson = LESSONS.find((l) => l.id === lessonId) ?? LESSONS[0];
  const activeStep = activeLesson.steps[stepIdx] ?? activeLesson.steps[0];
  const filteredTactics =
    themeFilter === 'All' ? TACTICS : TACTICS.filter((t) => t.theme === themeFilter);
  const activeTactic = TACTICS.find((t) => t.id === tacticId) ?? TACTICS[0];

  const loadDrill = useCallback(
    async (fen: string) => {
      setDrillBusy(false);
      setDrillMoves([]);
      setDrillLastMove(null);
      setShowHint(false);
      setFeedback({ kind: 'idle', text: '' });
      const st = await fetchStatus(fen, []);
      setDrillStatus(st);
    },
    [fetchStatus]
  );

  // Sync drill position whenever switching tab / lesson / step / tactic
  useEffect(() => {
    if (tab === 'lessons') {
      stopEngine().then(() => loadDrill(activeStep.fen)).catch(console.error);
    } else if (tab === 'tactics') {
      stopEngine().then(() => loadDrill(activeTactic.fen)).catch(console.error);
    }
  }, [tab, activeStep.fen, activeTactic.fen, loadDrill, stopEngine]);

  const handleDrillMove = async (mv: LegalMove) => {
    if (drillBusy || feedback.kind === 'solved') return;
    const isLesson = tab === 'lessons';
    const solution = isLesson ? activeStep.solution : activeTactic.solution;
    const fen = isLesson ? activeStep.fen : activeTactic.fen;
    const expectedUci = solution[drillMoves.length];

    if (mv.uci !== expectedUci) {
      setFeedback({
        kind: 'wrong',
        text: 'Not quite — try a stronger move or click Hint.',
      });
      return;
    }

    const nextMoves = [...drillMoves, mv.uci];
    const nextSt = await fetchStatus(fen, nextMoves);
    setDrillMoves(nextMoves);
    setDrillStatus(nextSt);
    setDrillLastMove({ from: mv.from, to: mv.to });
    setShowHint(false);

    playMoveSound({
      capture: mv.capture,
      castle: mv.castle,
      check: nextSt.inCheck,
      gameOver: nextMoves.length >= solution.length,
    });

    if (nextMoves.length >= solution.length) {
      const doneText = isLesson ? activeStep.successText : activeTactic.explanation;
      setFeedback({ kind: 'solved', text: doneText });

      if (isLesson && stepIdx === activeLesson.steps.length - 1) {
        setCompletedLessons((prev) =>
          prev.includes(activeLesson.id) ? prev : [...prev, activeLesson.id]
        );
      }
      if (!isLesson) {
        setSolvedTactics((prev) =>
          prev.includes(activeTactic.id) ? prev : [...prev, activeTactic.id]
        );
      }
      return;
    }

    // Auto-play the opponent's reply in multi-move lessons / tactics
    setDrillBusy(true);
    setFeedback({ kind: 'good', text: 'Good move! Keep going…' });
    const replyUci = solution[nextMoves.length];
    setTimeout(async () => {
      const afterReplyMoves = [...nextMoves, replyUci];
      const replySt = await fetchStatus(fen, afterReplyMoves);
      const replySq = parseUciSquares(replyUci);
      setDrillMoves(afterReplyMoves);
      setDrillStatus(replySt);
      if (replySq) setDrillLastMove(replySq);
      setDrillBusy(false);
      playMoveSound({ check: replySt.inCheck });
    }, 450);
  };

  // ---------- Play actions ----------
  const newGame = useCallback(
    async (choice: ColorChoice = colorChoice, mode: GameMode = gameMode) => {
      clearFlipTimer();
      await stopEngine();
      await fetch('/api/newgame', { method: 'POST' }).catch(() => {});
      setResignedSide(null);
      setHistory([]);
      historyRef.current = [];
      await queryPlayPosition([]);

      if (mode === 'two-player') {
        setFlipped(false);
        return;
      }

      const side: Side = choice === 'random' ? (Math.random() < 0.5 ? 'w' : 'b') : choice;
      setPlayer(side);
      playerRef.current = side;
      setFlipped(side === 'b');
      if (side === 'b') await startEngine([]);
    },
    [colorChoice, gameMode, queryPlayPosition, startEngine, stopEngine]
  );

  const switchGameMode = async (nextMode: GameMode) => {
    if (nextMode === gameMode) return;
    setGameMode(nextMode);
    gameModeRef.current = nextMode;
    await newGame(colorChoice, nextMode);
  };

  const handlePlayMove = async (mv: LegalMove) => {
    if (thinking || resignedSide !== null) return;
    await applyPlayMove(mv, history);
  };

  const undo = async () => {
    if (history.length === 0) return;
    clearFlipTimer();
    await stopEngine();
    let next = history.slice(0, -1);
    if (gameMode === 'engine' && next.length > 0 && sideAfter(next.length) !== player) {
      next = next.slice(0, -1);
    }
    setHistory(next);
    historyRef.current = next;
    setResignedSide(null);
    const st = await queryPlayPosition(next.map((h) => h.uci));
    if (gameMode === 'two-player') {
      if (autoFlip2P) setFlipped(st.side === 'b');
      return;
    }
    if (st.gameState === 'playing' && st.side !== player) await startEngine(next.map((h) => h.uci));
  };

  const flipBoard = async () => {
    // In vs-Engine mode before any moves, Flip swaps which side you play (White <-> Black)
    if (gameMode === 'engine' && history.length === 0) {
      const nextSide: Side = player === 'w' ? 'b' : 'w';
      setColorChoice(nextSide);
      await newGame(nextSide, 'engine');
      return;
    }
    setFlipped((f) => !f);
  };

  const resign = async () => {
    await stopEngine();
    setResignedSide(gameMode === 'two-player' ? (status?.side ?? 'w') : player);
  };

  // ---------- Fullscreen ----------
  const toggleFullscreen = useCallback(() => {
    if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
    else document.documentElement.requestFullscreen().catch(() => {});
  }, []);

  useEffect(() => {
    const onChange = () => setIsFullscreen(!!document.fullscreenElement);
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement)?.tagName;
      if (tag === 'INPUT' || tag === 'TEXTAREA') return;
      if (e.key === 'f' || e.key === 'F') toggleFullscreen();
    };
    document.addEventListener('fullscreenchange', onChange);
    window.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('fullscreenchange', onChange);
      window.removeEventListener('keydown', onKey);
    };
  }, [toggleFullscreen]);

  // ---------- Play view derived ----------
  const isTwoPlayer = gameMode === 'two-player';
  const gameState = status?.gameState ?? 'playing';
  const result =
    resignedSide !== null
      ? {
          title: isTwoPlayer
            ? `${resignedSide === 'w' ? 'White' : 'Black'} resigned`
            : 'You resigned',
          sub: `${resignedSide === 'w' ? 'Black' : 'White'} wins`,
        }
      : resultFor(gameState, player, isTwoPlayer);
  const gameOver = result !== null;
  const canMovePlay =
    !!status && !gameOver && !thinking && (isTwoPlayer || status.side === player);
  const lastRec = history[history.length - 1];
  const playLastMove = lastRec ? { from: lastRec.from, to: lastRec.to } : null;

  const topColor: Side = flipped ? 'w' : 'b';
  const bottomColor: Side = flipped ? 'b' : 'w';
  const engineName = `Chess4Fun · ${elo >= MAX_ELO ? 'Max' : elo}`;
  const nameFor = (c: Side) =>
    isTwoPlayer ? (c === 'w' ? 'White' : 'Black') : c === player ? 'You' : engineName;
  const isThinkingFor = (c: Side) => !isTwoPlayer && c !== player && thinking;

  const movePairs: { n: number; w?: string; b?: string }[] = [];
  for (let i = 0; i < history.length; i += 2) {
    movePairs.push({ n: i / 2 + 1, w: history[i]?.san, b: history[i + 1]?.san });
  }

  // ---------- Drill view derived ----------
  const drillPlayer: Side = tab === 'lessons' ? activeStep.player : activeTactic.player;
  const drillSolution = tab === 'lessons' ? activeStep.solution : activeTactic.solution;
  const hintArrow =
    showHint && feedback.kind !== 'solved' && drillMoves.length < drillSolution.length
      ? parseUciSquares(drillSolution[drillMoves.length])
      : null;

  const canMoveDrill =
    !!drillStatus &&
    !drillBusy &&
    feedback.kind !== 'solved' &&
    drillStatus.side === drillPlayer;

  const goNextLessonStep = () => {
    if (stepIdx + 1 < activeLesson.steps.length) {
      setStepIdx(stepIdx + 1);
    } else {
      const list = filteredLessons.length ? filteredLessons : LESSONS;
      const idx = list.findIndex((l) => l.id === activeLesson.id);
      const next = list[(idx + 1) % list.length];
      setLessonId(next.id);
      setStepIdx(0);
    }
  };

  const goNextTactic = () => {
    const list = filteredTactics.length ? filteredTactics : TACTICS;
    const idx = list.findIndex((t) => t.id === activeTactic.id);
    const next = list[(idx + 1) % list.length];
    setTacticId(next.id);
  };

  const PlayerBar = ({ color }: { color: Side }) => (
    <div className="player-bar">
      <span className={`swatch ${color === 'w' ? 'white' : 'black'}`} />
      <span className="player-name">{nameFor(color)}</span>
      {isThinkingFor(color) && (
        <span className="thinking">
          <i />
          <i />
          <i />
        </span>
      )}
      {!gameOver && status?.side === color && !isThinkingFor(color) && (
        <span className="to-move">{status?.inCheck ? 'In check' : 'To move'}</span>
      )}
    </div>
  );

  const launchEngineGame = async () => {
    setGameMode('engine');
    gameModeRef.current = 'engine';
    setTab('play');
    await newGame(colorChoice, 'engine');
  };

  const launchTwoPlayerGame = async () => {
    setGameMode('two-player');
    gameModeRef.current = 'two-player';
    setTab('play');
    await newGame(colorChoice, 'two-player');
  };

  return (
    <div className={`app ${isFullscreen ? 'fs' : ''}`}>
      <header className="bar">
        <button className="brand brand-btn" onClick={() => setTab('home')} title="Home">
          <span className="logo">♞</span> Chess4Fun
        </button>

        <nav className="tabs">
          {(
            [
              ['home', 'Home'],
              ['play', 'Play'],
              ['lessons', 'Lessons'],
              ['tactics', 'Tactics'],
            ] as [Tab, string][]
          ).map(([id, label]) => (
            <button
              key={id}
              className={tab === id ? 'active' : ''}
              onClick={() => setTab(id)}
            >
              {label}
            </button>
          ))}
        </nav>

        <div className="bar-right">
          <span
            className={`dot ${connected ? 'on' : 'off'}`}
            title={connected ? 'Engine connected' : 'Connecting…'}
          />
          <button className="icon" onClick={toggleFullscreen} title="Fullscreen (F)">
            {isFullscreen ? (
              <svg viewBox="0 0 24 24">
                <path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24">
                <path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />
              </svg>
            )}
          </button>
        </div>
      </header>

      {tab === 'home' ? (
        <main className="home">
          <section className="home-hero">
            <div className="hero-copy">
              <div className="hero-badge">Offline Desktop Chess</div>
              <h1>Play, learn, and sharpen your chess.</h1>
              <p>
                Challenge the built-in Rust engine from beginner to master strength, play a
                friend on one board, or work through interactive lessons and tactics.
              </p>
            </div>

            <div className="hero-start-card">
              <div className="card-label">Quick match vs Engine</div>
              <div className="elo-row">
                <span className="elo-value">{elo >= MAX_ELO ? 'Max' : elo}</span>
                <span className="elo-desc">{eloLabel(elo)}</span>
              </div>
              <input
                type="range"
                min={MIN_ELO}
                max={MAX_ELO}
                step={50}
                value={elo}
                onChange={(e) => setElo(Number(e.target.value))}
              />
              <div className="range-ends">
                <span>500</span>
                <span>Max</span>
              </div>

              <div className="segmented">
                {(
                  [
                    ['w', 'White'],
                    ['random', 'Random'],
                    ['b', 'Black'],
                  ] as [ColorChoice, string][]
                ).map(([val, label]) => (
                  <button
                    key={val}
                    className={colorChoice === val ? 'active' : ''}
                    onClick={() => setColorChoice(val)}
                  >
                    {label}
                  </button>
                ))}
              </div>

              <button className="btn primary full hero-cta" onClick={launchEngineGame}>
                Start Playing
              </button>
            </div>
          </section>

          <section className="home-grid">
            <button className="home-card" onClick={launchTwoPlayerGame}>
              <div className="home-card-top">
                <span className="home-icon">⚔</span>
                <span className="home-pill">Local</span>
              </div>
              <h3>2 Players</h3>
              <p>Pass-and-play on the same screen with smooth board rotation each turn.</p>
              <span className="home-link">Start 2-player game →</span>
            </button>

            <button className="home-card" onClick={() => setTab('lessons')}>
              <div className="home-card-top">
                <span className="home-icon">♟</span>
                <span className="home-pill">
                  {completedLessons.length} / {LESSONS.length} done
                </span>
              </div>
              <h3>Interactive Lessons</h3>
              <p>20 guided lessons covering openings, forks, pins, sacrifices, and endgames.</p>
              <div className="home-bar">
                <div
                  style={{ width: `${(completedLessons.length / LESSONS.length) * 100}%` }}
                />
              </div>
              <span className="home-link">Continue learning →</span>
            </button>

            <button className="home-card" onClick={() => setTab('tactics')}>
              <div className="home-card-top">
                <span className="home-icon">★</span>
                <span className="home-pill">
                  {solvedTactics.length} / {TACTICS.length} solved
                </span>
              </div>
              <h3>Tactics Trainer</h3>
              <p>Spot checkmates, forks, skewers, and classic sacrifices with instant hints.</p>
              <div className="home-bar">
                <div
                  style={{ width: `${(solvedTactics.length / TACTICS.length) * 100}%` }}
                />
              </div>
              <span className="home-link">Solve puzzles →</span>
            </button>
          </section>
        </main>
      ) : (
      <main className="layout">
        <section className="board-area">
          {tab === 'play' ? (
            <>
              <PlayerBar color={topColor} />
              <div className="board-wrap">
                <Board
                  fen={status?.fen ?? STARTPOS_FEN}
                  side={status?.side ?? 'w'}
                  flipped={flipped}
                  legalMoves={canMovePlay ? status?.legalMoves ?? [] : []}
                  canInteract={canMovePlay}
                  inCheck={status?.inCheck ?? false}
                  kingSq={status?.kingSq ?? -1}
                  lastMove={playLastMove}
                  bestMoveArrow={null}
                  onMove={handlePlayMove}
                />
                {gameOver && (
                  <div className="result-overlay">
                    <div className="result-card">
                      <h2>{result!.title}</h2>
                      <p>{result!.sub}</p>
                      <button className="btn primary" onClick={() => newGame()}>
                        Play again
                      </button>
                    </div>
                  </div>
                )}
              </div>
              <PlayerBar color={bottomColor} />
            </>
          ) : (
            <>
              <div className="player-bar">
                <span className={`swatch ${drillPlayer === 'w' ? 'white' : 'black'}`} />
                <span className="player-name">
                  {tab === 'lessons' ? activeLesson.title : activeTactic.title}
                </span>
                <span className="to-move">
                  {tab === 'lessons'
                    ? `Step ${stepIdx + 1} / ${activeLesson.steps.length}`
                    : `${activeTactic.theme} · ${activeTactic.rating}`}
                </span>
              </div>
              <div className="board-wrap">
                <Board
                  fen={drillStatus?.fen ?? (tab === 'lessons' ? activeStep.fen : activeTactic.fen)}
                  side={drillStatus?.side ?? drillPlayer}
                  flipped={drillPlayer === 'b'}
                  legalMoves={canMoveDrill ? drillStatus?.legalMoves ?? [] : []}
                  canInteract={canMoveDrill}
                  inCheck={drillStatus?.inCheck ?? false}
                  kingSq={drillStatus?.kingSq ?? -1}
                  lastMove={drillLastMove}
                  bestMoveArrow={hintArrow}
                  onMove={handleDrillMove}
                />
              </div>
              <div className="player-bar">
                <span className="drill-turn">
                  {drillPlayer === 'w' ? 'White to move' : 'Black to move'}
                </span>
              </div>
            </>
          )}
        </section>

        {/* ---------- Right Sidebar ---------- */}
        {tab === 'play' && (
          <aside className="side">
            <div className="card">
              <div className="card-label">Mode</div>
              <div className="segmented two">
                <button
                  className={gameMode === 'engine' ? 'active' : ''}
                  onClick={() => switchGameMode('engine')}
                >
                  vs Engine
                </button>
                <button
                  className={gameMode === 'two-player' ? 'active' : ''}
                  onClick={() => switchGameMode('two-player')}
                >
                  2 Players
                </button>
              </div>
            </div>

            {gameMode === 'engine' ? (
              <>
                <div className="card">
                  <div className="card-label">Opponent strength</div>
                  <div className="elo-row">
                    <span className="elo-value">{elo >= MAX_ELO ? 'Max' : elo}</span>
                    <span className="elo-desc">{eloLabel(elo)}</span>
                  </div>
                  <input
                    type="range"
                    min={MIN_ELO}
                    max={MAX_ELO}
                    step={50}
                    value={elo}
                    onChange={(e) => setElo(Number(e.target.value))}
                  />
                  <div className="range-ends">
                    <span>500</span>
                    <span>Max</span>
                  </div>
                </div>

                <div className="card">
                  <div className="card-label">Play as</div>
                  <div className="segmented">
                    {(
                      [
                        ['w', 'White'],
                        ['random', 'Random'],
                        ['b', 'Black'],
                      ] as [ColorChoice, string][]
                    ).map(([val, label]) => (
                      <button
                        key={val}
                        className={colorChoice === val ? 'active' : ''}
                        onClick={() => setColorChoice(val)}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                  <button className="btn primary full" onClick={() => newGame()}>
                    New game
                  </button>
                </div>
              </>
            ) : (
              <div className="card">
                <label className="toggle-row">
                  <span>Auto-flip board each turn</span>
                  <input
                    type="checkbox"
                    checked={autoFlip2P}
                    onChange={(e) => {
                      const on = e.target.checked;
                      setAutoFlip2P(on);
                      if (on && status) setFlipped(status.side === 'b');
                    }}
                  />
                </label>
                <button className="btn primary full" onClick={() => newGame(colorChoice, 'two-player')}>
                  New 2-player game
                </button>
              </div>
            )}

            <div className="card moves-card">
              <div className="moves" ref={moveListRef}>
                {movePairs.length === 0 ? (
                  <div className="moves-empty">
                    {isTwoPlayer
                      ? 'White to move — 2-player game.'
                      : player === 'w'
                      ? 'Your move — you play White.'
                      : 'You play Black.'}
                  </div>
                ) : (
                  movePairs.map((p) => (
                    <div className="move-row" key={p.n}>
                      <span className="n">{p.n}.</span>
                      <span>{p.w}</span>
                      <span>{p.b ?? ''}</span>
                    </div>
                  ))
                )}
              </div>
              <div className="actions">
                <button className="btn" onClick={undo} disabled={history.length === 0}>
                  Undo
                </button>
                <button className="btn" onClick={flipBoard}>
                  Flip
                </button>
                <button className="btn" onClick={resign} disabled={gameOver || history.length === 0}>
                  Resign
                </button>
              </div>
            </div>
          </aside>
        )}

        {tab === 'lessons' && (
          <aside className="side">
            <div className="card">
              <div className="card-head">
                <span className="card-label">{activeLesson.level} Lesson</span>
                <span className="progress-pill">
                  {completedLessons.length}/{LESSONS.length} done
                </span>
              </div>
              <p className="lesson-summary">{activeLesson.summary}</p>
              <div className="prompt-box">{activeStep.prompt}</div>

              {showHint && feedback.kind !== 'solved' && (
                <div className="feedback hint">{activeStep.hint}</div>
              )}

              {feedback.kind !== 'idle' && (
                <div className={`feedback ${feedback.kind}`}>{feedback.text}</div>
              )}

              <div className="drill-actions">
                {feedback.kind === 'solved' ? (
                  <button className="btn primary full" onClick={goNextLessonStep}>
                    {stepIdx + 1 < activeLesson.steps.length ? 'Next step →' : 'Next lesson →'}
                  </button>
                ) : (
                  <>
                    <button className="btn" onClick={() => setShowHint(true)}>
                      Hint
                    </button>
                    <button className="btn" onClick={() => loadDrill(activeStep.fen)}>
                      Reset
                    </button>
                  </>
                )}
              </div>
            </div>

            <div className="card list-card">
              <div className="card-head">
                <span className="card-label">Lessons ({filteredLessons.length})</span>
              </div>
              <div className="filter-row">
                {(['All', 'Beginner', 'Intermediate', 'Club'] as const).map((lv) => (
                  <button
                    key={lv}
                    className={`chip ${levelFilter === lv ? 'active' : ''}`}
                    onClick={() => {
                      setLevelFilter(lv);
                      const first =
                        lv === 'All' ? LESSONS[0] : LESSONS.find((l) => l.level === lv);
                      if (first) {
                        setLessonId(first.id);
                        setStepIdx(0);
                      }
                    }}
                  >
                    {lv}
                  </button>
                ))}
              </div>
              <div className="item-list">
                {filteredLessons.map((l) => {
                  const done = completedLessons.includes(l.id);
                  return (
                    <button
                      key={l.id}
                      className={`list-item ${l.id === activeLesson.id ? 'active' : ''}`}
                      onClick={() => {
                        setLessonId(l.id);
                        setStepIdx(0);
                      }}
                    >
                      <span className="item-title">{l.title}</span>
                      <span className={`item-meta ${done ? 'done' : ''}`}>
                        {done ? '✓' : l.level}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          </aside>
        )}

        {tab === 'tactics' && (
          <aside className="side">
            <div className="card">
              <div className="card-head">
                <span className="card-label">Tactics Trainer</span>
                <span className="progress-pill">
                  {solvedTactics.length}/{TACTICS.length} solved
                </span>
              </div>

              <div className="filter-row">
                {(['All', 'Checkmate', 'Fork', 'Pin & Skewer', 'Sacrifice'] as const).map(
                  (th) => (
                    <button
                      key={th}
                      className={`chip ${themeFilter === th ? 'active' : ''}`}
                      onClick={() => {
                        setThemeFilter(th);
                        const first =
                          th === 'All' ? TACTICS[0] : TACTICS.find((t) => t.theme === th);
                        if (first) setTacticId(first.id);
                      }}
                    >
                      {th}
                    </button>
                  )
                )}
              </div>

              <div className="prompt-box">{activeTactic.goal}</div>

              {showHint && feedback.kind !== 'solved' && (
                <div className="feedback hint">{activeTactic.hint}</div>
              )}

              {feedback.kind !== 'idle' && (
                <div className={`feedback ${feedback.kind}`}>{feedback.text}</div>
              )}

              <div className="drill-actions">
                {feedback.kind === 'solved' ? (
                  <button className="btn primary full" onClick={goNextTactic}>
                    Next puzzle →
                  </button>
                ) : (
                  <>
                    <button className="btn" onClick={() => setShowHint(true)}>
                      Hint
                    </button>
                    <button className="btn" onClick={() => loadDrill(activeTactic.fen)}>
                      Retry
                    </button>
                  </>
                )}
              </div>
            </div>

            <div className="card list-card">
              <div className="card-label">Puzzles ({filteredTactics.length})</div>
              <div className="item-list">
                {filteredTactics.map((t) => {
                  const done = solvedTactics.includes(t.id);
                  return (
                    <button
                      key={t.id}
                      className={`list-item ${t.id === activeTactic.id ? 'active' : ''}`}
                      onClick={() => setTacticId(t.id)}
                    >
                      <span className="item-title">{t.title}</span>
                      <span className={`item-meta ${done ? 'done' : ''}`}>
                        {done ? '✓' : t.rating}
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          </aside>
        )}
      </main>
      )}
    </div>
  );
};
