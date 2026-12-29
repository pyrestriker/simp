//! Legacy MCP stdio server for SIMP.
//!
//! Reads newline-delimited JSON-RPC 2.0 from stdin and writes one response
//! line per request to stdout. `simp-mcp` and `simp mcp` start the same server.

use std::io;

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    if let Err(error) = simp_mcp::serve(stdin.lock(), stdout.lock()) {
        eprintln!("simp-mcp: {error}");
        std::process::exit(1);
    }
}
