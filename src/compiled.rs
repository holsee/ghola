//! LiteRT 2.5.0 compiled model API, on the WebGPU accelerator or the CPU.
//! Declarations follow litert/c/*.h at tag v2.5.0.
use std::{
    ffi::{c_char, c_void, CStr, CString},
    fs::File,
    io::Read,
};

type Handle = *mut c_void;
type Status = Result<(), String>;
#[repr(C)]
struct Any {
    kind: i32,
    value: *const c_char,
}
#[repr(C)]
struct EnvOption {
    tag: i32,
    value: Any,
}
// LiteRtRankedTensorType: element type, packed rank, 8 dimensions, 8 strides.
type TensorType = [u32; 18];
const LIBRARY_DIR: i32 = 22;
const STRING: i32 = 8;
const CPU: i32 = 1;
const GPU: i32 = 2;
// Holds the accelerator beside dxcompiler.dll, which Dawn resolves from its own folder.
const LIBRARIES: &CStr = c"target/runtime";
// Field numbers in the TFLite Model table.
const SUBGRAPHS: usize = 2;
const SIGNATURES: usize = 7;
const READ: i32 = 0;
const WRITE: i32 = 1;
// kLiteRtDelegatePrecisionFp32. The default 16-bit mode corrupts GMR outputs.
const PRECISE: &CStr = c"precision = 2\n";

pub struct Device {
    kind: i32,
    options: &'static CStr,
    settings: CString,
}
impl Device {
    pub fn gpu() -> Self {
        Self {
            kind: GPU,
            options: c"gpu_options",
            settings: PRECISE.to_owned(),
        }
    }
    #[cfg_attr(windows, allow(dead_code))]
    pub fn cpu(threads: i32) -> Self {
        Self {
            kind: CPU,
            options: c"xnnpack",
            settings: CString::new(format!("num_threads = {threads}\n")).unwrap(),
        }
    }
}

#[cfg_attr(windows, link(name = "libLiteRt", kind = "raw-dylib"))]
#[cfg_attr(unix, link(name = "LiteRt"))]
extern "C" {
    fn LiteRtCreateEnvironment(n: i32, options: *const EnvOption, out: *mut Handle) -> i32;
    fn LiteRtDestroyEnvironment(h: Handle);
    fn LiteRtCreateModelFromBuffer(env: Handle, data: *const u8, n: usize, out: *mut Handle)
        -> i32;
    fn LiteRtDestroyModel(h: Handle);
    fn LiteRtCreateOptions(out: *mut Handle) -> i32;
    fn LiteRtDestroyOptions(h: Handle);
    fn LiteRtSetOptionsHardwareAccelerators(options: Handle, set: i32) -> i32;
    fn LiteRtCreateOpaqueOptions(
        id: *const c_char,
        data: Handle,
        free: unsafe extern "C" fn(Handle),
        out: *mut Handle,
    ) -> i32;
    fn LiteRtAddOpaqueOptions(options: Handle, opaque: Handle) -> i32;
    fn LiteRtCreateCompiledModel(
        env: Handle,
        model: Handle,
        options: Handle,
        out: *mut Handle,
    ) -> i32;
    fn LiteRtDestroyCompiledModel(h: Handle);
    fn LiteRtCompiledModelIsNonCpuFullyAccelerated(h: Handle, out: *mut bool) -> i32;
    fn LiteRtGetNumModelSignatures(model: Handle, n: *mut usize) -> i32;
    fn LiteRtGetModelSignature(model: Handle, i: usize, out: *mut Handle) -> i32;
    fn LiteRtGetSignatureKey(signature: Handle, out: *mut *const c_char) -> i32;
    fn LiteRtGetNumSignatureOutputs(signature: Handle, n: *mut usize) -> i32;
    fn LiteRtGetSignatureOutputName(signature: Handle, i: usize, out: *mut *const c_char) -> i32;
    fn LiteRtGetSignatureInputTensorByIndex(signature: Handle, i: usize, out: *mut Handle) -> i32;
    fn LiteRtGetSignatureOutputTensorByIndex(signature: Handle, i: usize, out: *mut Handle) -> i32;
    fn LiteRtGetRankedTensorType(tensor: Handle, out: *mut TensorType) -> i32;
    fn LiteRtGetCompiledModelInputBufferRequirements(
        model: Handle,
        signature: usize,
        i: usize,
        out: *mut Handle,
    ) -> i32;
    fn LiteRtGetCompiledModelOutputBufferRequirements(
        model: Handle,
        signature: usize,
        i: usize,
        out: *mut Handle,
    ) -> i32;
    fn LiteRtCreateManagedTensorBufferFromRequirements(
        env: Handle,
        kind: *const TensorType,
        requirements: Handle,
        out: *mut Handle,
    ) -> i32;
    fn LiteRtGetTensorBufferPackedSize(buffer: Handle, n: *mut usize) -> i32;
    fn LiteRtLockTensorBuffer(buffer: Handle, out: *mut Handle, mode: i32) -> i32;
    fn LiteRtUnlockTensorBuffer(buffer: Handle) -> i32;
    fn LiteRtDestroyTensorBuffer(buffer: Handle);
    fn LiteRtRunCompiledModel(
        model: Handle,
        signature: usize,
        inputs: usize,
        input: *const Handle,
        outputs: usize,
        output: *const Handle,
    ) -> i32;
}
struct Owned(Handle, unsafe extern "C" fn(Handle));
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { (self.1)(self.0) }
    }
}
unsafe extern "C" fn free(text: Handle) {
    drop(CString::from_raw(text.cast()));
}
fn check(step: &str, status: i32) -> Status {
    if status == 0 {
        return Ok(());
    }
    Err(format!("{step} failed with LiteRT status {status}"))
}
fn get<T>(step: &str, mut value: T, call: impl FnOnce(*mut T) -> i32) -> Result<T, String> {
    let status = call(&mut value);
    check(step, status).map(|_| value)
}
fn handle(step: &str, call: impl FnOnce(*mut Handle) -> i32) -> Result<Handle, String> {
    get(step, std::ptr::null_mut(), call)
}
unsafe fn options(device: Device) -> Result<Owned, String> {
    let options = Owned(
        handle("options", |p| LiteRtCreateOptions(p))?,
        LiteRtDestroyOptions,
    );
    check(
        "accelerator",
        LiteRtSetOptionsHardwareAccelerators(options.0, device.kind),
    )?;
    let settings = device.settings.into_raw().cast();
    let opaque = handle("settings", |p| {
        LiteRtCreateOpaqueOptions(device.options.as_ptr(), settings, free, p)
    })?;
    check("settings", LiteRtAddOpaqueOptions(options.0, opaque))?;
    Ok(options)
}
unsafe fn compile(device: Device, env: &Owned, model: &Owned) -> Result<Owned, String> {
    let gpu = device.kind == GPU;
    let options = options(device)?;
    let compiled = Owned(
        handle("compile", |p| {
            LiteRtCreateCompiledModel(env.0, model.0, options.0, p)
        })?,
        LiteRtDestroyCompiledModel,
    );
    let complete = get("delegation", false, |p| {
        LiteRtCompiledModelIsNonCpuFullyAccelerated(compiled.0, p)
    })?;
    if gpu && !complete {
        return Err("some operations would run on the CPU".into());
    }
    Ok(compiled)
}
unsafe fn find(model: &Owned, name: &CStr) -> Result<(usize, Handle), String> {
    let count = get("signatures", 0, |p| LiteRtGetNumModelSignatures(model.0, p))?;
    for i in 0..count {
        let signature = handle("signature", |p| LiteRtGetModelSignature(model.0, i, p))?;
        let key = get("signature", std::ptr::null(), |p| {
            LiteRtGetSignatureKey(signature, p)
        })?;
        if CStr::from_ptr(key) == name {
            return Ok((i, signature));
        }
    }
    Err("missing signature".into())
}
unsafe fn buffer(env: &Owned, tensor: Handle, requirements: Handle) -> Result<Owned, String> {
    let kind = get("tensor type", [0; 18], |p| {
        LiteRtGetRankedTensorType(tensor, p)
    })?;
    let buffer = handle("buffer", |p| {
        LiteRtCreateManagedTensorBufferFromRequirements(env.0, &kind, requirements, p)
    })?;
    Ok(Owned(buffer, LiteRtDestroyTensorBuffer))
}
// Holds the host mapping for the closure and always releases it.
unsafe fn mapped<T>(
    buffer: &Owned,
    mode: i32,
    size: usize,
    work: impl FnOnce(*mut u8) -> T,
) -> Result<T, String> {
    let bytes = get("size", 0, |p| LiteRtGetTensorBufferPackedSize(buffer.0, p))?;
    if bytes != size {
        return Err(format!("tensor holds {bytes} bytes instead of {size}"));
    }
    let data = handle("lock", |p| LiteRtLockTensorBuffer(buffer.0, p, mode))?;
    let result = work(data.cast());
    check("unlock", LiteRtUnlockTensorBuffer(buffer.0)).map(|_| result)
}
fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}
// Shortens a vector in the FlatBuffer root table to its first entry.
fn shorten(bytes: &mut [u8], field: usize) {
    let root = word(bytes, 0);
    let table = root.wrapping_sub(word(bytes, root) as i32 as usize) + 4 + 2 * field;
    let entry = root + u16::from_le_bytes([bytes[table], bytes[table + 1]]) as usize;
    let length = entry + word(bytes, entry);
    bytes[length..length + 4].copy_from_slice(&1u32.to_le_bytes());
}
/// Reads a model and hides all but its first signature. LiteRT compiles every
/// signature it sees and keeps another copy of the weights for each.
fn read(file: &str) -> std::io::Result<Vec<u128>> {
    let mut source = File::open(file)?;
    let size = source.metadata()?.len() as usize;
    // Tensor data needs 16-byte alignment.
    let mut data = vec![0u128; size.div_ceil(16)];
    let bytes = bytemuck::cast_slice_mut(&mut data);
    source.read_exact(&mut bytes[..size])?;
    for field in [SUBGRAPHS, SIGNATURES] {
        shorten(bytes, field)
    }
    Ok(data)
}
/// Fields drop in order: compiled model, source model, its bytes, environment.
struct Loaded {
    compiled: Owned,
    model: Owned,
    _bytes: Vec<u128>,
    env: Owned,
}
impl Loaded {
    unsafe fn open(device: Device, file: &str) -> Result<Self, String> {
        let bytes = read(file).map_err(|e| e.to_string())?;
        let library = EnvOption {
            tag: LIBRARY_DIR,
            value: Any {
                kind: STRING,
                value: LIBRARIES.as_ptr(),
            },
        };
        let env = Owned(
            handle("environment", |p| {
                LiteRtCreateEnvironment(i32::from(device.kind == GPU), &library, p)
            })?,
            LiteRtDestroyEnvironment,
        );
        let model = Owned(
            handle("model", |p| {
                LiteRtCreateModelFromBuffer(env.0, bytes.as_ptr().cast(), 16 * bytes.len(), p)
            })?,
            LiteRtDestroyModel,
        );
        Ok(Self {
            compiled: compile(device, &env, &model)?,
            model,
            _bytes: bytes,
            env,
        })
    }
    unsafe fn input(&self, index: usize, signature: Handle) -> Result<Owned, String> {
        let tensor = handle("input", |p| {
            LiteRtGetSignatureInputTensorByIndex(signature, 0, p)
        })?;
        let needs = handle("input", |p| {
            LiteRtGetCompiledModelInputBufferRequirements(self.compiled.0, index, 0, p)
        })?;
        buffer(&self.env, tensor, needs)
    }
    unsafe fn output(
        &self,
        index: usize,
        signature: Handle,
        i: usize,
    ) -> Result<(CString, Owned), String> {
        let name = get("output", std::ptr::null(), |p| {
            LiteRtGetSignatureOutputName(signature, i, p)
        })?;
        let tensor = handle("output", |p| {
            LiteRtGetSignatureOutputTensorByIndex(signature, i, p)
        })?;
        let needs = handle("output", |p| {
            LiteRtGetCompiledModelOutputBufferRequirements(self.compiled.0, index, i, p)
        })?;
        let buffer = buffer(&self.env, tensor, needs)?;
        Ok((CStr::from_ptr(name).to_owned(), buffer))
    }
}
/// The first signature of a model with one input. The buffers drop before the model they belong to.
pub struct Compiled {
    input: Owned,
    outputs: Vec<(CString, Owned)>,
    model: Loaded,
    signature: usize,
}
impl Compiled {
    pub fn open(device: Device, file: &str, signature: &CStr) -> Result<Self, String> {
        unsafe {
            let model = Loaded::open(device, file)?;
            let (index, signature) = find(&model.model, signature)?;
            let count = get("outputs", 0, |p| LiteRtGetNumSignatureOutputs(signature, p))?;
            let outputs = (0..count).map(|i| model.output(index, signature, i));
            Ok(Self {
                outputs: outputs.collect::<Result<_, _>>()?,
                input: model.input(index, signature)?,
                signature: index,
                model,
            })
        }
    }
    pub fn run(&mut self, rgb: &[u8]) -> Status {
        let outputs: Vec<_> = self.outputs.iter().map(|(_, b)| b.0).collect();
        unsafe {
            mapped(&self.input, WRITE, rgb.len(), |p| {
                p.copy_from_nonoverlapping(rgb.as_ptr(), rgb.len())
            })?;
            check(
                "inference",
                LiteRtRunCompiledModel(
                    self.model.compiled.0,
                    self.signature,
                    1,
                    &self.input.0,
                    outputs.len(),
                    outputs.as_ptr(),
                ),
            )
        }
    }
    pub fn output(&self, name: &CStr, count: usize) -> Result<Vec<u8>, String> {
        let found = self.outputs.iter().find(|(n, _)| n.as_c_str() == name);
        let (_, buffer) = found.ok_or("missing output")?;
        let size = 4 * count;
        unsafe {
            mapped(buffer, READ, size, |p| {
                std::slice::from_raw_parts(p, size).to_vec()
            })
        }
    }
}

#[test]
fn hides_later_entries() {
    // Root table at 12 with its vtable at 4. Field 0 points to a vector at 24.
    let words: [u32; 7] = [12, 6 | 8 << 16, 8, 8, 0, 4, 2];
    let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    shorten(&mut bytes, 0);
    assert_eq!(word(&bytes, 24), 1);
    assert_eq!(word(&bytes, 20), 4);
}
