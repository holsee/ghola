# Ghola

Fit a 3D face from a portrait or camera, then check how the mesh follows a turn or a smile. Ghola runs on your computer.

[![Ghola demo showing a face split between a portrait and a blue 3D mesh](https://i.ytimg.com/vi/zcXhzKejtNc/maxresdefault.jpg)](https://youtu.be/zcXhzKejtNc)

**[Watch the Ghola demo on YouTube](https://youtu.be/zcXhzKejtNc)**

[Watch or download the full walkthrough](media/Ghola.mp4?raw=true) · 3:59 · Silent 1080p MP4 · [Browse all 72 screenshots](media/Features.md)

[How it works](#how-it-works) · [Run it locally](#run-it-locally) · [Try the motion sample](#try-the-motion-sample) · [Work with a fit](#work-with-a-fit)

The walkthrough feeds a prerecorded synthetic avatar into a simulated webcam. Ghola fits the face and draws the mesh directly over the feed. For guided poses and expressions, the recording holds a selected frame at each prompt.

## How it works

Ghola is an independent project. It is not a Google product. It uses face models that Google publishes, and everything around those models is Ghola's own Rust and TypeScript code. It does not include or run [Google's GNM Python code](https://github.com/google/GNM).

**Ghola's own code**

- The local studio, written in Rust. It serves the page, runs the models and never sends images to another computer.
- Turning model output into a 3D mesh, in Rust for both the studio and the browser.
- Fast tracking in the browser with WebAssembly, and the filter that keeps a still head steady.
- Camera fitting, guided Precision capture, Auto Refine and the overlay that lines the mesh up with the camera.
- The viewer, with WebGL and software rendering.

**Models from Google**, downloaded during setup and checked against fixed SHA-256 values in [bootstrap.ts](bootstrap.ts)

| Model | File | What it does |
| --- | --- | --- |
| [GNM v4](https://huggingface.co/google/gnm-v4) | `head.npz` | The 3D head itself: its average shape, and how identity and expression change it. Every mode uses it. |
| [GMR v4](https://huggingface.co/google/gmr-v4) | `model.tflite` | Predicts identity, expression and pose for that head from one image. |
| [GLR v4](https://huggingface.co/google/glr-v4) | `glr.tflite` | Finds 729 detailed face landmarks, used to refine a fit. |
| [MediaPipe Face Landmarker](https://ai.google.dev/edge/mediapipe/solutions/vision/face_landmarker) | `face.task` | Finds the face, its pose and 52 expression scores. |

LiteRT and MediaPipe, also from Google, are the libraries that run these models. Licences are in the [notices](NOTICES.md).

**What each mode uses**

| Mode | Runs in | Models | Then |
| --- | --- | --- | --- |
| Fast tracking | Browser | MediaPipe | Ghola maps the expression scores onto the GNM head |
| GMR tracking | Studio | MediaPipe, GMR | Ghola builds the mesh from the prediction |
| Fit a photo | Studio | MediaPipe, GMR | Ghola builds the mesh from the prediction |
| Fit from the camera | Studio | MediaPipe, GMR, GLR | Ghola refines the face shape against the landmarks |
| Precision, Auto Refine | Studio | MediaPipe, GMR, GLR | Ghola solves for one shape across several guided views and tests it on views it did not use |
| Camera overlay | Studio | MediaPipe, GLR, and GMR if selected | Ghola lines the mesh up with the camera image |

## Run it locally

There are two ways to run Ghola. Both serve the same page to a browser on the same computer.

| | Windows | Docker |
| --- | --- | --- |
| Systems | Windows x64. Tested on Windows 11. | Any computer that runs x64 Linux containers. Tested with Docker Desktop on Windows. |
| GMR runs on | Graphics card with Direct3D 12, or the processor | Processor only |
| One GMR frame (i5-13600K, RTX 3090) | About 65 to 80 ms on the graphics card, 720 ms on the processor | About 400 ms |
| You install | Rust, Node.js | Docker |
| Free memory | 8 GB | 8 GB available to Docker |
| Free disk | 5 GB | 8 GB, most of it for the build |

Both download about 2 GB the first time. Fast tracking runs in the browser, so it is equally quick with either.

### Windows

Install these first:

- [Git](https://git-scm.com/).
- [Rust](https://rustup.rs/) through rustup. Accept its offer to install the Visual Studio C++ build tools if you do not have them.
- [Node.js](https://nodejs.org/) 22.16 or later.
- A current Microsoft Edge or Chrome.

Then, in PowerShell:

```powershell
git clone https://github.com/holsee/ghola.git
cd ghola
.\Setup.cmd
.\Start.cmd
```

Setup downloads the models, builds the studio and prepares the samples. When Start.cmd prints `Ghola http://127.0.0.1:18658`, open <http://127.0.0.1:18658/>. After the first time, run only Start.cmd. After pulling new changes, run Setup.cmd again.

GMR loads in the background and prints `gmr-gpu ready` when it can be used. That takes 5 to 11 seconds, about 5 GB of memory (up to 8 GB while loading) and 2 GB of graphics memory.

If the graphics card is missing, or its results do not match a stored reference, the studio prints the reason and uses the processor. To choose the processor yourself, run `$env:GHOLA_GMR = 'cpu'` before Start.cmd.

Stop the studio with Ctrl+C.

### Docker

You need Docker with Compose, and an x64 processor.

```sh
git clone https://github.com/holsee/ghola.git
cd ghola
docker compose up --build
```

The first start downloads the models into a volume, which later starts reuse. When it prints `Ghola http://127.0.0.1:18658`, open <http://127.0.0.1:18658/>. GMR is ready a few seconds later, after `gmr-cpu ready`, and uses about 6 GB of memory at its peak.

Stop it with Ctrl+C. `docker compose down` removes the container and keeps the models. `docker compose down --volumes` also deletes the models.

The image has no graphics card support. The studio accepts connections only from your own computer: Compose publishes the port to 127.0.0.1, and the studio refuses requests that name any other address.

### Using the page

- **Use the exact address.** The studio answers to `127.0.0.1` only. `localhost` gives "Forbidden".
- **Camera.** Choose **Use camera** and allow it when the browser asks. Images are processed on your computer. The samples need no camera.
- **Another port.** Set `GHOLA_PORT` before starting, for example `$env:GHOLA_PORT = '18767'` in PowerShell or `GHOLA_PORT=18767 docker compose up`, and use that port in the address.

### If something goes wrong

| What you see | What to do |
| --- | --- |
| "Forbidden" | Open `http://127.0.0.1:18658/`, not `localhost`. |
| "Cannot start local studio" | Another program uses the port. Close it or set `GHOLA_PORT`. |
| "Run Setup.cmd first" | Setup did not finish. Run it again and read the first error. |
| "Checksum mismatch" | A download is damaged. Delete the file it names and run setup again. |
| Setup cannot replace a file | Stop the studio, then run Setup.cmd again. |
| `link.exe` not found | Install the Visual Studio C++ build tools, then open a new terminal. |
| `gmr-cpu` instead of `gmr-gpu` on Windows | Read the reason printed above it, and update the graphics driver. Everything still works, more slowly. |
| The container stops while GMR loads | Give Docker at least 8 GB of memory. |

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

WebGL 2 gives the smoothest motion. Without it the viewer draws the same geometry in software. Slower systems may skip frames to follow the video clock.

### Compare fits

Rotate **Instant** and **Precision** together to see where their profiles differ, then choose the fit you prefer.

[![Instant and Precision meshes turned to the same angle with their test scores alongside](media/screenshots/linked-rotation.png)](media/screenshots/linked-rotation.png)

### Check the camera alignment

[![A cyan face mesh follows a head turn in Ghola's mirrored camera overlay](media/screenshots/camera-overlay.png)](media/screenshots/camera-overlay.png)

Freeze the overlay and lower the wire opacity to inspect the lips. In **Auto Refine**, compare both check angles before accepting or discarding a change.

[![Auto Refine compares the original overlay with a camera-only adjustment and shows cheek, jaw and landmark errors](media/screenshots/camera-recommendation.png)](media/screenshots/camera-recommendation.png)

[Explore the full feature gallery](media/Features.md) for guided poses, expression controls and saved profiles.

## Tests and development

With the studio running, run the browser tests from another terminal. They use Edge and synthetic images, never your camera:

```sh
npm ci
npm test
```

The last test fails if GMR is not on a graphics card or takes more than 150 ms per frame. Set `GHOLA_GMR` to `cpu` in that terminal to skip those two checks. The run then prints `SKIPPED`.

Other checks:

```sh
cargo test --release --features native
cargo fmt --check
npm run lint
```

The [CI workflow](.github/workflows/ci.yml) runs on every pull request. It checks formatting, lints and Rust tests on Linux, runs setup, all browser tests and the coverage gate on Windows, and builds and tests the Docker image. Hosted runners have no suitable graphics card, so CI runs GMR on the processor and cannot check graphics card results or speed. Run `npm test` on Windows before changing GMR.

To work on Ghola without installing Rust or Node.js, open the repository in an editor that supports [dev containers](https://containers.dev/). Inside it, prepare and start the studio with:

```sh
node --experimental-strip-types bootstrap.ts
cargo build --release --features native
npm run build
target/release/studio prepare
target/release/studio
```

`GHOLA_MODEL_CACHE` can name another checkout to copy downloads from. The coverage gate needs Python with [tests/requirements.txt](tests/requirements.txt) and the rustup `llvm-tools` component. See the [migration report](MIGRATION.md) for measurements.

See [release notes](CHANGELOG.md), the [O'Saasy licence](LICENSE.md) and [third-party and media notices](NOTICES.md).
