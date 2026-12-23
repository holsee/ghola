use super::*;
use ghola::{blend, fast, EX, ID, MODEL, N, REST};
use std::{fs, time::Instant};
pub const ROOT: &str = "public/generated/";
pub fn floats(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}
pub fn read(name: &str) -> Vec<f32> {
    floats(&fs::read(format!("{ROOT}{name}.bin")).expect("Run Setup.cmd"))
}
pub fn raw(name: &str) -> Vec<u8> {
    fs::read(format!("target/model/{name}")).expect("Run Setup.cmd")
}
pub fn indices(name: &str) -> Vec<usize> {
    raw(name)
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        .collect()
}
pub fn median(mut v: Vec<f64>) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    (v[v.len() / 2] + v[(v.len() - 1) / 2]) * 0.5
}
pub struct Model {
    pub data: Vec<f32>,
    pub groups: Vec<f32>,
    pub idx: Vec<usize>,
    pub edges: Vec<(usize, usize)>,
    pub compact: Vec<f32>,
}
impl Model {
    pub fn load() -> Self {
        let data = read("basis");
        assert_eq!(data.len(), MODEL);
        let groups = floats(&raw("vertex_groups"));
        let weights = floats(&raw("skinning_weights"));
        let metadata: Value = serde_json::from_slice(&fs::read("glr.json").unwrap()).unwrap();
        let idx = serde_json::from_value(
            metadata["signatures"][0]["tasks"][0]["landmarks"]["landmark_indices"].clone(),
        )
        .unwrap();
        let mut edges = std::collections::BTreeSet::new();
        let skin = |&i: &usize| {
            groups[N / 3 + i] > 0.5 && groups[22 * N / 3 + i] < 0.5 && weights[i] < 0.25
        };
        for quad in indices("quads")
            .chunks_exact(4)
            .filter(|q| q.iter().all(skin))
        {
            for j in 0..4 {
                let (a, b) = (quad[j], quad[(j + 1) % 4]);
                edges.insert((a.min(b), a.max(b)));
            }
        }
        let compact = fast::project(&training(), &data[REST * (ID + 1)..]);
        Self {
            data,
            groups,
            idx,
            edges: edges.into_iter().collect(),
            compact,
        }
    }
    pub fn shape(&self, id: &[f32]) -> Vec<f32> {
        let mut out = self.data[..REST].to_vec();
        blend(&mut out[..N], &self.data[REST..REST + id.len() * N], id);
        let j = REST + ID * N;
        blend(&mut out[N..], &self.data[j..j + id.len() * 12], id);
        out
    }
    pub fn mode(&self, i: usize) -> &[f32] {
        let start = if i < ID {
            REST + i * N
        } else {
            REST * (ID + 1) + (i - ID) * N
        };
        &self.data[start..start + N]
    }
    pub fn delta(&self, expr: &[f32]) -> Vec<f32> {
        let mut d = vec![0.; N];
        blend(&mut d, &self.data[REST * (ID + 1)..], expr);
        d
    }
    pub fn packet(&self, id: &[f32], expr: &[f32], rot: &[f32]) -> Vec<f32> {
        let mut pack = self.shape(id);
        let mut pose = [0.; 27];
        ghola::camera_pose(rot, &mut pose);
        pack.extend(pose);
        pack.extend(self.delta(expr));
        pack
    }
    pub fn fast(&self, face: &Face, ranges: &Value) -> Vec<f32> {
        let mut input = [0.; ghola::INPUT];
        input[..52].copy_from_slice(&face.b);
        input[645..654].copy_from_slice(&face.pose);
        for (k, ids) in CHANNELS.iter().enumerate() {
            if let (Some(floor), Some(gain)) = (ranges[k][0].as_f64(), ranges[k][1].as_f64()) {
                for &i in *ids {
                    input[i] = ((input[i] - floor as f32) * gain as f32).clamp(0., 1.)
                }
            }
        }
        let mut result = vec![0.; 27 + N];
        fast::packet(&input, &self.compact, &mut result);
        result
    }
}
fn training() -> Vec<f32> {
    let mut system = vec![0.; fast::SIZE];
    for i in 1..=4 {
        let data = read(&format!("training{i}"));
        let count = data.len() / 435;
        let (poses, expr) = data.split_at(count * 52);
        for (p, e) in poses.chunks_exact(52).zip(expr.chunks_exact(EX)) {
            fast::accumulate(&mut system, &[p, e].concat())
        }
    }
    let mut map = vec![0.; 52 * EX];
    fast::solve(&mut system, &mut map);
    map
}
pub const CHANNELS: [&[usize]; 5] = [&[44, 45], &[25], &[38], &[9, 10], &[3, 4, 5]];
pub struct Prediction {
    pub id: Vec<f32>,
    pub expr: Vec<f32>,
    pub rot: Vec<f32>,
}
pub struct Engine {
    pub model: Model,
    detector: Detector,
    guide: Detector,
    gmr: gmr::Gmr,
    glr: Option<lite::Runner>,
    start: Instant,
    /// Stage names and end times of the current request in milliseconds.
    pub stages: Vec<(&'static str, f64)>,
}
impl Engine {
    pub fn new() -> Self {
        let detector = Detector::new(1).unwrap();
        let portrait = Frame::decode(&fs::read("public/image_01.jpg").unwrap()).unwrap();
        let face = detector.detect(&portrait).unwrap();
        let crop = portrait.resample(&face.crop(252), true);
        Self {
            gmr: gmr::Gmr::start(crop, read("image1")),
            model: Model::load(),
            detector,
            guide: Detector::new(2).unwrap(),
            glr: None,
            start: Instant::now(),
            stages: vec![],
        }
    }
    pub fn begin(&mut self) {
        self.start = Instant::now();
        self.stages.clear();
    }
    pub fn mark(&mut self, stage: &'static str) {
        self.stages
            .push((stage, self.start.elapsed().as_secs_f64() * 1000.));
    }
    pub fn detect(&self, frame: &Frame, guide: bool) -> Result<Face> {
        if guide { &self.guide } else { &self.detector }.detect(frame)
    }
    pub fn infer(&mut self, crop: &[u8]) -> Prediction {
        self.mark("crop");
        let (mut id, stage) = self.gmr.infer(crop.to_vec());
        self.mark(stage);
        let rot = id.split_off(ID + EX);
        let expr = id.split_off(ID);
        Prediction { id, expr, rot }
    }
    pub fn observe(&mut self, frame: &Frame, face: &Face) -> Observation {
        let r = self
            .glr
            .get_or_insert_with(|| lite::Runner::open(c"glr.tflite", c"serving_default", 4));
        let crop = face.crop(448);
        r.run(c"image", &frame.resample(&crop, false));
        let points = floats(&r.output(c"landmarks_pixel", 1458))
            .chunks_exact(2)
            .map(|p| std::array::from_fn(|i| (p[i] as f64 - 224.) / crop.scale + crop.center[i]))
            .collect();
        let var = floats(&r.output(c"landmarks_variances", 729))
            .iter()
            .map(|&v| v as f64 / crop.scale.powi(2))
            .collect();
        Observation {
            points,
            var,
            size: [frame.w as f64, frame.h as f64],
        }
    }
}
pub struct Observation {
    pub points: Vec<[f64; 2]>,
    pub var: Vec<f64>,
    pub size: [f64; 2],
}
pub struct Crop {
    pub side: usize,
    scale: f64,
    center: [f64; 2],
}
pub fn bounds(points: &[[f64; 2]]) -> ([f64; 2], [f64; 2]) {
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in points {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i])
        }
    }
    (lo, hi)
}
impl Face {
    pub fn crop(&self, side: usize) -> Crop {
        let (lo, hi) = bounds(&self.xy);
        let center = std::array::from_fn(|i| (lo[i] + hi[i]) / 2.);
        let scale = side as f64 / (1.2 * (hi[0] - lo[0]).max(hi[1] - lo[1]));
        Crop {
            side,
            scale,
            center,
        }
    }
    pub fn gap(&self) -> f64 {
        let diff =
            |a: usize, b: usize| [self.xy[a][0] - self.xy[b][0], self.xy[a][1] - self.xy[b][1]];
        let [x, y] = diff(291, 61);
        let [u, v] = diff(33, 263);
        let gaps = [(14, 13), (87, 82), (317, 312)].map(|(a, b)| {
            let [h, k] = diff(a, b);
            x * k - y * h
        });
        median(gaps.to_vec()) / x.hypot(y).max(1.) / u.hypot(v).max(1.)
    }
    pub fn angles(&self) -> [f64; 3] {
        let r = self.pose.map(f64::from);
        [
            r[7].atan2(r[8]),
            (-r[6]).atan2(r[7].hypot(r[8])),
            r[3].atan2(r[0]),
        ]
        .map(f64::to_degrees)
    }
}
impl Frame {
    fn pixel(&self, x: i32, y: i32, repeat: bool) -> [i32; 3] {
        let u = x.clamp(0, self.w as i32 - 1);
        let v = y.clamp(0, self.h as i32 - 1);
        if !repeat && (x != u || y != v) {
            return [0; 3];
        }
        std::array::from_fn(|c| self.rgb[3 * (u as usize + v as usize * self.w) + c] as i32)
    }
    fn sample(&self, x: f64, y: f64, repeat: bool) -> [u8; 3] {
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let (a, b) = (x - i as f64, y - j as f64);
        let p = self.pixel(i, j, repeat);
        let q = self.pixel(i + 1, j, repeat);
        let r = self.pixel(i, j + 1, repeat);
        let s = self.pixel(i + 1, j + 1, repeat);
        std::array::from_fn(|c| {
            (((1. - a) * p[c] as f64 + a * q[c] as f64) * (1. - b)
                + ((1. - a) * r[c] as f64 + a * s[c] as f64) * b)
                .round() as u8
        })
    }
    pub fn resample(&self, c: &Crop, repeat: bool) -> Vec<u8> {
        let offsets: Vec<_> = (0..c.side)
            .map(|i| (i as f64 - c.side as f64 * 0.5) / c.scale)
            .collect();
        let mut out = Vec::with_capacity(3 * c.side * c.side);
        for dy in &offsets {
            for dx in &offsets {
                out.extend(self.sample(c.center[0] + dx, c.center[1] + dy, repeat));
            }
        }
        out
    }
}
