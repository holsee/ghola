# Ghola

Fit a 3D face from a portrait or camera, then check how the mesh follows a turn or a smile. Ghola runs on your computer.

[![Ghola demo showing a face split between a portrait and a blue 3D mesh](https://i.ytimg.com/vi/zcXhzKejtNc/maxresdefault.jpg)](https://youtu.be/zcXhzKejtNc)

**[Watch the Ghola demo on YouTube](https://youtu.be/zcXhzKejtNc)**

[Watch or download the full walkthrough](media/Ghola.mp4?raw=true) · 3:59 · Silent 1080p MP4 · [Browse all 72 screenshots](media/Features.md)

[Install on Windows](#install-on-windows-x64) · [Try the motion sample](#try-the-motion-sample) · [Work with a fit](#work-with-a-fit)

The walkthrough feeds a prerecorded synthetic avatar into a simulated webcam. Ghola fits the face and draws the mesh directly over the feed. For guided poses and expressions, the recording holds a selected frame at each prompt.

## Install on Windows x64

This branch uses Rust, browser WebAssembly and strict TypeScript. See the [migration report](MIGRATION.md) for implementation boundaries and verification.

Install stable Rust with rustup and a native Windows linker, Node.js 22.16 or later with npm, curl, tar and a recent Edge browser. Allow several GB for dependencies, build outputs and models. From the repository root in PowerShell run

```powershell
.\Setup.cmd
.\Start.cmd
```

Open [the local studio](http://127.0.0.1:18658/) and keep the terminal open. Stop it with Ctrl+C. After the first setup, run only Start.cmd. To use a different free loopback port set `$env:GHOLA_PORT = '18767'` before starting and use that port in the URL.

Setup verifies the pinned model and native library downloads with SHA-256. It builds the local Rust service, browser WebAssembly, strict TypeScript, topology, lip contact and 241 sample motion packets. Set `GHOLA_MODEL_CACHE` to another installation directory to reuse downloads listed in [bootstrap.ts](bootstrap.ts). The first run needs npm, Cargo and rustup access. Python is unnecessary for installation, use or the application tests.

## Try the motion sample

[![The prerecorded subject turns and smiles beside a separate blue 3D head in the motion player](media/preview.gif)](media/Ghola.mp4?raw=true)

[Watch or download the Demo](https://github.com/holsee/ghola/blob/main/media/Ghola-v0.1.0.mp4?raw=true)

1. Open **Synthetic motion sample** in the studio. Playback starts automatically. The synthetic clip needs no camera permission.
2. Watch the face turn, then pause and drag the timeline to the smile. Toggle **Wireframe** above the blue face to inspect the underlying shape.
3. Select **Replay** to start again or **Exit sample** to return to your previous selection.

The viewer displays the original video and a separate 3D head. Setup fits a neutral portrait and tracks all 241 video frames. The video clock selects each pose and expression. Differences around the eyes and mouth reflect the fit. The sample demonstrates motion only. Precision and Auto Refine use their own guided captures.

## Work with a fit

Choose a sample or a clear front-facing photo. Drag the head to turn it and use the wheel to zoom. For live tracking select **Use camera** and grant permission. Follow the guided Precision poses, compare the instant and precision fits and keep the one you prefer. You can undo an accepted refinement. Stop the camera when finished.

The server binds to loopback. Images and motion are processed locally. Saving a fit writes face data to this browser's local storage for this origin. Use the profile controls to review or delete it. Keep the service local and use only images you have permission to process.

GMR fits and live GMR tracking use the graphics card through Direct3D 12. The studio loads the model in the background at startup and prints `gmr-gpu ready` when it is done. That needs about 5 GB of memory and 2 GB of graphics memory. If the card is missing, or its results do not match a stored reference, the studio prints the reason and uses the processor, which takes most of a second per frame. Set `$env:GHOLA_GMR = 'cpu'` before starting to choose the processor yourself. Fast tracking does not use this model.

WebGL 2 gives the smoothest motion. Without it the viewer draws the same geometry in software. Slower systems may skip frames to follow the video clock.

### Compare fits

Rotate **Instant** and **Precision** together to see where their profiles differ, then choose the fit you prefer.

[![Instant and Precision meshes turned to the same angle with their test scores alongside](media/screenshots/linked-rotation.png)](media/screenshots/linked-rotation.png)

### Check the camera alignment

[![A cyan face mesh follows a head turn in Ghola's mirrored camera overlay](media/screenshots/camera-overlay.png)](media/screenshots/camera-overlay.png)

Freeze the overlay and lower the wire opacity to inspect the lips. In **Auto Refine**, compare both check angles before accepting or discarding a change.

[![Auto Refine compares the original overlay with a camera-only adjustment and shows cheek, jaw and landmark errors](media/screenshots/camera-recommendation.png)](media/screenshots/camera-recommendation.png)

[Explore the full feature gallery](media/Features.md) for guided poses, expression controls and saved profiles.

## Checks

With Start.cmd running, use `npm test` from another terminal for synthetic Edge capture, fitting, registration, saved profiles and playback with WebGL and software rendering. Use `cargo test --features native` for native tests. See [migration measurements](MIGRATION.md) for the separate developer coverage gate and baseline comparison.

See [release notes](CHANGELOG.md), the [O'Saasy licence](LICENSE.md) and [third-party and media notices](NOTICES.md).
