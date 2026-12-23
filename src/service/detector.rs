//! ABI declarations match the pinned MediaPipe Tasks 1.5.0 C library.
use super::{Frame, Result};
use std::{
    ffi::{c_char, c_void},
    ptr::{null, null_mut},
    slice,
};
type Ptr = *mut c_void;
#[repr(C)]
struct Base {
    buffer: Ptr,
    count: u32,
    path: *const c_char,
    fd: i32,
    delegate: i32,
    environment: i32,
    system: i32,
    version: Ptr,
    certificates: Ptr,
    id: Ptr,
    app: Ptr,
    npu: Ptr,
    threads: i32,
    xnn: bool,
    kernel: Ptr,
    directory: Ptr,
    token: Ptr,
    backend: i32,
    runtime: usize,
    accelerator: usize,
    context: Ptr,
}
#[repr(C)]
struct Options {
    base: Base,
    mode: i32,
    faces: i32,
    detection: f32,
    presence: f32,
    tracking: f32,
    blend: bool,
    matrix: bool,
    callback: Ptr,
    user: Ptr,
}
#[repr(C)]
struct List<T> {
    data: *const T,
    len: u32,
}
#[repr(C)]
struct Point {
    x: f32,
    y: f32,
    z: f32,
    has_visibility: bool,
    visibility: f32,
    has_presence: bool,
    presence: f32,
    name: Ptr,
}
#[repr(C)]
struct Category {
    index: i32,
    score: f32,
    name: Ptr,
    display: Ptr,
}
#[repr(C)]
struct Matrix {
    rows: u32,
    cols: u32,
    data: *const f32,
}
#[repr(C)]
struct Output {
    points: List<List<Point>>,
    scores: List<List<Category>>,
    matrices: List<Matrix>,
}
#[cfg_attr(windows, link(name = "libmediapipe", kind = "raw-dylib"))]
#[cfg_attr(unix, link(name = "mediapipe"))]
extern "C" {
    fn MpFaceLandmarkerCreate(options: *const Options, model: *mut Ptr, error: *mut Ptr) -> i32;
    fn MpFaceLandmarkerClose(model: Ptr, error: *mut Ptr) -> i32;
    fn MpFaceLandmarkerDetectImage(
        model: Ptr,
        image: Ptr,
        crop: *const c_void,
        out: *mut Output,
        error: *mut Ptr,
    ) -> i32;
    fn MpFaceLandmarkerCloseResult(out: *mut Output);
    fn MpImageCreateFromUint8Data(
        format: i32,
        width: i32,
        height: i32,
        data: *const u8,
        len: i32,
        image: *mut Ptr,
        error: *mut Ptr,
    ) -> i32;
    fn MpImageFree(image: Ptr);
    fn MpErrorFree(error: Ptr);
}
fn check(status: i32, error: Ptr) -> Result<()> {
    if status == 0 {
        return Ok(());
    }
    if !error.is_null() {
        unsafe { MpErrorFree(error) }
    }
    Err("Unable to analyze the image")
}
pub struct Detector(Ptr);
pub struct Face {
    pub xy: Vec<[f64; 2]>,
    pub b: Vec<f32>,
    pub pose: [f32; 9],
}
impl Drop for Detector {
    fn drop(&mut self) {
        unsafe {
            let mut err = null_mut();
            let status = MpFaceLandmarkerClose(self.0, &mut err);
            let _ = check(status, err);
        }
    }
}
impl Detector {
    pub fn new(faces: i32) -> Result<Self> {
        // Zero represents null optional pointers and default CPU backend.
        unsafe {
            let mut opts: Options = std::mem::zeroed();
            opts.base.path = c"face.task".as_ptr();
            opts.base.fd = -1;
            opts.base.delegate = 1;
            opts.mode = 1;
            opts.faces = faces;
            opts.detection = 0.5;
            opts.presence = 0.5;
            opts.tracking = 0.5;
            opts.blend = true;
            opts.matrix = true;
            let (mut model, mut err) = (null_mut(), null_mut());
            check(MpFaceLandmarkerCreate(&opts, &mut model, &mut err), err)?;
            Ok(Self(model))
        }
    }
    pub fn detect(&self, frame: &Frame) -> Result<Face> {
        unsafe {
            let (mut img, mut err) = (null_mut(), null_mut());
            check(
                MpImageCreateFromUint8Data(
                    1,
                    frame.w as i32,
                    frame.h as i32,
                    frame.rgb.as_ptr(),
                    frame.rgb.len() as i32,
                    &mut img,
                    &mut err,
                ),
                err,
            )?;
            let mut out: Output = std::mem::zeroed();
            let status = MpFaceLandmarkerDetectImage(self.0, img, null(), &mut out, &mut err);
            MpImageFree(img);
            check(status, err)?;
            let face = out.copy(frame);
            MpFaceLandmarkerCloseResult(&mut out);
            face
        }
    }
}
impl Output {
    // The C call retains ownership until CloseResult. Copy all data before returning.
    unsafe fn copy(&self, frame: &Frame) -> Result<Face> {
        match self.points.len {
            0 => return Err("Center one face inside the oval"),
            1 => (),
            _ => return Err("Only one face should be in view"),
        }
        if self.scores.len != 1 || self.matrices.len != 1 {
            return Err("Missing face data");
        }
        let (p, b, m) = (&*self.points.data, &*self.scores.data, &*self.matrices.data);
        if (p.len, b.len, m.rows, m.cols) != (478, 52, 4, 4) {
            return Err("Unexpected detector layout");
        }
        let xy = slice::from_raw_parts(p.data, 478)
            .iter()
            .map(|v| [v.x as f64 * frame.w as f64, v.y as f64 * frame.h as f64])
            .collect();
        let scores = slice::from_raw_parts(b.data, 52)
            .iter()
            .map(|c| c.score)
            .collect();
        let mat = slice::from_raw_parts(m.data, 16);
        Ok(Face {
            xy,
            b: scores,
            pose: std::array::from_fn(|i| mat[i / 3 + 4 * (i % 3)]),
        })
    }
}
