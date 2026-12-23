# Changelog

## [Unreleased]

### Added

- Explore camera tracking, Precision and Auto Refine in the [full walkthrough](media/Ghola.mp4?raw=true) and [72-image feature gallery](media/Features.md).
- Run Ghola in Docker with `docker compose up --build`. GMR runs on the processor there and takes about 400 ms per frame on the development machine. The page is still available only at 127.0.0.1 on your own computer.
- Develop in a dev container without installing Rust or Node.js.

### Changed

- **Breaking:** the studio is now a Rust program, and Python is not needed to set it up or run it. Setup needs stable Rust with rustup and a native Windows linker, Node.js 22.16 or later with npm, curl and tar. Install those and run Setup.cmd again after updating. Start.cmd, the address and `GHOLA_PORT` work as before, and saved fits still load.
- Precision, camera fitting and Auto Refine use a new solver. Face shapes, scores and recommendations can differ from those in 0.1.0.
- Fast camera tracking runs in the browser with WebAssembly, so its frames are no longer sent to the local studio. GMR, fitting and the camera overlay still send frames to the studio on your computer.
- The head stays steadier when you hold still in Fast tracking and in the motion sample. Turns, expressions and gaze are not smoothed.
- Live GMR tracking and face fitting run on the graphics card when it supports Direct3D 12. A live GMR frame took 63 ms instead of 721 ms on the development machine (RTX 3090). Run Setup.cmd again to get the accelerator library. GMR now loads in the background when the studio starts, using about 5 GB of memory and 2 GB of graphics memory. Without a suitable card it runs on the processor at the previous speed.

### Removed

- The Python server, its modules and the Python test scripts. Use Start.cmd to run the studio and `npm test` to run the browser tests.

## 0.1.0 - 2026-12-22

- Fit and inspect a 3D head from a sample, photo or camera. Compare instant and guided Precision fits, inspect alignment and review Auto Refine changes.
- Save fits in the browser, restore them for review or delete them.
- Play the synthetic video alongside its tracked blue head. Pause, seek, replay or switch the quad grid off and on. The software renderer keeps the mesh visible without WebGL.
- Rebuild the sample from source on Windows and watch the [silent walkthrough](media/Ghola-v0.1.0.mp4?raw=true).
