use detector::{Detector, Face};
use ghola::{ID, N, REST};
use model::*;
use serde_json::{json, Value};
#[path = "../compiled.rs"]
mod compiled;
#[cfg(all(windows, test))]
#[path = "../cpu.rs"]
mod cpu;
mod detector;
mod gmr;
mod jpeg;
#[cfg_attr(windows, path = "../lite.rs")]
#[cfg_attr(unix, path = "../cpu.rs")]
mod lite;
mod model;
type Result<T> = std::result::Result<T, &'static str>;
struct Frame {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}
mod api;
mod auto;
mod geometry;
mod guide;
mod http;
mod prepare;
fn main() {
    if std::env::args().nth(1).as_deref() == Some("prepare") {
        return prepare::run();
    }
    if std::env::args().nth(1).as_deref() == Some("supervised") {
        std::thread::spawn(http::start);
        let _ = std::io::stdin().read_line(&mut String::new());
        return;
    }
    http::start()
}
