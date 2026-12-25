import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const PORT = Number(process.env.PORT || 3456);
const DIST_DIR = path.join(__dirname, 'dist');

const ENGINE_CANDIDATES = [
  path.resolve(__dirname, '../engine/target/release/chess4fun.exe'),
  path.resolve(__dirname, '../engine/target/release/chess4fun'),
  path.resolve(__dirname, '../engine/target/debug/chess4fun.exe'),
  path.resolve(__dirname, '../engine/target/debug/chess4fun'),
];

function findEngineBinary() {
  for (const p of ENGINE_CANDIDATES) {
    if (fs.existsSync(p)) return p;
  }
  throw new Error(
    `Compiled Rust engine binary not found. Run 'cargo build --release' in ../engine first.\nChecked:\n${ENGINE_CANDIDATES.join('\n')}`
  );
}

class UciBridge {
  constructor() {
    this.proc = null;
    this.buffer = '';
    this.listeners = new Set();
    this.sseClients = new Set();
    this.queue = Promise.resolve();
    this.searching = false;
    this.token = 0;
    this.enginePath = findEngineBinary();
    this.startEngine();
  }

  startEngine() {
    console.log(`[UCI] Spawning Rust engine: ${this.enginePath}`);
    this.proc = spawn(this.enginePath, [], {
      stdio: ['pipe', 'pipe', 'pipe'],
    });

    this.proc.stdout.setEncoding('utf8');
    this.proc.stdout.on('data', (chunk) => {
      this.buffer += chunk;
      let nl;
      while ((nl = this.buffer.indexOf('\n')) !== -1) {
        const line = this.buffer.slice(0, nl).trim();
        this.buffer = this.buffer.slice(nl + 1);
        if (line) this.onLine(line);
      }
    });

    this.proc.stderr.on('data', (d) => {
      console.error('[UCI stderr]', d.toString());
    });

    this.proc.on('exit', (code) => {
      console.warn(`[UCI] Engine exited with code ${code}; restarting...`);
      this.proc = null;
      setTimeout(() => this.startEngine(), 500);
    });

    this.sendRaw('uci');
    this.sendRaw('isready');
  }

  sendRaw(cmd) {
    if (!this.proc || !this.proc.stdin.writable) return;
    this.proc.stdin.write(cmd + '\n');
  }

  onLine(line) {
    for (const fn of [...this.listeners]) {
      fn(line);
    }

    if (line.startsWith('bestmove ')) {
      this.searching = false;
      const parts = line.split(/\s+/);
      this.broadcast('bestmove', {
        bestmove: parts[1] || '0000',
        token: this.token,
      });
    }
  }

  broadcast(event, data) {
    const payload = `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`;
    for (const res of this.sseClients) {
      try {
        res.write(payload);
      } catch {
        this.sseClients.delete(res);
      }
    }
  }

  waitFor(predicate, timeoutMs = 15000) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.listeners.delete(handler);
        reject(new Error('Engine response timed out'));
      }, timeoutMs);

      const handler = (line) => {
        if (predicate(line)) {
          clearTimeout(timer);
          this.listeners.delete(handler);
          resolve(line);
        }
      };
      this.listeners.add(handler);
    });
  }

  enqueue(fn) {
    const next = this.queue.then(fn, fn);
    this.queue = next.catch(() => {});
    return next;
  }

  async ensureStopped() {
    if (this.searching) {
      const done = this.waitFor((l) => l.startsWith('bestmove '), 4000).catch(() => {});
      this.sendRaw('stop');
      await done;
      this.searching = false;
    }
  }

  async queryStatus(fen, moves = []) {
    return this.enqueue(async () => {
      await this.ensureStopped();
      const wait = this.waitFor((l) => l.startsWith('STATUS_JSON '), 5000);
      this.sendRaw(buildPositionCmd(fen, moves));
      this.sendRaw('status');
      const line = await wait;
      return JSON.parse(line.slice('STATUS_JSON '.length));
    });
  }

  async startSearch({ fen, moves = [], movetime, elo, token }) {
    return this.enqueue(async () => {
      await this.ensureStopped();
      this.token = Number.isFinite(Number(token)) ? Number(token) : this.token + 1;
      const sid = this.token;

      const targetElo = Math.round(Number(elo ?? 3000));
      const limited = targetElo < 3000;
      this.sendRaw(`setoption name UCI_LimitStrength value ${limited}`);
      if (limited) {
        this.sendRaw(`setoption name UCI_Elo value ${Math.max(500, targetElo)}`);
      }

      this.sendRaw(buildPositionCmd(fen, moves));
      const mt = Math.min(30000, Math.max(50, Number(movetime || 1000)));
      this.searching = true;
      this.sendRaw(`go movetime ${mt}`);
      return { ok: true, token: sid };
    });
  }

  async stopSearch() {
    return this.enqueue(async () => {
      await this.ensureStopped();
      return { ok: true };
    });
  }

  async setOptions({ threads, hash }) {
    return this.enqueue(async () => {
      await this.ensureStopped();
      if (threads !== undefined) {
        this.sendRaw(`setoption name Threads value ${Math.min(32, Math.max(1, Number(threads)))}`);
      }
      if (hash !== undefined) {
        this.sendRaw(`setoption name Hash value ${Math.min(1024, Math.max(1, Number(hash)))}`);
      }
      const ready = this.waitFor((l) => l === 'readyok', 5000);
      this.sendRaw('isready');
      await ready;
      return { ok: true };
    });
  }

  async newGame() {
    return this.enqueue(async () => {
      await this.ensureStopped();
      this.sendRaw('ucinewgame');
      const ready = this.waitFor((l) => l === 'readyok', 5000);
      this.sendRaw('isready');
      await ready;
      return { ok: true };
    });
  }
}

function buildPositionCmd(fen, moves) {
  let cmd = fen && fen !== 'startpos' ? `position fen ${fen}` : 'position startpos';
  if (Array.isArray(moves) && moves.length > 0) {
    cmd += ` moves ${moves.join(' ')}`;
  }
  return cmd;
}

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.json': 'application/json',
};

function readBody(req) {
  return new Promise((resolve, reject) => {
    let raw = '';
    req.on('data', (c) => (raw += c));
    req.on('end', () => {
      try {
        resolve(raw ? JSON.parse(raw) : {});
      } catch (e) {
        reject(e);
      }
    });
    req.on('error', reject);
  });
}

function sendJson(res, status, obj) {
  res.writeHead(status, {
    'Content-Type': 'application/json',
    'Access-Control-Allow-Origin': '*',
  });
  res.end(JSON.stringify(obj));
}

const bridge = new UciBridge();

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url || '/', `http://127.0.0.1:${PORT}`);

  if (req.method === 'OPTIONS') {
    res.writeHead(204, {
      'Access-Control-Allow-Origin': '*',
      'Access-Control-Allow-Methods': 'GET,POST,OPTIONS',
      'Access-Control-Allow-Headers': 'Content-Type',
    });
    res.end();
    return;
  }

  try {
    if (url.pathname === '/api/events' && req.method === 'GET') {
      res.writeHead(200, {
        'Content-Type': 'text/event-stream',
        'Cache-Control': 'no-cache',
        Connection: 'keep-alive',
        'Access-Control-Allow-Origin': '*',
      });
      res.write(`event: ready\ndata: {"engine":"Chess4Fun 0.1"}\n\n`);
      bridge.sseClients.add(res);
      req.on('close', () => bridge.sseClients.delete(res));
      return;
    }

    if (url.pathname === '/api/status' && req.method === 'POST') {
      const body = await readBody(req);
      return sendJson(res, 200, await bridge.queryStatus(body.fen, body.moves));
    }

    if (url.pathname === '/api/go' && req.method === 'POST') {
      const body = await readBody(req);
      return sendJson(res, 200, await bridge.startSearch(body));
    }

    if (url.pathname === '/api/stop' && req.method === 'POST') {
      return sendJson(res, 200, await bridge.stopSearch());
    }

    if (url.pathname === '/api/options' && req.method === 'POST') {
      const body = await readBody(req);
      return sendJson(res, 200, await bridge.setOptions(body));
    }

    if (url.pathname === '/api/newgame' && req.method === 'POST') {
      return sendJson(res, 200, await bridge.newGame());
    }

    if (fs.existsSync(DIST_DIR)) {
      let filePath = path.join(DIST_DIR, url.pathname === '/' ? 'index.html' : url.pathname);
      if (!fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
        filePath = path.join(DIST_DIR, 'index.html');
      }
      const ext = path.extname(filePath);
      res.writeHead(200, { 'Content-Type': MIME[ext] || 'application/octet-stream' });
      fs.createReadStream(filePath).pipe(res);
      return;
    }

    sendJson(res, 404, { error: 'Not found (build UI or run Vite dev server)' });
  } catch (err) {
    console.error('[API Error]', err);
    sendJson(res, 500, { error: String(err.message || err) });
  }
});

server.listen(PORT, '127.0.0.1', () => {
  console.log(`[Chess4Fun] Server running at http://127.0.0.1:${PORT}`);
});
