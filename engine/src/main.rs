use std::env;
use std::io::{self, IsTerminal};

use chess4fun_engine::uci::UciEngine;
use chess4fun_engine::web::run_web_server;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let force_uci = args.iter().any(|a| a == "--uci");
    let force_web = args.iter().any(|a| a == "--web");
    let no_open = args.iter().any(|a| a == "--no-open");

    let port = args
        .windows(2)
        .find(|w| w[0] == "--port")
        .and_then(|w| w[1].parse::<u16>().ok())
        .unwrap_or(3456);

    // Double-clicking the .exe (interactive terminal) launches the full playable game.
    // Piping stdin or launching from a UCI GUI (CuteChess, Arena, FastChess) runs UCI mode.
    let run_game = if force_uci {
        false
    } else if force_web {
        true
    } else {
        io::stdin().is_terminal()
    };

    if run_game {
        run_web_server(port, !no_open);
    } else {
        let mut engine = UciEngine::new();
        engine.run();
    }
}
