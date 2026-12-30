//! `cutaway-server`: see README.md. Settings come from the environment: HOST (default 127.0.0.1), PORT (default 5925).
use cutaway_server::{Config, serve};
use cutaway_sim::wire::DEFAULT_PORT;

#[tokio::main]
async fn main() {
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = match std::env::var("PORT") { Ok(p) => p.parse().unwrap_or_else(|_| fail(format!("PORT must be a number, not {p:?}."))), Err(_) => DEFAULT_PORT };
    let listener = match tokio::net::TcpListener::bind((host.as_str(), port)).await { Ok(l) => l, Err(e) => fail(format!("Cannot listen on {host}:{port}: {e}")) };
    println!("Cutaway server on ws://{host}:{port}{}", cutaway_sim::wire::PATH);
    println!("Live rooms: http://{host}:{port}/live");
    println!("Web game: http://{host}:{port}/web/");
    tokio::select! {
        r = serve(listener, Config::default()) => if let Err(e) = r { fail(format!("Server stopped: {e}")) },
        _ = stop() => println!("Stopping. Players reconnect and bring their games along."),
    }
}
fn fail(why: String) -> ! { eprintln!("{why}"); std::process::exit(1) }

/// Ctrl+C, or the polite signal hosting services send before a restart.
async fn stop() {
    #[cfg(unix)] {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal handler");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    }
    #[cfg(not(unix))] { let _ = tokio::signal::ctrl_c().await; }
}
