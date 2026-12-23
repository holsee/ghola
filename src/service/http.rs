use super::{api::*, guide::Session, *};
use std::{
    io::{Read, Write},
    path::Path,
    sync::mpsc::{sync_channel, SyncSender},
    thread,
};
use tiny_http::{Header, Method, Request, Response};
use tungstenite::{
    handshake::derive_accept_key,
    protocol::{Message, Role, WebSocket},
};
type Job = Box<dyn FnOnce(&mut Engine) + Send>;
#[derive(Clone)]
struct Worker(SyncSender<Job>);
impl Worker {
    fn new() -> Self {
        let (tx, rx) = sync_channel::<Job>(4);
        thread::spawn(move || {
            let mut engine = Engine::new();
            for task in rx {
                task(&mut engine)
            }
        });
        Self(tx)
    }
    fn run<T: Send + 'static>(&self, work: impl FnOnce(&mut Engine) -> T + Send + 'static) -> T {
        let (tx, rx) = sync_channel(1);
        self.0
            .send(Box::new(move |engine| {
                let _ = tx.send(work(engine));
            }))
            .expect("Model worker stopped");
        rx.recv().expect("Model worker stopped")
    }
}
fn header(req: &Request, key: &'static str) -> String {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(key))
        .map(|h| h.value.as_str())
        .unwrap_or("")
        .to_string()
}
fn field(key: &str, value: &str) -> Header {
    Header::from_bytes(key, value).unwrap()
}
fn reply(req: Request, code: u16, mime: &str, data: Vec<u8>, extra: Vec<Header>) {
    let mut response = Response::from_data(data).with_status_code(code);
    for (name,v) in [("Content-Type",mime),("Cache-Control","no-store"),("X-Frame-Options","DENY"),("Content-Security-Policy","default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; img-src 'self' blob:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'")]{response.add_header(field(name,v))}
    for h in extra {
        response.add_header(h)
    }
    let _ = req.respond(response);
}
fn error(req: Request, code: u16, msg: &str) {
    reply(req, code, "text/plain", msg.as_bytes().to_vec(), vec![])
}
fn mime(path: &str) -> Option<&'static str> {
    const TYPES: &[(&str, &str)] = &[
        ("js", "text/javascript"),
        ("mjs", "text/javascript"),
        ("css", "text/css"),
        ("html", "text/html; charset=utf-8"),
        ("json", "application/json"),
        ("wasm", "application/wasm"),
        ("jpg", "image/jpeg"),
        ("svg", "image/svg+xml"),
        ("mp4", "video/mp4"),
        ("bin", "application/octet-stream"),
        ("task", "application/octet-stream"),
    ];
    let (_, extension) = path.rsplit_once('.')?;
    TYPES
        .iter()
        .find(|(ext, _)| *ext == extension)
        .map(|(_, mime)| *mime)
}
fn file(path: &str) -> Option<String> {
    if !path
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b"._-/".contains(&c))
        || path.contains("..")
    {
        return None;
    }
    Some(match path {
        "/" => "next/index.html".into(),
        "/demo/1" | "/demo/2" | "/demo/3" | "/demo/4" => format!("{ROOT}demo{}.json", &path[6..]),
        _ if path.starts_with("/next/") => path[1..].into(),
        _ => format!("public{path}"),
    })
}
fn range(req: &Request, len: usize) -> Option<(usize, usize)> {
    let range = header(req, "Range");
    let (l, r) = range.strip_prefix("bytes=")?.split_once('-')?;
    let l = l.parse().ok()?;
    let r = r.parse::<usize>().unwrap_or(len - 1).min(len - 1);
    (l <= r).then_some((l, r))
}
fn serve_file(req: Request, path: &str) {
    let Some(p) = file(path) else {
        return error(req, 404, "Missing");
    };
    let Some(kind) = mime(&p) else {
        return error(req, 404, "Missing");
    };
    let Ok(data) = std::fs::read(Path::new(&p)) else {
        return error(req, 404, "Missing");
    };
    let mut headers = vec![field("Accept-Ranges", "bytes")];
    if let Some((a, b)) = range(&req, data.len()) {
        headers.push(field(
            "Content-Range",
            &format!("bytes {a}-{b}/{}", data.len()),
        ));
        reply(req, 206, kind, data[a..=b].to_vec(), headers)
    } else {
        reply(req, 200, kind, data, headers)
    }
}
// Each duration runs from the previous stage's end.
fn timing(stages: &[(&str, f64)]) -> String {
    let mut last = 0.;
    let parts: Vec<_> = stages
        .iter()
        .map(|(name, end)| format!("{name};dur={:.3}", end - std::mem::replace(&mut last, *end)))
        .collect();
    parts.join(", ")
}
fn analyze(mut req: Request, path: String, worker: Worker) {
    let opts = Options {
        driver: header(&req, "X-Driver"),
        strength: header(&req, "X-Strength").parse().unwrap_or(-1.),
        lens: header(&req, "X-Lens").parse().unwrap_or(1.25),
        ranges: serde_json::from_str(&header(&req, "X-Ranges")).unwrap_or(Value::Null),
    };
    let mut bytes = vec![];
    if req
        .as_reader()
        .take(6291457)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() > 6291456
    {
        return error(req, 413, "Image too large");
    }
    let (result, stages) = worker.run(move |e| {
        e.begin();
        let result = e.request(&path, &bytes, opts);
        e.mark("reply");
        (result, std::mem::take(&mut e.stages))
    });
    match result {
        Ok(Packet(values, gap)) => {
            let mut headers: Vec<_> = gap
                .map(|v| field("X-Aperture", &v.to_string()))
                .into_iter()
                .collect();
            headers.push(field("X-Compute-Ms", &stages.last().unwrap().1.to_string()));
            headers.push(field("Server-Timing", &timing(&stages)));
            reply(
                req,
                200,
                "application/octet-stream",
                bytemuck::cast_slice(&values).to_vec(),
                headers,
            )
        }
        Err(reason) => error(req, 422, reason),
    }
}
fn socket(req: Request, worker: Worker, auto: bool) {
    let key = header(&req, "Sec-WebSocket-Key");
    if key.is_empty() {
        return error(req, 400, "Expected WebSocket");
    }
    let response = Response::empty(101).with_header(field(
        "Sec-WebSocket-Accept",
        &derive_accept_key(key.as_bytes()),
    ));
    let stream = req.upgrade("websocket", response);
    let config = tungstenite::protocol::WebSocketConfig::default().max_message_size(Some(6291456));
    let mut ws = WebSocket::from_raw_socket(stream, Role::Server, Some(config));
    let _ = capture(&mut ws, worker, auto);
    let _ = ws.close(None);
}
fn capture<S: Read + Write>(
    ws: &mut WebSocket<S>,
    worker: Worker,
    auto: bool,
) -> tungstenite::Result<()> {
    let mut session = Session::default();
    if auto {
        session.initial = Some(floats(&ws.read()?.into_data()));
    }
    while !session.complete() {
        let msg = match ws.read()? {
            Message::Text(s) if s == "skip" && session.step() >= 7 => session.skip(),
            Message::Binary(bytes) => {
                let (state, reply) = worker.run(move |engine| {
                    let reply = session.submit(engine, &bytes);
                    (session, reply)
                });
                session = state;
                reply
            }
            Message::Ping(_) => continue,
            _ => return Ok(()),
        };
        ws.send(Message::text(msg.to_string()))?;
    }
    let result = worker.run(move |engine| session.finish(&engine.model));
    ws.send(Message::text(
        result.unwrap_or_else(|e| json!({"error":e})).to_string(),
    ))
}
fn route(req: Request, host: &str, worker: Worker) {
    let path = req.url().split('?').next().unwrap_or("").to_string();
    let guide = path == "/guide";
    let origin = header(&req, "Origin");
    if header(&req, "Host") != host
        || ((req.method() == &Method::Post || guide) && origin != format!("http://{host}"))
    {
        return error(req, 403, "Forbidden");
    }
    if guide {
        let auto = req.url().ends_with("?auto=1");
        return socket(req, worker, auto);
    }
    if req.method() == &Method::Post || path.starts_with("/sample/") || path.starts_with("/motion/")
    {
        return analyze(req, path, worker);
    }
    serve_file(req, &path)
}
pub fn start() {
    let port = ["GHOLA_PORT", "GLOHA_PORT", "FORMA_PORT"]
        .iter()
        .find_map(|k| std::env::var(k).ok()?.parse::<u16>().ok())
        .unwrap_or(18658);
    // Requests must still name 127.0.0.1. Only a container, whose published port
    // stays on the host's loopback address, needs to listen more widely.
    let bind = std::env::var("GHOLA_BIND").unwrap_or("127.0.0.1".into());
    let host = format!("127.0.0.1:{port}");
    let server =
        tiny_http::Server::http(format!("{bind}:{port}")).expect("Cannot start local studio");
    let worker = Worker::new();
    println!("Ghola http://{host}");
    let server = std::sync::Arc::new(server);
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                for req in server.incoming_requests() {
                    route(req, &host, worker.clone())
                }
            });
        }
    });
}
