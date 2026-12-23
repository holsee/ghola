use std::{
    ffi::CStr,
    io::{self, Read, Write},
};
#[cfg(unix)]
#[allow(dead_code)]
#[path = "../compiled.rs"]
mod compiled;
#[cfg_attr(windows, path = "../lite.rs")]
#[cfg_attr(unix, path = "../cpu.rs")]
mod lite;
use lite::Runner;
fn serve(
    mut runner: Runner,
    side: usize,
    input: &CStr,
    outputs: &[(&CStr, usize)],
) -> io::Result<()> {
    let mut rgb = vec![0; side * side * 3];
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    while stdin.read(&mut rgb[..1])? != 0 {
        stdin.read_exact(&mut rgb[1..])?;
        runner.run(input, &rgb);
        for &(name, n) in outputs {
            stdout.write_all(&runner.output(name, n))?;
        }
        stdout.flush()?;
    }
    Ok(())
}
fn main() -> io::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("gmr") => serve(
            Runner::open(c"model.tflite", c"inference", 6),
            252,
            c"color_image",
            &[
                (c"identity.coefficients", 253),
                (c"expression.coefficients", 383),
                (c"rotations.rotmats", 36),
            ],
        ),
        Some("glr") => serve(
            Runner::open(c"glr.tflite", c"serving_default", 4),
            448,
            c"image",
            &[(c"landmarks_pixel", 1458), (c"landmarks_variances", 729)],
        ),
        _ => Err(io::Error::other("expected gmr or glr")),
    }
}
