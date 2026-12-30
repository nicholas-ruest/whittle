//! Loopback HTTP host. Binds 127.0.0.1 only and checks Host and Content-Type so
//! other web origins cannot drive the compiler.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server};
use wh_api::{ReduceRequest, Service};

const MAX_BODY: u64 = 9 * 1024 * 1024;

fn header<'r>(r: &'r Request, name: &'static str) -> &'r str {
    r.headers().iter().find(|h| h.field.equiv(name)).map_or("", |h| h.value.as_str())
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

fn reply(r: Request, code: u16, kind: &str, body: Vec<u8>) {
    let mut res = Response::from_data(body).with_status_code(code);
    for (k, v) in [("Content-Type", kind), ("X-Content-Type-Options", "nosniff"), ("X-Frame-Options", "DENY")] {
        if let Ok(h) = Header::from_bytes(k, v) {
            res.add_header(h);
        }
    }
    let _ = r.respond(res);
}

fn json<T: serde::Serialize>(r: Request, code: u16, v: &T) {
    reply(r, code, "application/json", serde_json::to_vec(v).unwrap_or_default());
}

fn fail(r: Request, code: u16, message: &str) {
    json(r, code, &serde_json::json!({ "error": message }));
}

/// Maps a URL to a file under `root`, accepting only plain path segments.
fn asset(root: &Path, url: &str) -> Option<PathBuf> {
    let p = url.split('?').next()?.strip_prefix('/')?;
    let p = if p.is_empty() { "index.html" } else { p };
    let plain = p.split('/').all(|s| !s.is_empty() && !s.starts_with('.') && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)));
    plain.then(|| root.join(p))
}

fn handle(svc: &Service, root: &Path, port: u16, mut r: Request) {
    let host = header(&r, "Host");
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return fail(r, 403, "unexpected Host header");
    }
    let url = r.url().to_string();
    match (r.method().clone(), url.as_str()) {
        (Method::Get, "/api/state") => json(r, 200, &svc.state()),
        (Method::Post, "/api/reduce" | "/api/import") => {
            if !header(&r, "Content-Type").starts_with("application/json") {
                return fail(r, 415, "send application/json");
            }
            let mut body = String::new();
            if r.as_reader().take(MAX_BODY + 1).read_to_string(&mut body).is_err() || body.len() as u64 > MAX_BODY {
                return fail(r, 413, "request is too large or not UTF-8");
            }
            let result = if url == "/api/import" {
                svc.import(&body)
            } else {
                serde_json::from_str::<ReduceRequest>(&body).map_err(|e| format!("bad request: {e}")).and_then(|q| svc.reduce(&q))
            };
            match result {
                Ok(bundle) => json(r, 200, &bundle),
                Err(e) => fail(r, 422, &e),
            }
        }
        (Method::Get, _) => match asset(root, &url).and_then(|p| std::fs::read(&p).ok().map(|b| (p, b))) {
            Some((p, b)) => reply(r, 200, content_type(&p.to_string_lossy()), b),
            None => fail(r, 404, "not found"),
        },
        _ => fail(r, 405, "method not allowed"),
    }
}

fn main() -> Result<(), String> {
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    let port: u16 = env("WHITTLE_PORT", "4173").parse().map_err(|_| "WHITTLE_PORT must be a port number")?;
    let root = PathBuf::from(env("WHITTLE_WEB", "web/dist"));
    let svc = Arc::new(Service::open(Path::new(&env("WHITTLE_STATE", ".whittle/workspace.json")))?);
    let server = Arc::new(Server::http(("127.0.0.1", port)).map_err(|e| e.to_string())?);
    println!("Whittle listening on http://127.0.0.1:{port} with {}", svc.toolchain());
    // Several workers so the page stays served while one reduces.
    let workers: Vec<_> = (0..4)
        .map(|_| {
            let (server, svc, root) = (server.clone(), svc.clone(), root.clone());
            std::thread::spawn(move || {
                for r in server.incoming_requests() {
                    handle(&svc, &root, port, r);
                }
            })
        })
        .collect();
    for w in workers {
        w.join().map_err(|_| "worker panicked")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn traversal_and_dotfiles_are_refused() {
        let root = Path::new("/srv");
        assert_eq!(asset(root, "/"), Some(PathBuf::from("/srv/index.html")));
        for bad in ["/../etc/passwd", "/a/../../x", "/.env", "//etc/hosts", "/%2e%2e/x"] {
            assert_eq!(asset(root, bad), None, "{bad}");
        }
        assert_eq!(content_type("a.wasm"), "application/wasm");
    }
}
