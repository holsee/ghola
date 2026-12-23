use super::*;
pub struct Packet(pub Vec<f32>, pub Option<f64>);
pub struct Options {
    pub driver: String,
    pub ranges: Value,
    pub strength: f32,
    pub lens: f64,
}
impl Engine {
    pub fn fit(&mut self, f: &Frame, face: Face, camera: bool) -> Result<Vec<f32>> {
        let crop = f.resample(&face.crop(252), true);
        if camera {
            guide::forward(&face, &crop)?;
        }
        let pred = self.infer(&crop);
        if !camera {
            return Ok(self.model.packet(&pred.id, &pred.expr, &pred.rot));
        }
        let obs = self.observe(f, &face);
        let delta = self.model.delta(&pred.expr);
        let view = geometry::View {
            face,
            obs,
            pred,
            delta,
            angles: [0.; 2],
        };
        let id = geometry::refine(&self.model, &view.pred.id, std::slice::from_ref(&view))?;
        Ok(self.model.packet(&id, &view.pred.expr, &view.pred.rot))
    }
    pub fn drive(
        &mut self,
        path: &str,
        frame: &Frame,
        face: &Face,
        ranges: &Value,
    ) -> Result<Packet> {
        match path {
            "/track" => Ok(Packet(self.model.fast(face, ranges), Some(face.gap()))),
            "/regress" => {
                let p = self.infer(&frame.resample(&face.crop(252), true));
                let mut out = vec![0.; 27];
                ghola::camera_pose(&p.rot, &mut out);
                out.extend(self.model.delta(&p.expr));
                self.mark("mesh");
                Ok(Packet(out, None))
            }
            _ => Err("Invalid driver"),
        }
    }
    fn overlay(&mut self, data: &[u8], opts: Options) -> Result<Packet> {
        if data.len() <= 4 * N
            || !(0.0..=1.).contains(&opts.strength)
            || !(1.0..=1.6).contains(&opts.lens)
        {
            return Err("Invalid camera input");
        }
        let (base, bytes) = data.split_at(4 * N);
        let mesh = floats(base);
        if mesh.iter().any(|v| !v.is_finite() || v.abs() > 2.) {
            return Err("Invalid mesh");
        }
        let f = Frame::decode(bytes)?;
        let face = self.detect(&f, true)?;
        let Packet(packet, gap) = self.drive(&opts.driver, &f, &face, &opts.ranges)?;
        let obs = self.observe(&f, &face);
        let delta = packet[27..]
            .iter()
            .map(|x| x * opts.strength)
            .collect::<Vec<_>>();
        let mut result = geometry::register(&self.model, &obs, &mesh, &delta, opts.lens)?.packet();
        result.extend(packet);
        Ok(Packet(result, gap))
    }
    pub fn request(&mut self, path: &str, data: &[u8], options: Options) -> Result<Packet> {
        match path {
            "/shape" => self.neutral(data),
            "/overlay" => self.overlay(data, options),
            "/fit" | "/camera-fit" | "/regress" | "/track" => {
                self.process(path, data, &options.ranges)
            }
            _ => self.sample(path),
        }
    }
    fn process(&mut self, path: &str, data: &[u8], ranges: &Value) -> Result<Packet> {
        let f = Frame::decode(data)?;
        self.mark("decode");
        let face = self.detect(&f, false)?;
        self.mark("detect");
        if path.ends_with("fit") {
            return Ok(Packet(self.fit(&f, face, path == "/camera-fit")?, None));
        }
        self.drive(path, &f, &face, ranges)
    }
    fn neutral(&self, data: &[u8]) -> Result<Packet> {
        let id = floats(data);
        if data.len() != 4 * ID || id.iter().any(|x| !x.is_finite() || x.abs() > 40.) {
            return Err("Invalid profile");
        }
        let mut values = self.model.shape(&id);
        values.resize(ghola::PACKET, 0.);
        for i in 0..3 {
            for j in 0..3 {
                values[REST + i * 9 + j * 4] = 1.
            }
        }
        Ok(Packet(values, None))
    }
    fn sample(&self, path: &str) -> Result<Packet> {
        let parts = path.trim_start_matches('/').split('/').collect::<Vec<_>>();
        match parts.as_slice() {
            ["sample", id @ ("1" | "2" | "3" | "4")] => {
                let x = read(&format!("image{id}"));
                Ok(Packet(
                    self.model.packet(&x[..ID], &x[ID..636], &x[636..]),
                    None,
                ))
            }
            ["motion", id @ ("1" | "2" | "3" | "4"), frame] => {
                let data = read(&format!("clip{id}"));
                let n = data.len() / 428;
                let k = frame.parse::<usize>().map_err(|_| "Bad frame")? % n;
                let (p, r) = (n * 383 + 9 * k, n * 392 + 36 * k + 18);
                let mut result = data[p..p + 9].to_vec();
                result.extend(&data[r..r + 18]);
                result.extend(self.model.delta(&data[383 * k..383 * k + 383]));
                Ok(Packet(result, None))
            }
            _ => Err("Unknown sample"),
        }
    }
}
