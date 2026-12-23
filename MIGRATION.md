# Rust and WebAssembly migration

Branch `holsee/ghola-rust-wasm` started at fetched `origin/main` commit `c9e2af7`. The implementation is hybrid. Python is still required to start the studio.

## Execution paths

- The viewer loads compiled strict TypeScript from `public/generated`. The shared Rust library uses 253 identity coefficients, 383 expression coefficients, four joints and 17,821 vertices. The browser reconstructs all four samples, motion clips and neutral comparison profiles using the original GNM basis. The basis alone is about 136 MB. WASM SIMD and sufficient memory for the basis and a temporary download are required.
- Live Fast animation uses the local MediaPipe Face Landmarker in Edge. TypeScript calculates aperture and applies profile calibration. Rust fits a regularized expression mapping from four synthetic clips and computes eye rotation and the full expression displacement in WASM. The Fast viewer does this after a fit without sending each frame to the service. This detector runs on the UI thread.
- The pilot uses 241 precomputed motion packets synchronized to video time. The player filters the head rotation in chronological order once so seeking does not depend on playback history. Fast filters by video time and resets after tracking loss, a driver change or a time discontinuity. The 120 ms resting time constant releases between 0.35 and 1.2 degrees. Registration and GMR keep their original pose.
- Native Rust runs the pinned GMR and GLR signatures through the LiteRT 2.5.0 C API with XNNPACK. A local process per model reads fixed-size RGB crops from stdin. The Windows library comes from the pinned Python wheel. The explicit XNNPACK delegate matters here. Using the C interpreter without that delegate took around 13 seconds per portrait. The service uses the shared Rust DLL for fit packets, GMR motion and Fast tracking including overlay motion. The model arena stays on one executor thread.
- The existing Python loopback service, image decoding and detection for fitting, guidance, OpenCV registration, camera refinement, JAX Precision solver, Auto Refine and offline topology/contact generation remain. The original NumPy and interpreter paths are available for comparison with `GHOLA_REFERENCE=1`. The ordinary viewer uses WASM even when this environment variable is set. The saved-profile keys and binary layouts are unchanged. Some Playwright test fixtures still contain inline browser scripts in Python.
- The browser LiteRT compatibility probe runs GLR with a synthetic zero crop. GMR loads with input shape 1 × 252 × 252 × 3 and the expected output signatures. On this Edge installation, invoking the 1.87 GB model failed at XNNPACK delegate node 1963 during tensor allocation. Production GMR uses the native runtime. The probe is diagnostic and can fail independently of the quality gate.

## Reproduce on Windows x64

Follow [setup](README.md#install-on-windows-x64). Stop the studio before rebuilding native binaries. This checkout was tested with Node 22.16, Python 3.12, Rust 1.100.1, the `x86_64-pc-windows-gnullvm` target and LLVM-MinGW on PATH. Set `CARGO_BUILD_TARGET` to that triple if cross-compiling from the Windows GNU toolchain. A standard native Rust installation can use the host target. The test harness uses loopback ports 19659 and 18763.

```powershell
rustup target add wasm32-unknown-unknown
rustup component add llvm-tools-preview
.\Setup.cmd
.\.venv\Scripts\python.exe -m pip install playwright==1.66.1 tree-sitter==0.27.0 tree-sitter-rust==0.24.2 tree-sitter-typescript==0.23.2
cargo test
npm run build
npm run gate
.\.venv\Scripts\python.exe -B -m tests.run test_guidance test_fit test_pilot tests.jitter tests.live tests.signatures
```

The gate runs the instrumented Edge fixtures, Precision and Auto Refine tests, packet replay, the model probe, Rust unit tests and native signature execution. Use `npm run probe` separately to see just the model compatibility result. Only synthetic images, video or blank inputs are used. No personal capture or external publication was performed.

## Metrics and limitations

`target/crap.csv` records file, start position, name, complexity, coverage point count, coverage fraction and CRAP. The gate rejects a function with zero measurement points or a raw score of at least 12. The formula is `C² × (1 − coverage)³ + C`. Complexity starts at one. Tree-sitter counts branches, loops, conditional expressions, short-circuit operators, optional chains, catches, Rust match arms and error propagation in each function separately. Nested functions have their own rows. This is a source-level convention. Macro expansions and generated glue are outside its scope.

Rust coverage comes from native LLVM line execution including both signature processes. Browser application coverage comes from Istanbul statement counts over three Edge exercises, including snapshots before reload. Empty methods use function entry counts. TypeScript utilities and test drivers use Node V8 ranges mapped to source lines with native type stripping, with invocation counts for inline functions. Playwright callbacks serialized into Edge from test drivers can show zero Node hits. Native data does not measure WASM execution, and line/statement coverage does not establish branch coverage. Timing and parity tests exercise the actual WASM binary independently. Python, vendor code and generated output are outside this gate.

## Synthetic measurements

The 241-frame live comparison decodes identical 640 × 360 quality-94 JPEGs for both paths. The Python timing covers local processing without HTTP. The Edge timing starts with a JPEG Blob and ends with the motion packet, before the head filter, rendering and transfer back to the test. The isolated replay measures the packet operation on already inferred coefficients, excluding detector and model initialization.

- The first live run measured Python Fast at 21.24 ms median and 30.11 ms p95, and Edge Fast at 33.0 ms median and 41.6 ms p95. First-frame times were 99.6 and 522.2 ms respectively. The browser path was slower on this host. The largest per-frame expression RMS difference was 0.00186 mm. The maximum aperture difference was 0.0000133.
- With precomputed coefficients, NumPy took 7.92 ms median and 9.35 ms p95. WASM took 3.63 and 4.20 ms. All 241 motion packets matched exactly in this run.
- The sample, motion and neutral profile comparison against the original service had a maximum absolute difference of 5.07e-7. On pilot frames 0–40, median and p95 consecutive head angle fell from 0.154° and 0.340° to 0.045° and 0.093°. During frames 44–80, median movement changed from 0.893° to 0.881°. All non-root channels were unchanged. This does not establish physical camera latency or device-specific performance.

## Gate result

| Language | Functions | Median | At most 4 | Maximum | At least 12 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust | 36 | 1 | 33 | 9 | 0 |
| TypeScript | 238 | 2 | 185 | 11.287 | 0 |

All functions had measurement points. Twenty-nine TypeScript functions recorded zero hits, including 16 in the browser application. Zero coverage is included in the formula. The highest TypeScript score was the comparison review function. The Rust maximum was the regularized linear solver. [Per-function results](CRAP.csv) are a snapshot of this test run.

Setup completed against a populated model cache and the pinned GNM checkout. npm reported four moderate dependency advisories during installation. No automatic major-version dependency changes were applied. Native compilation, strict TypeScript checks for browser and tooling, the WASM build, four Rust tests, the synthetic guidance and service tests, Precision, Auto Refine and both WebGL and software pilot playback passed. The final four portrait fits took 2.15, 1.06, 1.32 and 1.26 seconds on this machine. A clean machine installation and a real webcam were not tested.

The final 241-frame rerun measured Python Fast at 20.12/52.80 ms median/p95 and browser Fast at 32.6/41.6 ms. The isolated replay was 7.27/8.54 ms in NumPy and 3.53/4.01 ms in WASM, with zero packet error. The native signature regression used one synthetic portrait crop. GLR pixel positions and variances and GMR identity, expression and rotation tensors matched the pinned interpreter exactly. The second GMR invocation took 1.24 seconds in Rust versus 1.19 seconds in the reference. Two calls per backend are only a smoke measurement. The final sample/profile comparison against the hybrid service had maximum absolute error 4.18e-7.
