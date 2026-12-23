//! The Linux LiteRT library does not export the TensorFlow Lite C interpreter
//! that lite.rs uses on Windows. This offers the same interface on the
//! compiled model API, which runs XNNPACK too.
use super::compiled::{Compiled, Device};
use std::ffi::CStr;

pub struct Runner(Compiled);
impl Runner {
    pub fn open(file: &CStr, signature: &CStr, threads: i32) -> Self {
        let file = file.to_str().expect("model path");
        Self(Compiled::open(Device::cpu(threads), file, signature).expect("LiteRT model"))
    }
    // These models have a single input, so its name is not needed.
    pub fn run(&mut self, _: &CStr, rgb: &[u8]) {
        self.0.run(rgb).expect("LiteRT inference")
    }
    pub fn output(&self, name: &CStr, count: usize) -> Vec<u8> {
        self.0.output(name, count).expect("LiteRT output")
    }
}

#[cfg(windows)]
#[test]
#[ignore = "needs glr.tflite from Setup.cmd"]
fn matches_the_interpreter() {
    let (file, signature) = (c"glr.tflite", c"serving_default");
    let rgb: Vec<u8> = (0..448 * 448 * 3).map(|i| (i / 991 % 256) as u8).collect();
    let mut compiled = Runner::open(file, signature, 4);
    let mut interpreter = super::lite::Runner::open(file, signature, 4);
    compiled.run(c"image", &rgb);
    interpreter.run(c"image", &rgb);
    for (name, count) in [(c"landmarks_pixel", 1458), (c"landmarks_variances", 729)] {
        let read = super::model::floats;
        let expected = read(&interpreter.output(name, count));
        assert!(expected.iter().any(|v| *v != 0.));
        for (a, b) in read(&compiled.output(name, count)).iter().zip(expected) {
            assert!((a - b).abs() <= 1e-3 * b.abs().max(1.), "{name:?} {a} {b}");
        }
    }
}
