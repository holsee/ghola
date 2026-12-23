//! Owns the GMR model on its own thread, so loading never delays Fast tracking.
use super::{
    compiled::{Compiled, Device},
    lite::Runner,
    model::floats,
};
use ghola::{EX, ID};
use std::{
    ffi::CStr,
    sync::mpsc::{channel, Receiver, Sender},
    thread,
};
const OUTPUTS: [(&CStr, usize); 3] = [
    (c"identity.coefficients", ID),
    (c"expression.coefficients", EX),
    (c"rotations.rotmats", 36),
];
// Reference crops from OpenCV round a few pixels differently.
const TOLERANCE: f32 = 0.05;
type Values = Result<Vec<f32>, String>;
enum Backend {
    Gpu(Compiled),
    Cpu(Runner),
}
fn cpu() -> Backend {
    Backend::Cpu(Runner::open(c"model.tflite", c"inference", 6))
}
impl Backend {
    fn name(&self) -> &'static str {
        match self {
            Self::Gpu(_) => "gmr-gpu",
            Self::Cpu(_) => "gmr-cpu",
        }
    }
    fn output(&self, name: &CStr, count: usize) -> Result<Vec<u8>, String> {
        match self {
            Self::Gpu(g) => g.output(name, count),
            Self::Cpu(r) => Ok(r.output(name, count)),
        }
    }
    // Identity, expression and rotations in one vector.
    fn values(&mut self, crop: &[u8]) -> Values {
        match self {
            Self::Gpu(g) => g.run(crop)?,
            Self::Cpu(r) => r.run(c"color_image", crop),
        }
        let mut out = vec![];
        for (name, count) in OUTPUTS {
            out.extend(floats(&self.output(name, count)?))
        }
        limit(&mut out[..ID]);
        Ok(out)
    }
    // A lost or reset device moves this and later frames to the CPU.
    fn infer(&mut self, crop: &[u8]) -> (Vec<f32>, &'static str) {
        let result = self.values(crop).unwrap_or_else(|reason| {
            eprintln!("GMR left the GPU: {reason}");
            *self = cpu();
            self.values(crop).expect("CPU inference")
        });
        (result, self.name())
    }
}
fn limit(id: &mut [f32]) {
    let rms = (id.iter().map(|v| v * v).sum::<f32>() / ID as f32).sqrt();
    for v in id {
        *v *= 1.5 / rms.max(1.5)
    }
}
fn verify(values: &[f32], reference: &[f32]) -> Result<f32, String> {
    let error = values
        .iter()
        .zip(reference)
        .map(|(a, b)| (a - b).abs())
        .fold(
            0.,
            |a: f32, b| if b.is_nan() { f32::INFINITY } else { a.max(b) },
        );
    if error > TOLERANCE {
        return Err(format!("its output is off by {error}"));
    }
    Ok(error)
}
fn accelerated(file: &str, crop: &[u8], reference: &[f32]) -> Result<Backend, String> {
    let mut gpu = Backend::Gpu(Compiled::open(Device::gpu(), file, c"inference")?);
    verify(&gpu.values(crop)?, reference)?;
    Ok(gpu)
}
fn open(crop: &[u8], reference: &[f32]) -> Backend {
    let start = std::time::Instant::now();
    let gpu = if std::env::var("GHOLA_GMR").as_deref() == Ok("cpu") {
        Err("GHOLA_GMR=cpu".into())
    } else {
        accelerated("model.tflite", crop, reference)
    };
    let backend = gpu.unwrap_or_else(|reason| {
        println!("GMR uses the CPU, which is much slower: {reason}");
        let mut slow = cpu();
        slow.infer(crop);
        slow
    });
    println!(
        "{} ready in {:.1} s",
        backend.name(),
        start.elapsed().as_secs_f64()
    );
    backend
}
pub struct Gmr {
    jobs: Sender<Vec<u8>>,
    results: Receiver<(Vec<f32>, &'static str)>,
}
impl Gmr {
    /// Starts loading in the background. The portrait warms the model and
    /// proves that this GPU reproduces the stored prediction.
    pub fn start(crop: Vec<u8>, reference: Vec<f32>) -> Self {
        let (jobs, input) = channel::<Vec<u8>>();
        let (output, results) = channel();
        thread::spawn(move || {
            let mut backend = open(&crop, &reference);
            for crop in input {
                let _ = output.send(backend.infer(&crop));
            }
        });
        Self { jobs, results }
    }
    pub fn infer(&self, crop: Vec<u8>) -> (Vec<f32>, &'static str) {
        self.jobs.send(crop).expect("GMR stopped");
        self.results.recv().expect("GMR stopped")
    }
}
#[test]
fn reports_unusable_models() {
    assert!(accelerated("missing.tflite", &[], &[]).is_err());
}
#[test]
fn rejects_inaccurate_accelerators() {
    assert_eq!(verify(&[1., 2.], &[1., 2.01]).map(|e| e < 0.02), Ok(true));
    assert!(verify(&[1.], &[1.2]).is_err());
    assert!(verify(&[f32::NAN], &[0.]).is_err());
}
