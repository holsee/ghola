//! Perspective alignment and regularized multiview identity estimation.
use super::*;
use nalgebra::{DMatrix, DVector, Matrix3, Rotation3, SMatrix, SVector, Vector2, Vector3};
pub type V = Vector3<f64>;
pub type P = Vector2<f64>;
type J = SMatrix<f64, 2, 3>;
type PoseJac = SMatrix<f64, 2, 6>;
pub fn xyz(values: &[f32], i: usize) -> V {
    V::from_fn(|j, _| values[i * 3 + j] as f64)
}
pub struct View {
    pub obs: Observation,
    pub face: Face,
    pub pred: Prediction,
    pub delta: Vec<f32>,
    pub angles: [f64; 2],
}
impl Observation {
    pub fn max(&self) -> f64 {
        self.size[0].max(self.size[1])
    }
    pub fn good(&self, i: usize, cut: f64) -> bool {
        let [x, y] = self.points[i];
        x > 0.
            && x < self.size[0]
            && y > 0.
            && y < self.size[1]
            && self.var[i] < (cut * self.max()).powi(2)
    }
    pub fn span(&self) -> f64 {
        let p: Vec<_> = self
            .points
            .iter()
            .enumerate()
            .filter(|(i, _)| self.good(*i, 0.015))
            .map(|(_, p)| *p)
            .collect();
        let (l, h) = bounds(&p);
        (h[0] - l[0]).hypot(h[1] - l[1])
    }
}
impl Model {
    pub fn skin(&self, i: usize) -> bool {
        self.groups[N / 3 + i] > 0.5 && self.data[i * 3 + 1] > 0.17
    }
    pub fn anchor(&self, i: usize) -> bool {
        self.skin(i) && self.data[i * 3].abs() < 0.05 && self.data[i * 3 + 1] > 0.21
    }
}
pub struct Camera {
    r: Matrix3<f64>,
    t: V,
    f: f64,
    center: P,
}
pub struct Match {
    pub pt: V,
    pub pixel: P,
    pub id: usize,
    pub index: usize,
}
pub fn matches(
    m: &Model,
    o: &Observation,
    shape: &[f32],
    delta: &[f32],
    cut: f64,
    select: impl Fn(usize, usize) -> bool,
) -> Vec<Match> {
    m.idx
        .iter()
        .enumerate()
        .filter(|&(i, &j)| o.good(i, cut) && select(i, j))
        .map(|(i, &j)| Match {
            pt: xyz(shape, j) + xyz(delta, j),
            pixel: P::from(o.points[i]),
            id: j,
            index: i,
        })
        .collect()
}
impl Camera {
    fn initial(set: &[Match], o: &Observation, lens: f64) -> Self {
        let n = set.len() as f64;
        let mean = set.iter().map(|a| a.pt).sum::<V>() / n;
        let image = set.iter().map(|a| a.pixel).sum::<P>() / n;
        let a = set
            .iter()
            .map(|a| (a.pt - mean).xy().norm_squared())
            .sum::<f64>();
        let b = set
            .iter()
            .map(|a| (a.pixel - image).norm_squared())
            .sum::<f64>();
        let r = Matrix3::from_diagonal(&V::new(1., -1., -1.));
        let f = lens * o.max();
        let center = P::from(o.size) * 0.5;
        let z = f * (a / b).sqrt();
        let t = ((image - center) * (z / f)).push(z) - r * mean;
        Self { r, t, f, center }
    }
    fn camera(&self, v: V) -> V {
        self.r * v + self.t
    }
    pub fn project(&self, v: V) -> P {
        let p = self.camera(v);
        self.center + p.xy() * (self.f / p.z)
    }
    fn jac(&self, v: V) -> (J, PoseJac) {
        let a = self.r * v;
        let p = a + self.t;
        let j = J::new(1., 0., -p.x / p.z, 0., 1., -p.y / p.z) * (self.f / p.z);
        let mut pose = PoseJac::zeros();
        pose.fixed_columns_mut::<3>(0)
            .copy_from(&(-j * a.cross_matrix()));
        pose.fixed_columns_mut::<3>(3).copy_from(&j);
        (j * self.r, pose)
    }
    fn update(&mut self, set: &[Match]) -> Result<f64> {
        let mut h = SMatrix::<f64, 6, 6>::identity() * 1e-6;
        let mut g = SVector::<f64, 6>::zeros();
        for a in set {
            let (_, j) = self.jac(a.pt);
            h += j.transpose() * j;
            g += j.transpose() * (a.pixel - self.project(a.pt));
        }
        let d = h.cholesky().ok_or("Pose estimate failed")?.solve(&g);
        self.r = Rotation3::new(d.fixed_rows::<3>(0).into_owned()) * self.r;
        self.t += d.fixed_rows::<3>(3);
        Ok(d.norm())
    }
    pub fn solve(set: &[Match], o: &Observation, lens: f64) -> Result<Self> {
        if set.len() < 40 {
            return Err("Keep your face visible");
        }
        let mut c = Self::initial(set, o, lens);
        for _ in 0..18 {
            if c.update(set)? < 1e-8 {
                break;
            }
        }
        let errors = set
            .iter()
            .map(|a| (c.project(a.pt) - a.pixel).norm())
            .collect();
        if !c.t.z.is_finite()
            || set.iter().any(|a| c.camera(a.pt).z < 0.04)
            || median(errors) > 0.04 * o.max()
        {
            return Err("Tracking lost");
        }
        Ok(c)
    }
    pub fn packet(&self) -> Vec<f32> {
        let mut values = self.r.transpose().as_slice().to_vec();
        values.extend(self.t.iter());
        values.push(self.f);
        values.into_iter().map(|x| x as f32).collect()
    }
}
pub fn register(
    m: &Model,
    o: &Observation,
    shape: &[f32],
    delta: &[f32],
    lens: f64,
) -> Result<Camera> {
    let set = matches(m, o, shape, delta, 0.015, |_, j| m.anchor(j));
    if set.len() < 80 {
        return Err("Keep your face visible");
    }
    Camera::solve(&set, o, lens)
}
fn check_error(m: &Model, v: &View, id: &[f32]) -> Result<f64> {
    let shape = m.shape(id);
    let set = matches(m, &v.obs, &shape, &v.delta, 0.015, |i, _| i % 2 == 0);
    let camera = Camera::solve(&set, &v.obs, 1.25)?;
    let test = matches(m, &v.obs, &shape, &v.delta, 0.015, |i, _| i % 2 == 1);
    if test.len() < 40 {
        return Err("Too few confident landmarks");
    }
    let err = test
        .iter()
        .map(|a| (camera.project(a.pt) - a.pixel).norm())
        .sum::<f64>();
    Ok(100. * err / test.len() as f64 / v.obs.span())
}
pub fn precision(m: &Model, frames: &[View]) -> Result<Value> {
    let train = &frames[..5];
    let a = &frames[0].pred.id;
    let seed = (0..ID)
        .map(|i| median(train.iter().map(|v| v.pred.id[i] as f64).collect()) as f32)
        .collect::<Vec<_>>();
    let b = refine(m, &seed, train)?;
    let mut rows = Vec::new();
    let (mut instant, mut precision) = (0., 0.);
    for v in &frames[5..] {
        let (x, y) = (check_error(m, v, a)?, check_error(m, v, &b)?);
        let n = (1..v.obs.points.len())
            .step_by(2)
            .filter(|i| v.obs.good(*i, 0.015))
            .count();
        rows.push(json!([x, y, n]));
        instant += x / 2.;
        precision += y / 2.;
    }
    let gap = median(train.iter().map(|v| v.face.gap()).collect()).clamp(0., 0.01);
    Ok(
        json!({"pair":[a,b],"baseline":gap,"metrics":{"instant":instant,"precision":precision,"frames":rows,"change":precision-instant,"relative":(precision/instant-1.)*100.}}),
    )
}
// The first 100 modes are shared across views. Expression offsets and pose
// are nuisance variables eliminated separately for each camera.
const SHARED: usize = 100;
struct Design {
    points: Vec<Match>,
    basis: Vec<Vec<V>>,
    offset: DVector<f64>,
}
impl Design {
    fn new(m: &Model, v: &View, shape: &[f32]) -> Result<Self> {
        let points = matches(m, &v.obs, shape, &v.delta, 0.025, |_, j| m.skin(j));
        if points.len() < 180 {
            return Err("Move closer and keep your whole face visible.");
        }
        let modes = (0..SHARED).chain((0..12).chain(100..112).chain(200..230).map(|i| ID + i));
        let basis = modes
            .map(|k| points.iter().map(|a| xyz(m.mode(k), a.id)).collect())
            .collect();
        Ok(Self {
            points,
            basis,
            offset: DVector::zeros(54),
        })
    }
    fn position(&self, i: usize, x: &DVector<f64>) -> V {
        self.points[i].pt
            + self
                .basis
                .iter()
                .zip(x.iter().chain(self.offset.iter()))
                .map(|(mode, &coeff)| mode[i] * coeff)
                .sum::<V>()
    }
    fn equations(&self, v: &View, x: &DVector<f64>) -> Result<(DMatrix<f64>, DVector<f64>)> {
        let points = self
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| Match {
                pt: self.position(i, x),
                ..*p
            })
            .collect::<Vec<_>>();
        let c = Camera::solve(&points, &v.obs, 1.25)?;
        let mut a = DMatrix::zeros(2 * points.len(), 160);
        let mut b = DVector::zeros(a.nrows());
        for (i, p) in points.iter().enumerate() {
            let (j, pose) = c.jac(p.pt);
            let residual = p.pixel - c.project(p.pt);
            let w = weight(p, residual.norm(), v.obs.var[p.index]);
            for (k, mode) in self.basis.iter().enumerate() {
                a.fixed_view_mut::<2, 1>(2 * i, k)
                    .copy_from(&(j * mode[i] * w));
            }
            a.fixed_view_mut::<2, 6>(2 * i, 154).copy_from(&(pose * w));
            b.fixed_rows_mut::<2>(2 * i).copy_from(&(residual * w));
        }
        let mut h = a.transpose() * &a;
        let mut rhs = a.transpose() * b;
        for i in 0..54 {
            h[(SHARED + i, SHARED + i)] += 2.;
            rhs[SHARED + i] -= 2. * self.offset[i];
        }
        Ok((h, rhs))
    }
}
fn weight(p: &Match, error: f64, var: f64) -> f64 {
    let s = var.max(0.5).sqrt();
    let cheek = if p.pt.x.abs() > 0.04 && p.pt.y < 0.305 {
        2.5
    } else {
        1.
    };
    (cheek / (1. + (error / (3. * s)).powi(2)).sqrt()).sqrt() / s
}
fn iterate(views: &[View], designs: &mut [Design], x: &mut DVector<f64>) -> Result<()> {
    let mut h = DMatrix::identity(SHARED, SHARED) * 4.;
    let mut rhs = -4. * &*x;
    let mut local = Vec::new();
    for (v, d) in views.iter().zip(designs.iter()) {
        let (a, b) = d.equations(v, x)?;
        let q = a
            .view((SHARED, SHARED), (60, 60))
            .into_owned()
            .cholesky()
            .ok_or("Unstable camera")?;
        let cross = a.view((0, SHARED), (SHARED, 60));
        let p = q.solve(&cross.transpose());
        let u = q.solve(&b.rows(SHARED, 60));
        h += a.view((0, 0), (SHARED, SHARED)) - cross * &p;
        rhs += b.rows(0, SHARED) - cross * &u;
        local.push((p, u));
    }
    let step = h.cholesky().ok_or("Unstable fit")?.solve(&rhs);
    *x += &step * 0.8;
    for ((p, u), d) in local.into_iter().zip(designs) {
        d.offset += (u - p * &step).rows(0, 54) * 0.8;
    }
    Ok(())
}
pub fn refine(m: &Model, id: &[f32], views: &[View]) -> Result<Vec<f32>> {
    let shape = m.shape(id);
    let mut designs = views
        .iter()
        .map(|v| Design::new(m, v, &shape))
        .collect::<Result<Vec<_>>>()?;
    let mut x = DVector::zeros(SHARED);
    for _ in 0..5 {
        iterate(views, &mut designs, &mut x)?;
    }
    let mut result = id.to_vec();
    for (a, d) in result.iter_mut().zip(x.iter()) {
        *a += d.clamp(-2., 2.) as f32
    }
    if !result.iter().all(|x| x.is_finite()) {
        return Err("Unstable fit");
    }
    Ok(result)
}
