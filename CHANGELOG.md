# Changelog

## [Unreleased]

### Added

- Explore camera tracking, Precision and Auto Refine in the [full walkthrough](media/Ghola.mp4?raw=true) and [72-image feature gallery](media/Features.md).

### Changed

- **Breaking:** setup also needs stable Rust with a native Windows linker, the `wasm32-unknown-unknown` target and Node.js 22.16 or later with npm. It uses them to build the viewer, which now calculates the sample heads in the browser with WebAssembly. Run Setup.cmd again after updating.
- Fast camera tracking runs in the browser with WebAssembly, so its frames are no longer sent to the local studio. GMR, fitting and the camera overlay still send frames to the studio on your computer.
- The head stays steadier when you hold still in Fast tracking and in the motion sample. Turns, expressions and gaze are not smoothed.

## 0.1.0 - 2026-12-22

- Fit and inspect a 3D head from a sample, photo or camera. Compare instant and guided Precision fits, inspect alignment and review Auto Refine changes.
- Save fits in the browser, restore them for review or delete them.
- Play the synthetic video alongside its tracked blue head. Pause, seek, replay or switch the quad grid off and on. The software renderer keeps the mesh visible without WebGL.
- Rebuild the sample from source on Windows and watch the [silent walkthrough](media/Ghola-v0.1.0.mp4?raw=true).
