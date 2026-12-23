use detector::{Detector, Face};
use ghola::{ID, N, REST};
use model::*;
use serde_json::{json, Value};
mod detector;
mod jpeg;
#[path = "../lite.rs"]
mod lite;
mod model;
type Result<T> = std::result::Result<T, &'static str>;
struct Frame {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
}
fn main() {
    let mut e = Engine::new();
    for i in 1..=4 {
        let f = Frame::decode(&std::fs::read(format!("public/image_0{i}.jpg")).unwrap()).unwrap();
        let face = e.detect(&f, false).unwrap();
        let pred = e.infer(&f.resample(&face.crop(252), true));
        let fit = e.model.shape(&pred.id);
        let reference = e.model.shape(&read(&format!("image{i}"))[..ID]);
        let error = fit
            .iter()
            .zip(reference)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>();
        println!(
            "Portrait {i} RMS {:.5} mm",
            1000. * (error / (N / 3) as f32).sqrt()
        );
    }
}
