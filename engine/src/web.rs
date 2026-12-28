use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::board::Board;
use crate::magic;
use crate::search::{search_limited, search_position, SearchLimits};
use crate::strength::{MAX_ELO, MIN_ELO};
use crate::tt::TranspositionTable;
use crate::uci::board_status_json;

mod embedded_ui {
    include!(concat!(env!("OUT_DIR"), "/embedded_ui.rs"));
}

struct EngineState {
    tt: Arc<TranspositionTable>,
    threads: usize,
    stop: Arc<AtomicBool>,
    search_handle: Option<JoinHandle<()>>,
}

impl EngineState {
    fn new() -> Self {
        Self {
            tt: Arc::new(TranspositionTable::new(64)),
            threads: 2,
            stop: Arc::new(AtomicBool::new(false)),
            search_handle: None,
        }
    }

    fn stop_search(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.search_handle.take() {
            let _ = h.join();
        }
    }
}

struct AppState {
    engine: Mutex<EngineState>,
    sse_clients: Mutex<Vec<TcpStream>>,
}

impl AppState {
    fn broadcast(&self, event: &str, data: &str) {
        let msg = format!("event: {}\ndata: {}\n\n", event, data);
        let bytes = msg.as_bytes();
        let mut clients = self.sse_clients.lock().unwrap();
        clients.retain_mut(|stream| stream.write_all(bytes).and_then(|_| stream.flush()).is_ok());
    }
}

/// Starts the embedded HTTP + SSE game server on a background thread and returns the bound port.
pub fn start_web_server_background(preferred_port: u16) -> u16 {
    magic::init();

    let listener = TcpListener::bind(("127.0.0.1", preferred_port))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
        .expect("failed to bind local HTTP server");

    let port = listener.local_addr().unwrap().port();

    let state = Arc::new(AppState {
        engine: Mutex::new(EngineState::new()),
        sse_clients: Mutex::new(Vec::new()),
    });

    thread::spawn(move || {
        for incoming in listener.incoming() {
            let Ok(stream) = incoming else { continue };
            let st = Arc::clone(&state);
            thread::spawn(move || handle_connection(stream, st));
        }
    });

    port
}

/// Runs the self-contained Chess4Fun web game server with embedded UI.
pub fn run_web_server(preferred_port: u16, open_browser: bool) {
    magic::init();

    let listener = TcpListener::bind(("127.0.0.1", preferred_port))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
        .expect("failed to bind local HTTP server");

    let addr = listener.local_addr().unwrap();
    let url = format!("http://127.0.0.1:{}", addr.port());

    println!("==========================================");
    println!("  Chess4Fun v{}", env!("CARGO_PKG_VERSION"));
    println!("  Game running at {}", url);
    println!("  Keep this window open while playing.");
    println!("  Press Ctrl+C to quit.");
    println!("==========================================");

    if open_browser {
        launch_browser(&url);
    }

    let state = Arc::new(AppState {
        engine: Mutex::new(EngineState::new()),
        sse_clients: Mutex::new(Vec::new()),
    });

    for incoming in listener.incoming() {
        let Ok(stream) = incoming else { continue };
        let st = Arc::clone(&state);
        thread::spawn(move || handle_connection(stream, st));
    }
}

fn launch_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn handle_connection(mut stream: TcpStream, state: Arc<AppState>) {
    let Some((method, path, body)) = read_http_request(&mut stream) else {
        return;
    };

    let clean_path = path.split('?').next().unwrap_or("/");

    if method == "OPTIONS" {
        let resp = "HTTP/1.1 204 No Content\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET,POST,OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let _ = stream.write_all(resp.as_bytes());
        return;
    }

    if method == "GET" && clean_path == "/api/events" {
        let headers = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: keep-alive\r\nAccess-Control-Allow-Origin: *\r\n\r\nevent: ready\ndata: {\"engine\":\"Chess4Fun\"}\n\n";
        if stream.write_all(headers.as_bytes()).is_ok() && stream.flush().is_ok() {
            state.sse_clients.lock().unwrap().push(stream);
        }
        return;
    }

    if method == "POST" && clean_path == "/api/status" {
        let mut board = board_from_body(&body);
        let json = board_status_json(&mut board, false, None);
        send_response(&mut stream, "200 OK", "application/json", json.as_bytes());
        return;
    }

    if method == "POST" && clean_path == "/api/go" {
        let board = board_from_body(&body);
        let movetime = extract_u64(&body, "movetime").unwrap_or(1500).clamp(50, 30_000);
        let elo = extract_u64(&body, "elo").unwrap_or(MAX_ELO as u64) as u32;
        let token = extract_u64(&body, "token").unwrap_or(1);

        let mut eng = state.engine.lock().unwrap();
        eng.stop_search();

        let tt = Arc::clone(&eng.tt);
        let threads = eng.threads;
        let stop = Arc::clone(&eng.stop);
        let state_bg = Arc::clone(&state);

        eng.search_handle = Some(thread::spawn(move || {
            let res = if elo < MAX_ELO {
                search_limited(&board, tt, None, elo.clamp(MIN_ELO, MAX_ELO), stop, |_| {})
            } else {
                let limits = SearchLimits {
                    move_time_ms: Some(movetime),
                    soft_time_ms: Some(movetime.saturating_sub(15).max(10)),
                    hard_time_ms: Some(movetime.saturating_sub(15).max(10)),
                    ..Default::default()
                };
                search_position(&board, tt, None, limits, threads, stop, |_| {})
            };

            let payload = format!(
                "{{\"bestmove\":\"{}\",\"token\":{}}}",
                res.best_move.to_uci(),
                token
            );
            state_bg.broadcast("bestmove", &payload);
        }));

        let resp = format!("{{\"ok\":true,\"token\":{}}}", token);
        send_response(&mut stream, "200 OK", "application/json", resp.as_bytes());
        return;
    }

    if method == "POST" && clean_path == "/api/stop" {
        state.engine.lock().unwrap().stop_search();
        send_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    if method == "POST" && clean_path == "/api/options" {
        let mut eng = state.engine.lock().unwrap();
        eng.stop_search();
        if let Some(t) = extract_u64(&body, "threads") {
            eng.threads = (t as usize).clamp(1, 32);
        }
        if let Some(mb) = extract_u64(&body, "hash") {
            eng.tt = Arc::new(TranspositionTable::new((mb as usize).clamp(1, 1024)));
        }
        send_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    if method == "POST" && clean_path == "/api/newgame" {
        let mut eng = state.engine.lock().unwrap();
        eng.stop_search();
        eng.tt.clear();
        send_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}");
        return;
    }

    // Static embedded UI assets
    if method == "GET" {
        if let Some((mime, bytes)) = embedded_ui::get_asset(clean_path)
            .or_else(|| embedded_ui::get_asset("/index.html"))
        {
            send_response(&mut stream, "200 OK", mime, bytes);
            return;
        }
    }

    send_response(
        &mut stream,
        "404 Not Found",
        "text/plain; charset=utf-8",
        b"Not Found",
    );
}

fn send_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
    let mut buf = Vec::with_capacity(2048);
    let mut chunk = [0u8; 2048];
    let header_end;

    loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > 65_536 {
            return None;
        }
    }

    let header_str = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = header_str.lines();
    let req_line = lines.next()?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }

    while buf.len() < header_end + content_len {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }

    let body_end = (header_end + content_len).min(buf.len());
    let body = String::from_utf8_lossy(&buf[header_end..body_end]).to_string();
    Some((method, path, body))
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn board_from_body(body: &str) -> Board {
    let mut board = match extract_str(body, "fen") {
        Some(f) if !f.is_empty() && f != "startpos" => {
            Board::from_fen(&f).unwrap_or_else(|_| Board::startpos())
        }
        _ => Board::startpos(),
    };

    for mv_str in extract_str_array(body, "moves") {
        if let Some(m) = board.parse_uci_move(&mv_str) {
            board.make_move(m);
        }
    }
    board
}

/// Minimal JSON string field extractor (sufficient for flat request payloads).
fn extract_str(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let idx = json.find(&pat)?;
    let rest = &json[idx + pat.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('"') {
        return None;
    }
    let bytes = after.as_bytes();
    let mut out = String::new();
    let mut i = 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            out.push(bytes[i + 1] as char);
            i += 2;
        } else if bytes[i] == b'"' {
            return Some(out);
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    None
}

fn extract_u64(json: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{}\"", key);
    let idx = json.find(&pat)?;
    let rest = &json[idx + pat.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    let num_str: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
    num_str.parse().ok()
}

fn extract_str_array(json: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{}\"", key);
    let Some(idx) = json.find(&pat) else {
        return Vec::new();
    };
    let rest = &json[idx + pat.len()..];
    let Some(colon) = rest.find(':') else {
        return Vec::new();
    };
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('[') {
        return Vec::new();
    }
    let Some(end) = after.find(']') else {
        return Vec::new();
    };
    let inner = &after[1..end];
    let mut out = Vec::new();
    let mut in_str = false;
    let mut cur = String::new();
    for ch in inner.chars() {
        if ch == '"' {
            if in_str {
                out.push(std::mem::take(&mut cur));
                in_str = false;
            } else {
                in_str = true;
            }
        } else if in_str {
            cur.push(ch);
        }
    }
    out
}
