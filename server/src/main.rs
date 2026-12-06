//! The `wc3-server` binary: the language backend alone (the extension
//! ships `wc3`, whose `wc3 server` is the same: `server::run_stdio`).
//! `wc3-server as-worker` is AngelScript's compiler's worker
//! (`as_worker`), the server's own.

fn main() {
    if std::env::args().nth(1).as_deref() == Some("as-worker") {
        return wc3_server::as_worker::run_stdio();
    }
    wc3_server::server::run_stdio();
}
