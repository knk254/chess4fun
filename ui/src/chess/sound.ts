let audioCtx: AudioContext | null = null;

function getCtx(): AudioContext | null {
  if (typeof window === 'undefined') return null;
  if (!audioCtx) {
    const Ctor =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext })
        .webkitAudioContext;
    if (Ctor) audioCtx = new Ctor();
  }
  if (audioCtx && audioCtx.state === 'suspended') {
    audioCtx.resume().catch(() => {});
  }
  return audioCtx;
}

function playTone(
  freq: number,
  duration: number,
  type: OscillatorType = 'triangle',
  gainPeak = 0.14,
  delay = 0
) {
  const ctx = getCtx();
  if (!ctx) return;
  const now = ctx.currentTime + delay;
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.type = type;
  osc.frequency.setValueAtTime(freq, now);
  osc.frequency.exponentialRampToValueAtTime(Math.max(40, freq * 0.55), now + duration);

  gain.gain.setValueAtTime(0.001, now);
  gain.gain.linearRampToValueAtTime(gainPeak, now + 0.008);
  gain.gain.exponentialRampToValueAtTime(0.001, now + duration);

  osc.connect(gain);
  gain.connect(ctx.destination);
  osc.start(now);
  osc.stop(now + duration + 0.01);
}

export function playMoveSound(opts: {
  capture?: boolean;
  castle?: boolean;
  check?: boolean;
  gameOver?: boolean;
  enabled?: boolean;
}) {
  if (opts.enabled === false) return;
  if (opts.gameOver) {
    playTone(440, 0.14, 'sine', 0.12, 0);
    playTone(554, 0.14, 'sine', 0.12, 0.09);
    playTone(659, 0.28, 'sine', 0.14, 0.18);
    return;
  }
  if (opts.check) {
    playTone(620, 0.12, 'sawtooth', 0.09, 0);
    playTone(880, 0.15, 'triangle', 0.1, 0.04);
    return;
  }
  if (opts.castle) {
    playTone(230, 0.06, 'triangle', 0.15, 0);
    playTone(290, 0.07, 'triangle', 0.15, 0.07);
    return;
  }
  if (opts.capture) {
    playTone(170, 0.09, 'square', 0.11, 0);
    playTone(320, 0.06, 'triangle', 0.1, 0.015);
    return;
  }
  playTone(260, 0.055, 'triangle', 0.14, 0);
}
