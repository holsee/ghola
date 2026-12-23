use super::{geometry::*, *};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use nalgebra::{DMatrix, DVector};
const LEVELS: [f64; 7] = [0.18, 0.30, 0.43, 0.55, 0.65, 0.75, 0.82];
const OVAL: [usize; 36] = [
    10, 338, 297, 332, 284, 251, 389, 356, 454, 323, 361, 288, 397, 365, 379, 378, 400, 377, 152,
    148, 176, 149, 150, 136, 172, 58, 132, 93, 234, 127, 162, 21, 54, 103, 67, 109,
];
struct Outline<'a> {
    v: &'a View,
    origin: P,
    u: P,
    h: f64,
    widths: [f64; 7],
    test: Vec<(usize, usize)>,
}
fn section(p: &[P], edges: &[(usize, usize)], z: f64) -> Result<f64> {
    let (mut l, mut r) = (f64::INFINITY, f64::NEG_INFINITY);
    for &(a, b) in edges {
        let (a, b) = (p[a], p[b]);
        if (a.y > z) != (b.y > z) {
            let x = a.x + (z - a.y) * (b.x - a.x) / (b.y - a.y);
            l = l.min(x);
            r = r.max(x)
        }
    }
    if !l.is_finite() {
        return Err("Keep your chin and cheeks visible");
    }
    Ok(r - l)
}
fn relative(p: P, origin: P, u: P) -> P {
    let v = p - origin;
    P::new(v.dot(&u), u.x * v.y - u.y * v.x)
}
impl<'a> Outline<'a> {
    fn new(m: &Model, v: &'a View) -> Result<Self> {
        let src = &v.face.xy;
        let at = |i: usize| P::from(src[i]);
        let origin = [33, 133, 362, 263].map(at).iter().copied().sum::<P>() / 4.;
        let u = (at(263) - at(33)).normalize();
        let h = relative(at(152), origin, u).y;
        let p = OVAL.map(|i| relative(at(i), origin, u));
        let edges: [_; 36] = std::array::from_fn(|i| (i, (i + 1) % 36));
        let mut widths = [0.; 7];
        for (w, y) in widths.iter_mut().zip(LEVELS) {
            *w = section(&p, &edges, h * y)?;
        }
        let test: Vec<_> = m
            .idx
            .iter()
            .copied()
            .enumerate()
            .filter(|&(i, j)| v.obs.good(i, 0.015) && m.skin(j) && !m.anchor(j))
            .collect();
        validate(&widths, h, test.len())?;
        Ok(Self {
            v,
            origin,
            u,
            h,
            widths,
            test,
        })
    }
    fn camera(&self, m: &Model, shape: &[f32], lens: f64) -> Result<Camera> {
        register(m, &self.v.obs, shape, &self.v.delta, lens)
    }
    fn evaluate(&self, m: &Model, shape: &[f32], lens: f64) -> Result<Residual> {
        let camera = self.camera(m, shape, lens)?;
        let uv = |i| camera.project(xyz(shape, i) + xyz(&self.v.delta, i));
        let points = (0..N / 3)
            .map(|i| relative(uv(i), self.origin, self.u))
            .collect::<Vec<_>>();
        let mut widths = [0.; 7];
        for (i, y) in LEVELS.iter().enumerate() {
            widths[i] = 100. * (section(&points, &m.edges, self.h * y)? / self.widths[i] - 1.);
        }
        let scale = 100. / self.v.obs.span();
        let errors = self
            .test
            .iter()
            .map(|&(i, j)| (uv(j) - P::from(self.v.obs.points[i])) * scale)
            .collect();
        Ok(Residual { widths, errors })
    }
    fn packet(&self, m: &Model, shape: &[f32], lens: f64) -> Result<String> {
        let mut out = self.camera(m, shape, lens)?.packet();
        out.extend([1., 0., 0., 0., 1., 0., 0., 0., 1.]);
        out.extend(&self.v.pred.rot[18..]);
        out.extend(&self.v.delta);
        Ok(encode(&out))
    }
}
fn validate(widths: &[f64], height: f64, n: usize) -> Result<()> {
    if n < 60 || height < 60. || widths.iter().any(|w| !(0.35..=1.8).contains(&(w / height))) {
        return Err("Keep both cheeks and chin clearly in frame");
    }
    Ok(())
}
struct Residual {
    widths: [f64; 7],
    errors: Vec<P>,
}
impl Residual {
    fn score(&self) -> [f64; 3] {
        [
            self.widths[1].abs(),
            self.widths[5].abs(),
            self.errors.iter().map(P::norm).sum::<f64>() / self.errors.len() as f64,
        ]
    }
}
struct Batch<'a> {
    m: &'a Model,
    frames: Vec<Outline<'a>>,
}
impl Batch<'_> {
    fn evaluate(&self, s: &[f32], lens: f64) -> Result<Vec<Residual>> {
        self.frames[..5]
            .iter()
            .map(|o| o.evaluate(self.m, s, lens))
            .collect()
    }
    fn lens(&self, s: &[f32], start: f64) -> Result<f64> {
        let mut best = (f64::INFINITY, start);
        for f in std::iter::once(start).chain((0..19).map(|i| 1. + i as f64 / 32.)) {
            let data = self.evaluate(s, f)?;
            let widths = data.iter().flat_map(|r| r.widths.map(f64::abs)).collect();
            let e = data
                .iter()
                .flat_map(|r| r.errors.iter())
                .map(P::norm)
                .collect::<Vec<_>>();
            let score = median(widths)
                + 4. * e.iter().sum::<f64>() / e.len() as f64
                + 10. * (f / start).ln().powi(2);
            if score < best.0 {
                best = (score, f)
            }
        }
        Ok(best.1)
    }
    fn candidate(&self, s: &[f32], f: f64) -> Result<Vec<f32>> {
        let data = self.evaluate(s, f)?;
        let use_width = (0..7).filter(|&i| consistent(&data, i)).collect::<Vec<_>>();
        if use_width.is_empty() {
            return Ok(s.to_vec());
        }
        let y = vector(&data, &use_width);
        let mut j = DMatrix::zeros(y.len(), 20);
        for i in 0..20 {
            let mut probe = s.to_vec();
            add(&mut probe, self.m.mode(i), 0.04);
            let diff = vector(&self.evaluate(&probe, f)?, &use_width) - &y;
            j.set_column(i, &(diff / 0.04));
        }
        let x = fit(j, y)?;
        let mut delta = self.m.shape(&x);
        for (v, t) in delta.iter_mut().zip(&self.m.data) {
            *v -= t
        }
        let scale = limit(self.m, &delta);
        let mut result = s.to_vec();
        add(&mut result, &delta, scale);
        Ok(result)
    }
    fn review(&self, options: [(&[f32], f64); 3]) -> Result<Value> {
        let mut scores = [[[0.; 3]; 2]; 3];
        let mut packets = [Vec::new(), Vec::new()];
        for (i, (shape, lens)) in options.iter().enumerate() {
            for (j, o) in self.frames[5..].iter().enumerate() {
                scores[i][j] = o.evaluate(self.m, shape, *lens)?.score();
                packets[j].push(o.packet(self.m, shape, *lens)?);
            }
        }
        if scores[0].iter().any(|s| s[2] > 3. || s[0].max(s[1]) > 25.) {
            return Err(
                "Unreliable check views. Confirm this is your fit and try again in even light.",
            );
        }
        let (choice, reason) = decision(&scores, options[2].0 != options[0].0);
        Ok(
            json!({"choice":choice,"reason":reason,"scores":scores,"packets":packets,"shape":encode(options[2].0),"lens":options[1].1}),
        )
    }
}
fn encode(values: &[f32]) -> String {
    STANDARD.encode(bytemuck::cast_slice(values))
}
fn add(values: &mut [f32], basis: &[f32], weight: f32) {
    for (v, b) in values.iter_mut().zip(basis) {
        *v += b * weight
    }
}
fn consistent(data: &[Residual], k: usize) -> bool {
    let values: Vec<_> = data.iter().map(|r| r.widths[k]).collect();
    let med = median(values.clone());
    med.abs() > 1. && values.iter().filter(|x| **x * med > 0.).count() >= 4
}
fn vector(data: &[Residual], sections: &[usize]) -> DVector<f64> {
    let mut values = Vec::new();
    for row in data {
        values.extend(sections.iter().map(|&i| row.widths[i] / 3.));
        for e in &row.errors {
            values.extend([e.x * 0.25, e.y * 0.25])
        }
    }
    DVector::from_vec(values)
}
fn fit(j: DMatrix<f64>, y: DVector<f64>) -> Result<Vec<f32>> {
    let mut jt = j.transpose();
    for (mut col, v) in jt.column_iter_mut().zip(y.iter()) {
        col /= (1. + (v / 1.5).powi(2)).sqrt();
    }
    let h = &jt * j + DMatrix::identity(20, 20) * 12.;
    let x = h.cholesky().ok_or("Unstable fit")?.solve(&(-jt * y));
    Ok(x.iter().map(|v| *v as f32).collect())
}
fn limit(m: &Model, d: &[f32]) -> f32 {
    let (mut max, mut sum, mut count) = (0f64, 0f64, 0.);
    for i in 0..N / 3 {
        let length = xyz(d, i).norm();
        max = max.max(length);
        if m.groups[N / 3 + i] > 0.5 {
            sum += length * length;
            count += 1.;
        }
    }
    (0.0015 / (sum / count).sqrt()).min(0.004 / max).min(1.) as f32
}
type Scores = [[[f64; 3]; 2]; 3];
fn compare(s: &Scores, i: usize, j: usize) -> Result<()> {
    let mut gain = false;
    let mut total = 0.;
    for k in 0..3 {
        let a = s[i][0][k] - s[j][0][k];
        let b = s[i][1][k] - s[j][1][k];
        let d = (a + b) / 2.;
        let tolerance = [0.25, 0.35, 0.025][k];
        if d > tolerance || a.max(b) > [0.75, 1., 0.06][k] {
            return Err([
                "cheek error increased",
                "jaw error increased",
                "landmark error increased",
            ][k]);
        }
        gain |= d < -tolerance;
        total += d * [1., 1., 8.][k];
    }
    if !gain || total > -0.2 {
        return Err("the gain was too small");
    }
    Ok(())
}
fn decision(scores: &Scores, changed: bool) -> (usize, String) {
    let shape = if changed {
        compare(scores, 2, 0).and_then(|_| compare(scores, 2, 1))
    } else {
        Err("the outline mismatch was inconsistent")
    };
    match (shape,compare(scores,1,0)){
 (Ok(()),_) =>(2,"The shared shape passed both regional checks against the original and camera-only fits.".into()),
 (Err(reason),Ok(()))=>(1,format!("Keep the shape. The camera improved alignment. Shape declined because {reason}.")),
 (Err(reason),Err(camera))=>(0,format!("Keep your fit. Camera declined because {camera}. Shape declined because {reason}.")),
 }
}
pub fn solve(m: &Model, frames: &[View], initial: &[f32]) -> Result<Value> {
    if initial.len() != REST + 1
        || !(1.0..=1.6).contains(&initial[0])
        || !initial.iter().all(|v| v.is_finite())
    {
        return Err("Invalid starting fit");
    }
    let start = initial[0] as f64;
    let s = &initial[1..];
    let batch = Batch {
        m,
        frames: frames
            .iter()
            .map(|v| Outline::new(m, v))
            .collect::<Result<_>>()?,
    };
    let f = batch.lens(s, start)?;
    let candidate = batch.candidate(s, f)?;
    batch.review([(s, start), (s, f), (&candidate, f)])
}
