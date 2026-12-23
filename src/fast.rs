use super::{blend, EX};
pub const CHANNELS: usize = 52;
const WIDTH: usize = CHANNELS + EX;
pub const SIZE: usize = WIDTH * CHANNELS;

pub fn accumulate(system: &mut [f64], sample: &[f32]) {
    for (row, &v) in system.chunks_exact_mut(WIDTH).zip(sample) {
        for (dst, &x) in row.iter_mut().zip(sample) {
            *dst += f64::from(v) * f64::from(x);
        }
    }
}

// Ridge makes the normal matrix positive definite, so all pivots are positive.
pub fn solve(system: &mut [f64], mapping: &mut [f32]) {
    for i in 0..CHANNELS {
        system[i * WIDTH + i] += 0.45;
    }
    for i in 0..CHANNELS {
        let mut pivot = [0.; WIDTH];
        pivot.copy_from_slice(&system[i * WIDTH..(i + 1) * WIDTH]);
        let scale = pivot[i];
        for v in &mut pivot {
            *v /= scale;
        }
        for (j, row) in system.chunks_exact_mut(WIDTH).enumerate() {
            if j == i {
                row.copy_from_slice(&pivot);
                continue;
            }
            let factor = row[i];
            for (v, &p) in row.iter_mut().zip(&pivot) {
                *v -= factor * p;
            }
        }
    }
    for (row, output) in system.chunks_exact(WIDTH).zip(mapping.chunks_exact_mut(EX)) {
        for (dst, &x) in output.iter_mut().zip(&row[CHANNELS..]) {
            *dst = x as f32;
        }
    }
}

fn eye(b: &[f32]) -> [f32; 9] {
    let y = 0.32 * (b[14] + b[15] - b[13] - b[16]);
    let x = 0.25 * (b[11] + b[12] - b[17] - b[18]);
    let angle = x.hypot(y);
    let (s, c) = angle.sin_cos();
    let x = x / angle.max(1e-10);
    let y = y / angle.max(1e-10);
    let cross = x * y * (1. - c);
    [
        c + x * x * (1. - c),
        cross,
        y * s,
        cross,
        c + y * y * (1. - c),
        -x * s,
        -y * s,
        x * s,
        c,
    ]
}

// The learned map and the expression basis are both linear. Compose them
// once to read 52 vertex rows per live frame instead of 383.
pub fn project(mapping: &[f32], basis: &[f32]) -> Vec<f32> {
    let mut result = vec![0.; CHANNELS * super::N];
    for (weights, dst) in mapping
        .chunks_exact(EX)
        .zip(result.chunks_exact_mut(super::N))
    {
        blend(dst, basis, weights);
    }
    result
}
pub fn packet(input: &[f32], basis: &[f32], output: &mut [f32]) {
    let (pose, delta) = output.split_at_mut(27);
    pose[..9].copy_from_slice(&input[645..654]);
    let matrix = eye(input);
    pose[9..18].copy_from_slice(&matrix);
    pose[18..].copy_from_slice(&matrix);
    delta.fill(0.);
    blend(delta, basis, &input[..CHANNELS]);
}

#[test]
fn ridge_and_gaze() {
    let mut system = vec![0.; SIZE];
    let mut row = [0.; WIDTH];
    row[4] = 1.;
    row[CHANNELS] = 1.45;
    accumulate(&mut system, &row);
    let mut map = vec![0.; CHANNELS * EX];
    solve(&mut system, &mut map);
    let mut input = [0.; super::INPUT];
    input[4] = 1.;
    let mut basis = vec![0.; super::N * EX];
    basis[0] = 1.;
    let mut out = vec![0.; 27 + super::N];
    packet(&input, &project(&map, &basis), &mut out);
    assert!((out[27] - 1.).abs() < 1e-6);
    assert_eq!(out[18..27], [1., 0., 0., 0., 1., 0., 0., 0., 1.]);
}
