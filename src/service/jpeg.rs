use super::{Frame, Result};
use std::ffi::{c_ulong, c_void};
type Handle = *mut c_void;
#[cfg_attr(windows, link(name = "libturbojpeg", kind = "raw-dylib"))]
#[cfg_attr(unix, link(name = "turbojpeg"))]
extern "C" {
    fn tjInitCompress() -> Handle;
    fn tjCompress2(
        h: Handle,
        src: *const u8,
        w: i32,
        pitch: i32,
        height: i32,
        format: i32,
        out: *mut *mut u8,
        n: *mut c_ulong,
        sub: i32,
        quality: i32,
        flags: i32,
    ) -> i32;
    fn tjFree(buffer: *mut u8);
    fn tjInitDecompress() -> Handle;
    fn tjDestroy(h: Handle) -> i32;
    fn tjDecompressHeader3(
        h: Handle,
        src: *const u8,
        n: c_ulong,
        w: *mut i32,
        height: *mut i32,
        sub: *mut i32,
        color: *mut i32,
    ) -> i32;
    fn tjDecompress2(
        h: Handle,
        src: *const u8,
        n: c_ulong,
        out: *mut u8,
        w: i32,
        pitch: i32,
        height: i32,
        format: i32,
        flags: i32,
    ) -> i32;
}
struct Codec(Handle);
impl Drop for Codec {
    fn drop(&mut self) {
        unsafe {
            tjDestroy(self.0);
        }
    }
}
impl Frame {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        // Native decoder writes exactly w*h RGB triples, with zero pitch meaning packed.
        unsafe {
            let decoder = Codec(tjInitDecompress());
            if decoder.0.is_null() {
                return Err("JPEG decoder unavailable");
            }
            let (mut w, mut h, mut sub, mut color) = (0, 0, 0, 0);
            let n = bytes.len() as c_ulong;
            let status = tjDecompressHeader3(
                decoder.0,
                bytes.as_ptr(),
                n,
                &mut w,
                &mut h,
                &mut sub,
                &mut color,
            );
            if status != 0 || !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
                return Err("Unreadable image");
            }
            let mut rgb = vec![0; (w * h * 3) as usize];
            if tjDecompress2(
                decoder.0,
                bytes.as_ptr(),
                n,
                rgb.as_mut_ptr(),
                w,
                0,
                h,
                0,
                4096,
            ) != 0
            {
                return Err("Unreadable JPEG");
            }
            Ok(Self {
                w: w as usize,
                h: h as usize,
                rgb,
            })
        }
    }
}

pub fn pilot_jpeg(bgr: &[u8]) -> Result<Vec<u8>> {
    assert_eq!(bgr.len(), 640 * 360 * 3);
    let mut out = std::ptr::null_mut();
    let mut len = 0;
    // BGR, 4:2:0, quality 94, accurate DCT. TurboJPEG owns the output.
    unsafe {
        let h = Codec(tjInitCompress());
        if h.0.is_null() {
            return Err("JPEG encoder unavailable");
        }
        let status = tjCompress2(
            h.0,
            bgr.as_ptr(),
            640,
            0,
            360,
            1,
            &mut out,
            &mut len,
            2,
            94,
            4096,
        );
        if out.is_null() {
            return Err("JPEG allocation failed");
        }
        let result = if status == 0 {
            Ok(std::slice::from_raw_parts(out, len as usize).to_vec())
        } else {
            Err("JPEG compression failed")
        };
        tjFree(out);
        result
    }
}
