use super::{geometry::View, *};
use std::time::Instant;
const POSES: [[f64; 4]; 7] = [
    [0., 0., 10., 12.],
    [20., 0., 9., 8.],
    [-20., 0., 9., 8.],
    [0., -15., 9., 8.],
    [0., 15., 9., 8.],
    [15., 12., 8., 6.],
    [-15., -12., 8., 6.],
];
const MINIMUM: [f64; 5] = [0.25, 0.20, 0.22, 0.28, 0.15];
const ACTIONS: [&str; 5] = [
    "Smile a little wider",
    "Open your jaw a little more",
    "Purse your lips more",
    "Close both eyes",
    "Raise your eyebrows a little higher",
];
fn horizontal(x: f64, dx: f64, w: f64) -> String {
    if x == 0. {
        return "Face straight ahead".into();
    }
    if x * dx > 0. {
        return "Ease back toward centre".into();
    }
    let prefix = if dx.abs() - w <= 6. {
        "Turn a little further to your "
    } else {
        "Turn to your "
    };
    format!("{prefix}{}", if dx < 0. { "left" } else { "right" })
}
fn vertical(y: f64, dy: f64, h: f64) -> String {
    let prefix = if dy > 0. { "Lift" } else { "Lower" };
    let extra = if dy.abs() - h > 6. {
        ""
    } else if y == 0. || y * dy > 0. {
        " a little"
    } else {
        " a little more"
    };
    format!("{prefix} your chin{extra}")
}
fn direction([x, y, w, h]: [f64; 4], [yaw, pitch]: [f64; 2]) -> Option<String> {
    let (dx, dy) = (yaw - x, pitch - y);
    if dx.abs() <= w && dy.abs() <= h {
        return None;
    }
    Some(if dx.abs() / w >= dy.abs() / h {
        horizontal(x, dx, w)
    } else {
        vertical(y, dy, h)
    })
}
fn neutral(face: &Face) -> Result<()> {
    let b = &face.b;
    if b[9].max(b[10]) > 0.46 {
        return Err("Open both eyes");
    }
    if b[25] > 0.19 || b[44].max(b[45]) > 0.48 || b[38] > 0.55 {
        return Err("Relax your mouth");
    }
    Ok(())
}
fn distinct(
    frames: impl Iterator<Item = [f64; 2]>,
    target: [f64; 4],
    [yaw, pitch]: [f64; 2],
) -> Result<()> {
    for [a, b] in frames {
        if (yaw - a).hypot(pitch - b) >= 7. {
            continue;
        }
        if (target[0] - a).abs() > (target[1] - b).abs() {
            return Err(if target[0] > a {
                "Turn a little left for a distinct view"
            } else {
                "Turn a little right for a distinct view"
            });
        }
        return Err(if target[1] < b {
            "Lift your chin for a distinct view"
        } else {
            "Lower your chin for a distinct view"
        });
    }
    Ok(())
}
fn mean(b: &[f32], group: &[usize]) -> f64 {
    group.iter().map(|&i| b[i] as f64).sum::<f64>() / group.len() as f64
}
fn gain(k: usize, b: &[f32], neutral: &[f32], info: &mut Value) -> Result<Value> {
    let floor = mean(neutral, CHANNELS[k]);
    let span = mean(b, CHANNELS[k]) - floor;
    info["strength"] = json!([span, MINIMUM[k]]);
    if span < MINIMUM[k] {
        return Err(ACTIONS[k]);
    }
    Ok(json!([
        floor,
        ([0.85, 0.65, 0.78, 0.90, 0.70][k] / span).clamp(0.7, 1.6)
    ]))
}
fn quality(crop: &[u8]) -> (f64, f64) {
    let gray = crop
        .chunks_exact(3)
        .map(|c| c[0] as f64 * 0.299 + c[1] as f64 * 0.587 + c[2] as f64 * 0.114)
        .collect::<Vec<_>>();
    let mut total = 0.;
    for i in 252..gray.len() - 252 {
        if i % 252 > 0 && i % 252 < 251 {
            total +=
                (gray[i - 252] + gray[i + 252] + gray[i - 1] + gray[i + 1] - 4. * gray[i]).powi(2);
        }
    }
    (gray.iter().sum::<f64>() / gray.len() as f64, total / 62500.)
}
pub fn forward(face: &Face, crop: &[u8]) -> Result<()> {
    let [pitch, yaw, _] = face.angles();
    if pitch.abs() > 22. || yaw.abs() > 24. {
        return Err("Face forward for the fit, then turn freely.");
    }
    if quality(crop).1 < 12. {
        return Err("Move closer and hold still for a sharper fit.");
    }
    Ok(())
}
fn validate_crop(crop: &[u8]) -> Result<()> {
    let (luma, sharp) = quality(crop);
    if !(38.0..223.0).contains(&luma) {
        return Err("Try more even lighting");
    }
    if sharp < 14. {
        return Err("Hold still and check focus");
    }
    Ok(())
}
fn visible(o: &Observation) -> Result<()> {
    let p = o
        .points
        .iter()
        .enumerate()
        .filter(|(i, _)| o.var[*i] < (o.max() * 0.015).powi(2))
        .map(|(_, p)| *p)
        .collect::<Vec<_>>();
    if p.len() < 270 {
        return Err("Move closer and keep your features visible");
    }
    let (lo, hi) = bounds(&p);
    if (hi[0] - lo[0]).max(hi[1] - lo[1]) < o.size[0].min(o.size[1]) * 0.28 {
        return Err("Move closer");
    }
    for i in 0..2 {
        if p.iter().filter(|q| q[i] < 0. || q[i] >= o.size[i]).count() > 100 {
            return Err("Move back to show your whole face");
        }
        let center = median(p.iter().map(|q| q[i]).collect()) / o.size[i];
        if (center - 0.5).abs() > 0.21 {
            return Err("Move toward the center");
        }
    }
    Ok(())
}
#[derive(Default)]
struct Hold(Vec<(Instant, [f64; 2])>);
impl Hold {
    fn progress(&mut self, xy: [f64; 2], t: Instant) -> f64 {
        let stale = self
            .0
            .last()
            .is_some_and(|(last, _)| t.duration_since(*last).as_secs_f64() > 1.5);
        if stale
            || self
                .0
                .iter()
                .any(|(_, p)| (p[0] - xy[0]).hypot(p[1] - xy[1]) > 6.)
        {
            self.0.clear()
        }
        self.0.push((t, xy));
        (self.0.len() as f64 / 5.).min((t.duration_since(self.0[0].0).as_secs_f64() + 0.15) / 0.85)
    }
}
#[derive(Default)]
pub struct Session {
    pub initial: Option<Vec<f32>>,
    frames: Vec<View>,
    hold: Hold,
    ranges: Vec<Value>,
}
impl Session {
    pub fn step(&self) -> usize {
        self.frames.len() + self.ranges.len()
    }
    pub fn complete(&self) -> bool {
        self.step() == if self.initial.is_some() { 7 } else { 12 }
    }
    pub fn skip(&mut self) -> Value {
        self.ranges.push(Value::Null);
        json!({"step":self.step(),"captured":false})
    }
    pub fn submit(&mut self, e: &mut Engine, data: &[u8]) -> Value {
        let mut info = json!({});
        if let Err(msg) = self.inspect(e, data, &mut info) {
            if msg != "Hold still" {
                self.hold = Hold::default();
            }
            if info.get("hint").is_none() {
                info["hint"] = json!(msg);
            }
        } else {
            self.hold = Hold::default();
            info["step"] = json!(self.step());
            info["captured"] = json!(true)
        }
        info
    }
    fn inspect(&mut self, e: &mut Engine, data: &[u8], info: &mut Value) -> Result<()> {
        let f = Frame::decode(data)?;
        let face = e.detect(&f, true)?;
        let crop = f.resample(&face.crop(252), true);
        validate_crop(&crop)?;
        let obs = e.observe(&f, &face);
        visible(&obs)?;
        let angles = self.angles(&face, &obs)?;
        let target = POSES
            .get(self.step())
            .copied()
            .unwrap_or([0., 0., 14., 13.]);
        *info = json!({"turn":[-angles[0],-target[0],target[2]],"tilt":[angles[1],target[1],target[3]]});
        if let Some(hint) = direction(target, angles) {
            info["hint"] = json!(hint);
            return Err("direction");
        }
        self.accept(e, face, crop, obs, angles, info)
    }
    fn angles(&self, face: &Face, o: &Observation) -> Result<[f64; 2]> {
        let [p, y, r] = face.angles();
        if r.abs() > 16. {
            return Err("Keep your head upright");
        }
        if let Some(first) = self.frames.first() {
            if first.obs.size != o.size {
                return Err("Camera size changed. Restart capture.");
            }
            let [pitch, yaw, _] = first.face.angles();
            return Ok([y - yaw, p - pitch]);
        }
        Ok([y, p])
    }
    fn accept(
        &mut self,
        e: &mut Engine,
        face: Face,
        crop: Vec<u8>,
        obs: Observation,
        angles: [f64; 2],
        info: &mut Value,
    ) -> Result<()> {
        if self.step() >= 7 {
            let r = gain(self.step() - 7, &face.b, &self.frames[0].face.b, info)?;
            self.ranges.push(r);
            return Ok(());
        }
        neutral(&face)?;
        distinct(
            self.frames.iter().map(|v| v.angles),
            POSES[self.step()],
            angles,
        )?;
        let fraction = self.hold.progress(angles, Instant::now());
        if fraction < 1. {
            info["hold"] = json!((fraction * 100.).round().min(99.));
            info["ready"] = json!(true);
            return Err("Hold still");
        }
        let pred = e.infer(&crop);
        let delta = e.model.delta(&pred.expr);
        let angles = if self.frames.is_empty() {
            [0.; 2]
        } else {
            angles
        };
        self.frames.push(View {
            face,
            pred,
            obs,
            angles,
            delta,
        });
        Ok(())
    }
    pub fn finish(&self, m: &Model) -> Result<Value> {
        if let Some(s) = &self.initial {
            return Ok(json!({"refinement":auto::solve(m,&self.frames,s)?}));
        }
        let mut result = geometry::precision(m, &self.frames)?;
        result["ranges"] = json!(self.ranges);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pose_boundaries() {
        for target @ [x, y, w, h] in POSES {
            for point in [[x, y], [x + w, y + h], [x - w, y - h]] {
                assert_eq!(direction(target, point), None)
            }
            for point in [
                [x + w + 0.01, y],
                [x - w - 0.01, y],
                [x, y + h + 0.01],
                [x, y - h - 0.01],
            ] {
                assert!(direction(target, point).is_some())
            }
        }
    }
    #[test]
    fn repeated_views() {
        for (i, word) in [(1, "left"), (2, "right"), (3, "Lift"), (4, "Lower")] {
            let err = distinct(std::iter::once([0., 0.]), POSES[i], [1., 2.]).unwrap_err();
            assert!(err.contains(word));
        }
    }
    #[test]
    fn stability() {
        let start = Instant::now();
        let mut hold = Hold::default();
        for i in 0..5 {
            let p = hold.progress([0., 0.], start + std::time::Duration::from_millis(i * 200));
            assert_eq!(p >= 1., i == 4)
        }
        assert!(hold.progress([7., 0.], start + std::time::Duration::from_secs(1)) < 0.2);
        assert!(hold.progress([7., 0.], start + std::time::Duration::from_secs(3)) < 0.2);
    }
    #[test]
    fn optional_expression() {
        let mut s = Session::default();
        assert_eq!(s.skip()["step"], 1);
        assert!(gain(0, &[0.; 52], &[0.; 52], &mut json!({})).is_err());
    }
}
