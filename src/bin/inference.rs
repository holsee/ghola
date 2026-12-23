//! Local worker protocol. stdin carries one RGB crop at a time, stdout only
//! contains little-endian float32 tensors in signature order.
use std::ffi::{c_char, c_void, CStr};
use std::io::{self, Read, Write};
type Handle = *mut c_void;
// LiteRT 2.5.0 tflite/delegates/xnnpack/xnnpack_delegate.h
#[repr(C)]
struct Options {
    threads: i32,
    runtime_flags: u32,
    flags: u32,
    weights_cache: Handle,
    handle_variable_ops: bool,
    path: *const c_char,
    descriptor: i32,
    provider: Handle,
    lock_memory: bool,
}
#[link(name = "libLiteRt", kind = "raw-dylib")]
extern "C" {
    fn TfLiteXNNPackDelegateOptionsDefault() -> Options;
    fn TfLiteXNNPackDelegateCreate(options: *const Options) -> Handle;
    fn TfLiteXNNPackDelegateDelete(d: Handle);
    fn TfLiteInterpreterOptionsAddDelegate(o: Handle, d: Handle);
    fn TfLiteModelCreateFromFile(name: *const c_char) -> Handle;
    fn TfLiteModelDelete(m: Handle);
    fn TfLiteInterpreterOptionsCreate() -> Handle;
    fn TfLiteInterpreterOptionsSetNumThreads(o: Handle, n: i32);
    fn TfLiteInterpreterOptionsDelete(o: Handle);
    fn TfLiteInterpreterCreate(m: Handle, o: Handle) -> Handle;
    fn TfLiteInterpreterDelete(i: Handle);
    fn TfLiteInterpreterGetSignatureRunner(i: Handle, name: *const c_char) -> Handle;
    fn TfLiteSignatureRunnerDelete(r: Handle);
    fn TfLiteSignatureRunnerAllocateTensors(r: Handle) -> i32;
    fn TfLiteSignatureRunnerGetInputTensor(r: Handle, name: *const c_char) -> Handle;
    fn TfLiteSignatureRunnerGetOutputTensor(r: Handle, name: *const c_char) -> Handle;
    fn TfLiteSignatureRunnerInvoke(r: Handle) -> i32;
    fn TfLiteTensorCopyFromBuffer(t: Handle, p: *const u8, n: usize) -> i32;
    fn TfLiteTensorCopyToBuffer(t: Handle, p: *mut u8, n: usize) -> i32;
}
struct Runner {
    delegate: Handle,
    model: Handle,
    interpreter: Handle,
    runner: Handle,
}
impl Drop for Runner {
    fn drop(&mut self) {
        unsafe {
            TfLiteSignatureRunnerDelete(self.runner);
            TfLiteInterpreterDelete(self.interpreter);
            TfLiteModelDelete(self.model);
            TfLiteXNNPackDelegateDelete(self.delegate);
        }
    }
}
fn checked(h: Handle) -> Handle {
    assert!(!h.is_null(), "missing LiteRT resource");
    h
}
impl Runner {
    fn open(file: &CStr, signature: &CStr, threads: i32) -> Self {
        // The runner borrows the interpreter, which retains the model. Drop
        // releases these in reverse order after the last synchronous invocation.
        unsafe {
            let model = checked(TfLiteModelCreateFromFile(file.as_ptr()));
            let opts = checked(TfLiteInterpreterOptionsCreate());
            TfLiteInterpreterOptionsSetNumThreads(opts, threads);
            let mut config = TfLiteXNNPackDelegateOptionsDefault();
            config.threads = threads;
            let delegate = checked(TfLiteXNNPackDelegateCreate(&config));
            TfLiteInterpreterOptionsAddDelegate(opts, delegate);
            let interpreter = checked(TfLiteInterpreterCreate(model, opts));
            TfLiteInterpreterOptionsDelete(opts);
            let runner = checked(TfLiteInterpreterGetSignatureRunner(
                interpreter,
                signature.as_ptr(),
            ));
            assert_eq!(TfLiteSignatureRunnerAllocateTensors(runner), 0);
            Self {
                delegate,
                model,
                interpreter,
                runner,
            }
        }
    }
    fn run(&mut self, name: &CStr, rgb: &[u8]) {
        unsafe {
            let t = checked(TfLiteSignatureRunnerGetInputTensor(
                self.runner,
                name.as_ptr(),
            ));
            assert_eq!(TfLiteTensorCopyFromBuffer(t, rgb.as_ptr(), rgb.len()), 0);
            assert_eq!(TfLiteSignatureRunnerInvoke(self.runner), 0);
        }
    }
    fn output(&self, name: &CStr, count: usize) -> Vec<u8> {
        let mut buf = vec![0; 4 * count];
        unsafe {
            let t = checked(TfLiteSignatureRunnerGetOutputTensor(
                self.runner,
                name.as_ptr(),
            ));
            assert_eq!(TfLiteTensorCopyToBuffer(t, buf.as_mut_ptr(), buf.len()), 0);
        }
        buf
    }
    fn serve(mut self, side: usize, input: &CStr, outputs: &[(&CStr, usize)]) -> io::Result<()> {
        let mut rgb = vec![0; side * side * 3];
        let mut stdin = io::stdin().lock();
        let mut stdout = io::stdout().lock();
        while stdin.read(&mut rgb[..1])? != 0 {
            stdin.read_exact(&mut rgb[1..])?;
            self.run(input, &rgb);
            for &(name, n) in outputs {
                stdout.write_all(&self.output(name, n))?;
            }
            stdout.flush()?;
        }
        Ok(())
    }
}
fn main() -> io::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("gmr") => Runner::open(c"model.tflite", c"inference", 6).serve(
            252,
            c"color_image",
            &[
                (c"identity.coefficients", 253),
                (c"expression.coefficients", 383),
                (c"rotations.rotmats", 36),
            ],
        ),
        Some("glr") => Runner::open(c"glr.tflite", c"serving_default", 4).serve(
            448,
            c"image",
            &[(c"landmarks_pixel", 1458), (c"landmarks_variances", 729)],
        ),
        _ => Err(io::Error::other("expected gmr or glr")),
    }
}
