mod server;
mod tools;

use capture_core::provider_for;
use std::io::{BufRead, Write};

fn main() {
    let provider = match provider_for(std::env::consts::OS) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    eprintln!(
        "Serveur MCP \"{}\" démarré (stdio, plateforme : {})",
        server::SERVER_NAME,
        provider.platform()
    );

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(response) = server::handle_message(line, provider.as_ref()) {
            let _ = writeln!(out, "{response}");
            let _ = out.flush();
        }
    }
}
