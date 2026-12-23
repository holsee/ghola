//! Offline topology, graph-based lip contact, and synthetic motion cache.
use super::{
    geometry::{xyz, V},
    *,
};
use std::{
    collections::BTreeSet,
    fs,
    io::{Read, Write},
    process::{Command, Stdio},
};
const COUNT: usize = N / 3;
type Edge = (usize, usize);
fn round(v: f64, n: f64) -> f64 {
    (v * n).round_ties_even() / n
}
fn trace(q: &[usize], mut a: usize, mut b: usize) -> Vec<usize> {
    let mut chain = vec![a, b];
    while chain.len() < 14 {
        let mut prior = BTreeSet::new();
        let mut next = BTreeSet::new();
        for quad in q.chunks_exact(4) {
            if let Some(i) = quad.iter().position(|&v| v == b) {
                next.insert(quad[(i + 1) % 4]);
                if quad.contains(&a) {
                    prior.extend(quad.iter().copied());
                }
            }
        }
        let candidates = next.difference(&prior).copied().collect::<Vec<_>>();
        if candidates.len() != 1 {
            break;
        }
        a = b;
        b = candidates[0];
        chain.push(b)
    }
    chain
}
fn pairs(q: &[usize]) -> Vec<(usize, usize, f64)> {
    let mirror = indices("mirror_indices");
    let mut out = vec![];
    for (a, b, c, d) in [(12282, 4580, 12280, 4577), (12275, 4579, 12281, 4578)] {
        for (i, (u, l)) in trace(q, a, b).into_iter().zip(trace(q, c, d)).enumerate() {
            let taper = round((1. - (i as f64 / 14.).powi(2)).powf(0.85), 1e4);
            out.push((u, l, taper));
            if i != 0 {
                out.push((mirror[u], mirror[l], taper))
            }
        }
    }
    out
}
fn contact(q: &[usize]) -> Value {
    let pairs = pairs(q);
    let vertices = pairs
        .iter()
        .flat_map(|&(a, b, _)| [a, b])
        .collect::<Vec<_>>();
    let mut rows = vec![Vec::new(); COUNT];
    for quad in q.chunks_exact(4) {
        for i in 0..4 {
            rows[quad[i]].push(quad[(i + 1) % 4])
        }
    }
    let weights = diffuse(&rows, &vertices);
    let (mut ids, mut anchors, mut weight) = (vec![], vec![], vec![]);
    for (k, x) in weights.into_iter().enumerate().filter(|(_, x)| *x > 0.001) {
        ids.push(k / vertices.len());
        anchors.push(k % vertices.len());
        weight.push(round(x, 1e5))
    }
    json!({"pairs":pairs,"ids":ids,"anchors":anchors,"weight":weight})
}
fn diffuse(rows: &[Vec<usize>], vertices: &[usize]) -> Vec<f64> {
    let n = vertices.len();
    let mut a = vec![0.; n * COUNT];
    let mut b = a.clone();
    let pin = |v: &mut [f64]| {
        for (i, &id) in vertices.iter().enumerate() {
            v[id * n..(id + 1) * n].fill(0.);
            v[id * n + i] = 1.;
        }
    };
    pin(&mut a);
    for _ in 0..18 {
        for (dst, neighbors) in b.chunks_exact_mut(n).zip(rows) {
            dst.fill(0.);
            for &j in neighbors {
                add_row(dst, &a[n * j..n * (j + 1)])
            }
            for val in dst {
                *val /= neighbors.len() as f64 + 0.15
            }
        }
        pin(&mut b);
        std::mem::swap(&mut a, &mut b)
    }
    a
}
fn add_row(dst: &mut [f64], src: &[f64]) {
    for (v, w) in dst.iter_mut().zip(src) {
        *v += w
    }
}
fn triangles(quads: &[&[usize]]) -> Vec<usize> {
    [0, 2]
        .iter()
        .flat_map(|i| {
            quads
                .iter()
                .flat_map(move |q| [q[*i], q[i + 1], q[(i + 2) % 4]])
        })
        .collect()
}
fn normals(points: &[V], tri: &[usize]) -> Vec<V> {
    let mut n = vec![V::zeros(); COUNT];
    for t in tri.chunks_exact(3) {
        let p = points[t[0]];
        let cross = (points[t[1]] - p).cross(&(points[t[2]] - p));
        for &j in t {
            n[j] += cross
        }
    }
    for v in &mut n {
        *v /= v.norm().max(1e-10)
    }
    n
}
fn visibility(samples: &[V], normals: &[V]) -> Vec<f64> {
    let mut lit = vec![0.; COUNT];
    let mut total = lit.clone();
    let mut depths = vec![-1f64; 65536];
    let mut projected = vec![(0, 0.); COUNT];
    for k in 0..160 {
        let z = (k as f64 + 0.5) / 80. - 1.;
        let t = k as f64 * 2.39996;
        let r = (1. - z * z).sqrt();
        let d = V::new(r * t.cos(), r * t.sin(), z);
        let u = V::new(-t.sin(), t.cos(), 0.);
        let v = d.cross(&u);
        depths.fill(-1.);
        for (i, p) in samples.iter().enumerate() {
            let p = p - V::new(0., 0.24, 0.);
            let index = (((p.dot(&u) * 450. + 128.) as i32 * 256
                + (p.dot(&v) * 450. + 128.) as i32)
                .rem_euclid(65536)) as usize;
            let h = p.dot(&d);
            depths[index] = depths[index].max(h);
            if i < COUNT {
                projected[i] = (index, h)
            }
        }
        for (i, &(index, z)) in projected.iter().enumerate() {
            let w = normals[i].dot(&d).max(0.);
            total[i] += w;
            if depths[index] - z < 0.0024 {
                lit[i] += w
            }
        }
    }
    lit.iter()
        .zip(total)
        .map(|(l, t)| l / t.max(0.001))
        .collect()
}
fn smooth(mut ao: Vec<f64>, normals: &[V], edges: &BTreeSet<Edge>) -> Vec<f64> {
    for _ in 0..4 {
        let mut weights = vec![2.; COUNT];
        let mut values = ao.iter().map(|v| v * 2.).collect::<Vec<_>>();
        for &(a, b) in edges {
            let w = normals[a].dot(&normals[b]).max(0.).powi(4);
            values[a] += w * ao[b];
            values[b] += w * ao[a];
            weights[a] += w;
            weights[b] += w;
        }
        ao = values.iter().zip(weights).map(|(v, w)| v / w).collect()
    }
    ao
}
fn topology(m: &Model, q: &[usize]) -> Value {
    let group = |g: usize, i: usize| m.groups[COUNT * g + i] > 0.5;
    let shell = |q: &&[usize]| q.iter().map(|i| m.groups[18 * COUNT + i]).sum::<f32>();
    let quads = q
        .chunks_exact(4)
        .filter(|q| shell(q) < 2.)
        .collect::<Vec<_>>();
    let cornea = triangles(
        &q.chunks_exact(4)
            .filter(|q| shell(q) > 2.)
            .collect::<Vec<_>>(),
    );
    let tri = triangles(&quads);
    let mut edges = BTreeSet::new();
    let mut samples = (0..COUNT).map(|i| xyz(&m.data, i)).collect::<Vec<_>>();
    for q in &quads {
        samples.push(q.iter().map(|&i| samples[i]).sum::<V>() / 4.);
        for i in 0..4 {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            edges.insert((a.min(b), a.max(b)));
        }
    }
    for &(u, v) in &edges {
        samples.push((samples[u] + samples[v]) / 2.)
    }
    let normals = normals(&samples, &tri);
    let mut ao = smooth(visibility(&samples, &normals), &normals, &edges);
    for (i, a) in ao.iter_mut().enumerate() {
        *a = if group(13, i) { 0.96 } else { round(*a, 1e3) }
    }
    let colors = (0..COUNT)
        .map(|i| {
            [21, 20, 13, 10, 9, 8, 7]
                .into_iter()
                .find(|&g| group(g, i))
                .unwrap_or(0)
        })
        .collect::<Vec<_>>();
    let edge = edges
        .into_iter()
        .filter(|&(a, b)| group(1, a) && group(1, b))
        .flat_map(|(a, b)| [a, b])
        .collect::<Vec<_>>();
    let skin = floats(&raw("skinning_weights"));
    let weights = [0, 2, 3].map(|j| {
        skin[j * COUNT..(j + 1) * COUNT]
            .iter()
            .map(|&v| round(v as f64, 1e5))
            .collect::<Vec<_>>()
    });
    json!({"tri":tri,"edge":edge,"cornea":cornea,"colors":colors,"ao":ao,"weights":weights})
}
fn synthetic(e: &Engine, reader: &mut impl Read) -> Result<Vec<f32>> {
    let mut frame = vec![0u8; 1280 * 720 * 3];
    reader
        .read_exact(&mut frame)
        .map_err(|_| "Missing pilot frame")?;
    let mut small = vec![0; 640 * 360 * 3];
    // Match INTER_AREA on a 2:1 downscale after YUV to BGR conversion.
    for (src, dst) in frame
        .chunks_exact(1280 * 6)
        .zip(small.chunks_exact_mut(640 * 3))
    {
        for (j, value) in dst.iter_mut().enumerate() {
            let i = j / 3 * 6 + j % 3;
            let sum = u16::from(src[i])
                + u16::from(src[i + 3])
                + u16::from(src[i + 3840])
                + u16::from(src[i + 3843]);
            *value = ((sum + 2) / 4) as u8;
        }
    }
    let bytes = jpeg::pilot_jpeg(&small)?;
    let face = e.detect(&Frame::decode(&bytes)?, false)?;
    let mut packet = e.model.fast(&face, &Value::Null);
    packet.push(face.gap() as f32);
    if !packet.iter().all(|v| v.is_finite()) {
        return Err("Invalid motion");
    }
    Ok(packet)
}
const FFMPEG: &str = if cfg!(windows) {
    "node_modules/@ffmpeg-installer/win32-x64/ffmpeg.exe"
} else {
    "node_modules/@ffmpeg-installer/linux-x64/ffmpeg"
};
fn pilot(e: &mut Engine) -> Result<()> {
    let frame = Frame::decode(&fs::read("pilot-neutral.jpg").expect("Missing portrait"))?;
    let fit = e.fit(&frame, e.detect(&frame, false)?, true)?;
    let mut ff = Command::new(FFMPEG)
        .args([
            "-v",
            "error",
            "-i",
            "public/pilot.mp4",
            "-vf",
            "scale=in_color_matrix=bt709",
            "-frames:v",
            "241",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgr24",
            "-",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .expect("Install FFmpeg");
    let mut out = fs::File::create("public/motion.bin.part").unwrap();
    let mut frames = ff.stdout.take().unwrap();
    let tracked: Result<()> = (0..241).try_for_each(|_| {
        let packet = synthetic(e, &mut frames)?;
        out.write_all(bytemuck::cast_slice(&packet)).unwrap();
        Ok(())
    });
    // Closing the pipe lets FFmpeg stop if tracking ended early.
    drop(frames);
    let decoded = ff.wait().unwrap().success();
    tracked?;
    if !decoded {
        return Err("Pilot decode failed");
    }
    drop(out);
    fs::rename("public/motion.bin.part", "public/motion.bin").unwrap();
    fs::write("public/neutral.bin", bytemuck::cast_slice(&fit)).unwrap();
    Ok(())
}
pub fn run() {
    let mut e = Engine::new();
    fs::write(
        "public/generated/fast.bin",
        bytemuck::cast_slice(&e.model.compact),
    )
    .unwrap();
    let q = indices("quads");
    fs::write("public/topology.json", topology(&e.model, &q).to_string()).unwrap();
    fs::write("next/contact.json", contact(&q).to_string()).unwrap();
    pilot(&mut e).expect("Synthetic preparation failed")
}
