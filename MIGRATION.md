# Ghola Rust and WebAssembly migration

This report covers the move from the Python version at `c9e2af7` via the hybrid milestone `acbe013`.

## What runs where

- The Windows x64 loopback server is Rust. It hosts the static UI, handles video byte ranges, accepts JPEG and binary packets, and owns per-connection capture state over WebSocket. Eight request threads submit bounded jobs to one inference thread so the model handles stay on their owner thread. Capture frames are not written to disk.
- MediaPipe's native C library handles detection for fitting and guidance. Rust runs the actual GMR and GLR LiteRT signatures, GMR on the GPU and GLR with CPU XNNPACK, including identity, expression, rotations, landmarks and variances. GMR uses 252×252 crops and GLR uses 448×448. The browser compatibility probe ran GLR. GMR failed to allocate tensors at XNNPACK node 1963 in Edge. The application uses native inference for both models and does not depend on that browser allocation.
- Rust performs perspective registration, camera fitting, guided capture, expression calibration and Auto Refine. The shared-shape solver uses five training views, regularized least squares with local pose and expression parameters, and two independent check views. It refines 100 identity modes with 54 expression offsets per view. This replaces the former JAX optimizer. It can produce different shapes, camera parameters and fit recommendations. Auto Refine tests the starting fit, camera-only and camera-plus-shape candidates on held-out angles before offering acceptance.
- Browser Fast uses MediaPipe Tasks Vision and a Rust WASM kernel. A reusable canvas takes live pixels directly. Only the GMR, fitting and registration paths send those images to localhost. Rust learns the 52-to-383 mapping from the synthetic clips and composes it with the GNM expression basis during preparation. Both Fast paths read 52 mesh rows per frame. This adds an approximately 11.1 MB generated basis. The full basis is still used for native GMR, sample playback and saved profiles.
- The 241-frame player reads precomputed packets synchronized to the film. A time-based head-only quaternion filter resets after discontinuities and runs chronologically for reproducible seeks. Eye and expression values remain untouched. Geometry, WebGL and the software fallback, lip contact, controls, local storage and browser tests use strict TypeScript. The sole tracked JavaScript is vendor Three.js. Generated JS and model artifacts remain ignored.
- Offline preparation uses FFmpeg for synthetic H.264 decode, BT.709 conversion, exact 2:1 area averaging and TurboJPEG quality 94. Rust builds topology, ambient visibility, lip anchors, the fitted portrait and motion cache. Bootstrap uses verified archives including two wheel containers for native DLLs. It never executes a Python package. See [notices](NOTICES.md).

## Reproduction on Windows x64

Tested with Node 22.16, npm, Rust 1.100.1, rustup, Edge, Windows curl and tar, and the x86_64-pc-windows-gnullvm toolchain with LLVM-MinGW on PATH. Set `CARGO_BUILD_TARGET` to the host triple if using explicitly targeted native builds. WASM builds always set their own target. Stop the local studio before rebuilding or running the developer gate so Windows can replace DLLs.

```powershell
.\Setup.cmd
.\Start.cmd
# In another shell with the same GHOLA_PORT, default 18658
npm test
cargo test --release --locked --features native
```

A fresh Git archive of `e5aa63c` had no generated files, Python environment, installed node modules or Cargo target directory. With Python absent from PATH (`where.exe python` failed), the two command files and npm tests passed. `GHOLA_MODEL_CACHE` pointed at the original checkout for digest-checked models and archives. Cargo and npm used their normal caches and network configuration. A completely cold network download was not tested. npm reported four moderate advisories. No forced dependency upgrades were applied.

## Synthetic verification

Only repository synthetic inputs were used. No personal camera access. The tests use headless Edge and canvas feeds with rejection, blank frames, pose correction and interrupted holds. They cover photo upload, camera fit, Fast/GMR switching, disconnects, Precision review, restore/delete, freeze/resume, both Auto Refine decisions, lens reuse, undo, mobile layout, drag/zoom, seek, wireframe and restart. Both WebGL and disabled-WebGL playback passed screenshot change checks. Eight native tests passed.

- Four real GMR portrait fits had maximum neutral vertex coordinate error 0.0165 mm against the stored samples. Maximum rotation entry difference was 0.0002982. The previous uniform 0.0001 threshold failed for rotations. The new regression checks use 0.0004 on rotation entries and a tighter 0.00002 on mesh, joints and displacement components. JPEG decode matched the original. Bilinear crop rounding differed by one intensity level for 602 channels on the inspected crop.
- On the guided fixture sequence, held-out error went from 0.898% for Instant to 0.728% for Precision. Both held-out views improved and all five expression ranges were captured. Auto Refine accepted a shape improvement for a deliberately perturbed synthetic profile and declined the unperturbed control. That control later proved too close to a limit: with software video conversion in the browser, the same profile was offered a shape change (jaw error up 0.09 points against the camera-only fit, limit 0.35, instead of 0.38). The tests now use a profile whose jaw already fits, which is declined either way. Recommendations near a limit can therefore differ between browsers. These checks establish behavior on fixtures only.
- The browser and Rust sample, motion and neutral profile packets compared exactly. Mesh triangle indices, cornea, edge list, colors, weights and lip contact data matched the legacy preparation. Six of 17,821 ambient visibility entries differed by 0.001. The newly fitted pilot neutral packet differs from the old one by up to 0.000137 across mixed channels.
- Across the 241 recomputed motion packets the largest absolute component difference from the Python reference was 5.96e-8. The clean and instrumented preparations produced identical motion file hashes. Median head step fell from 0.154° to 0.046° in the first 40 intervals. During the turn (intervals 44–79) the median changed from 0.8949° to 0.8952°.

## Fast profile

The hybrid run measured 32.6/41.6 ms browser and 20.12/52.80 ms Python (p50/p95). The final comparison uses all 241 identical synthetic 640×360 quality-94 JPEGs. The matching boundary starts with compressed bytes and ends with the output motion packet. Upload, response transport, presentation, rendering and the live loop's scheduling delay are excluded from those compute rows. Wall-clock medians and p95 are milliseconds per frame, including the first frame. Stage percentiles are independent and do not sum to the total.

| Workload | p50 | p95 |
| --- | ---: | ---: |
| Original Python process, JPEG to packet | 24.96 | 67.30 |
| Native Rust, JPEG to packet in the service thread | 16.72 | 43.30 |
| Native Rust including loopback fetch and reading response | 23.20 | 63.80 |
| Browser, JPEG to packet | 26.50 | 62.40 |
| Browser JPEG decode and initialization | 1.00 | 4.10 |
| Browser landmark detection on the decoded bitmap | 23.50 | 57.50 |
| Browser mapping, WASM expansion and packet copy | 1.10 | 2.80 |
| Browser direct canvas from already decoded pixels | 26.30 | 73.10 |
| NumPy full 383-mode expansion on precomputed inputs | 7.38 | 8.97 |
| WASM full 383-mode expansion on precomputed inputs | 3.84 | 4.67 |

An independently staged Python pass took 23.78/28.50 ms total, with 1.12/1.44 ms JPEG decoding, 14.93/18.62 ms detection and 7.44/9.02 ms after detection. Timing tails varied between runs. The staged browser run before composition spent 8.7 ms median after detection under concurrent load. The final 1.1 ms stage and reduced memory reads address that cost. Browser detection still dominates. The browser remains slower at the median than native and the original Python process on these JPEGs. Live Fast keeps frames in the browser and skips JPEG encoding. The direct-canvas benchmark draws a decoded JPEG onto a canvas and cannot measure real camera latency. The first browser JPEG took 268.4 ms, with the studio already loaded. The earlier optimized run measured 27.5/34.0 ms browser and 16.84/21.24 ms native. Benchmark results on this workstation are not guarantees for other devices.

The full 383-mode WASM replay matched the NumPy reference exactly. For live inference, maximum per-frame expression RMS errors against Python were 0.001855 mm for browser Fast and 0.000000625 mm for native Fast. Maximum browser head and eye rotation component errors were 0.0000694 and 0.000545. Maximum aperture error was 0.0000133. The player is a precomputed demonstration and contributes no live inference timing.

## GMR profile

GMR is a transformer with about 468 million 32-bit weights and roughly 112 billion multiply-accumulates per frame. On the CPU nearly all of the frame is that computation. The original Python path has the same cost, so the port did not introduce it. More threads help little: about 650 ms with 6 and 500 ms with 14 on an idle i5-13600K.

`src/compiled.rs` runs the same model file through LiteRT's compiled model API and the WebGPU accelerator from the pinned LiteRT 2.5.0 wheel. Two settings matter. Precision is fixed at 32 bits, because the accelerator's default 16-bit mode gives wrong GMR results (identity errors up to 27). The unused second signature is hidden in memory before loading, because LiteRT otherwise compiles it and keeps a second copy of the weights. The weights and the graph in use are unchanged. A startup check compares one portrait with its stored prediction and selects the CPU if the GPU disagrees.

These are milliseconds per loopback request over the 241 synthetic frames on an i5-13600K and RTX 3090, excluding the first request. Runs were sequential on a desktop in normal use, and CPU timings varied between about 0.6 and 1.3 s with other load.

| Workload | p50 | p95 |
| --- | ---: | ---: |
| Original Python process, without HTTP | 907 | 1249 |
| Native Rust on the CPU, `dd5855d` | 721 | 891 |
| Native Rust on the GPU | 63 | 68 |
| GPU, repeated on the final build under heavier load | 80 | 112 |

GMR inference is 45 to 50 ms of a GPU frame. Detection takes 8 to 14 ms, mesh expansion 6 to 9 ms, and decoding, cropping and transport 4 to 5 ms. In Edge, live GMR updated about every 110 ms, including JPEG encoding, drawing and the loop's 20 ms pause. The largest differences from `dd5855d` over all frames were 0.000004 in rotation entries and 0.00006 mm in expression offsets.

The first request at `dd5855d` took 2.3 s on an idle machine and 6.5 s under load. The GPU model takes 5 to 11 s to load, in the background at startup, and a GMR request made before it is ready waits for it. Process memory is 5.2 GB, against 5.9 GB before, with a 7.9 GB peak while loading.

`node --experimental-strip-types tests/gmr.ts --profile` repeats the measurement with the frames written by `tests.benchmark`. Without `--profile` it uses the fixtures. It is part of `npm test` and fails if GMR leaves the GPU or the median frame exceeds 150 ms. On a machine without a suitable GPU set `GHOLA_GMR` to `cpu` for both the studio and the tests.

## Developer checks

Only developer coverage tooling and the optional historical baseline comparison require Python. From the repository root after setup, use the same native toolchain and target as the build. Close Start.cmd before the gate. The gate starts its own loopback instance and re-runs preparation.

```powershell
rustup component add llvm-tools-preview
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install tree-sitter==0.27.0 tree-sitter-rust==0.24.2 tree-sitter-typescript==0.23.2
npm run gate
```

For a baseline comparison install the reference dependencies and run Start.cmd in a separate shell. The Python command extracts the original modules from `c9e2af7`, the last Python version on main, writes JPEG inputs and reference packets under target, validates the prepared motion file and runs WASM replay. The Node command measures browser and native inference on those inputs. Run outside the instrumented gate.

```powershell
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
.\.venv\Scripts\python.exe -m tests.benchmark
node --experimental-strip-types tests/player.ts --profile
```

## Complexity and coverage

The gate inventories first-party Rust and TypeScript functions, methods and closures including build scripts and tests. Tree-sitter starts at one and counts conditionals, loops, match arms, switch cases, catch, ternaries, short-circuit operators, optional chaining and Rust `?` within each function, excluding nested functions. CRAP is `CC² × (1 − coverage)³ + CC`. Scores use the unrounded fraction. Missing measurement points or any score at least 12 fail the gate. [CRAP.csv](CRAP.csv) is the checked-in snapshot of `target/crap.csv`.

Rust uses LLVM native line execution and source regions for closures without distinct lines. Each object is exported with its own profiles before merging by source location. The unit build exercises the shared core, the CLI invokes both signatures, and the instrumented service runs preparation plus browser-driven requests. The WASM artifact is tested directly for parity and speed. Rust execution coverage is native, so platform-specific WASM edges are not separately counted.

Browser application and fixture coverage comes from Istanbul statements and function-entry hits on the TypeScript source. Tool and test coverage uses Node V8 ranges with native type stripping. Nested calls on shared lines can need entry-count fallback. A callback serialized by Playwright can have zero Node hits despite executing in Edge. The gate retains those zeros. Coverage measures execution of statements or lines, not exhaustive branch or condition testing. The browser compatibility probe is diagnostic and its expected GMR allocation failure does not fail the gate.

### Final automated gate

The complete `npm run gate` run passed. Of 704 measured functions, 588 scored at most 4. None lacked a measurement point.

| Language | Functions | Median | At most 4 | Maximum | At least 12 | Zero recorded hits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust | 353 | 1 | 297 | 11.1411 | 0 | 2 |
| TypeScript | 351 | 2 | 291 | 11.2868 | 0 | 50 |

The largest scores are the WebSocket capture loop and the browser review function. Zero-hit production functions are opening GMR on the CPU, which the gate does not reach on a machine with a GPU, the missing-pilot-frame error adapter, notification expiry, cancellation during pending camera acquisition, the stalled camera signal hint and overlay expiry. The other 46 zero-hit TypeScript functions are in tools and tests. Their scores retain the zero coverage penalty. Remaining limits include a single Windows toolchain and Edge installation, the synthetic-only sample population, different optimizer numerics, and no real camera timing.
