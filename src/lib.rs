use std::cell::RefCell;
const N: usize = 17821 * 3;
const REST: usize = N + 12;
const ID: usize = 253;
const EX: usize = 383;
const MODEL: usize = REST * (ID + 1) + EX * N;
const INPUT: usize = ID + EX + 36;
const PACKET: usize = REST + 27 + N;

pub fn blend(output: &mut [f32], basis: &[f32], coefficients: &[f32]) {
    assert_eq!(basis.len(), output.len() * coefficients.len());
    for (row, &weight) in basis.chunks_exact(output.len()).zip(coefficients) {
        for (value, &component) in output.iter_mut().zip(row) {
            *value += component * weight;
        }
    }
}

pub fn camera_pose(rot: &[f32], pose: &mut [f32]) {
    for (i, value) in pose[..9].iter_mut().enumerate() {
        let row = i / 3 * 3;
        let column = 9 + i % 3;
        *value = (0..3)
            .map(|k| rot[row + k] * rot[column + 3 * k])
            .sum::<f32>()
            * [1., -1., -1.][i / 3];
    }
    pose[9..].copy_from_slice(&rot[18..]);
}

thread_local! {
    static BUFFER: RefCell<Vec<f32>> = RefCell::new(vec![0.; MODEL+INPUT+PACKET]);
}
#[no_mangle]
pub extern "C" fn buffer() -> *mut f32 {
    BUFFER.with_borrow_mut(|b| b.as_mut_ptr())
}
#[no_mangle]
pub extern "C" fn compute(full: bool) {
    BUFFER.with_borrow_mut(|b| {
        let (model, tail) = b.split_at_mut(MODEL);
        let (input, packet) = tail.split_at_mut(INPUT);
        let (rest, motion) = packet.split_at_mut(REST);
        let (pose, delta) = motion.split_at_mut(27);
        let (identity, tail) = input.split_at(ID);
        let (expression, rotations) = tail.split_at(EX);
        let (shape, basis) = model.split_at(REST * (ID + 1));
        if full {
            rest.copy_from_slice(&shape[..REST]);
            let (vertices, joints) = rest.split_at_mut(N);
            let (v, j) = shape[REST..].split_at(N * ID);
            blend(vertices, v, identity);
            blend(joints, j, identity);
            camera_pose(rotations, pose);
        } else {
            pose.copy_from_slice(&rotations[9..]);
        }
        delta.fill(0.);
        blend(delta, basis, expression);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn additive_basis() {
        let mut output = [2., 1., 0.];
        blend(&mut output, &[1., 2., 3., 4., 5., 6.], &[2., -1.]);
        assert_eq!(output, [0., 0., 0.]);
    }
    #[test]
    fn coordinate_conversion() {
        let mut pose = [0.; 27];
        let mut rot = [0.; 36];
        rot[..18].copy_from_slice(&[
            1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 1., 0., -1., 0., 0., 0., 0., 1.,
        ]);
        rot[35] = 7.;
        camera_pose(&rot, &mut pose);
        assert_eq!(pose[..9], [0., 1., 0., 1., 0., 0., 0., 0., -1.]);
        assert_eq!(pose[26], 7.);
    }
}
