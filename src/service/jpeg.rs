use super::{Frame, Result};
use std::ffi::c_void;
type Handle = *mut c_void;
#[link(name = "libturbojpeg", kind = "raw-dylib")]
extern "C" {
    fn tjInitDecompress() -> Handle;
    fn tjDestroy(h: Handle) -> i32;
    fn tjDecompressHeader3(
        h: Handle,
        src: *const u8,
        n: u32,
        w: *mut i32,
        height: *mut i32,
        sub: *mut i32,
        color: *mut i32,
    ) -> i32;
    fn tjDecompress2(
        h: Handle,
        src: *const u8,
        n: u32,
        out: *mut u8,
        w: i32,
        pitch: i32,
        height: i32,
        format: i32,
        flags: i32,
    ) -> i32;
}
struct Decoder(Handle);
impl Drop for Decoder {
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
            let decoder = Decoder(tjInitDecompress());
            if decoder.0.is_null() {
                return Err("JPEG decoder unavailable");
            }
            let (mut w, mut h, mut sub, mut color) = (0, 0, 0, 0);
            let n = bytes.len() as u32;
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
