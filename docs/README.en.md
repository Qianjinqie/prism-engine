<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Procedural media engine</h3>

<p align="center">
  <sub>Decode · Typeset · Path-trace · Simulate · Synthesize · Encode &nbsp;|&nbsp; Still · Sequence · Finished cut</sub>
</p>

<p align="center">
  <a href="../README.md">中文</a>
  · <b><a href="README.en.md">English</a></b>
  · <a href="README.de.md">Deutsch</a>
  · <a href="README.es.md">Español</a>
  · <a href="README.fr.md">Français</a>
  · <a href="README.ja.md">日本語</a>
  · <a href="README.ko.md">한국어</a>
  · <a href="README.pt-BR.md">Português</a>
  · <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="License">
  <img src="https://img.shields.io/badge/tests-all%20passed-brightgreen.svg" alt="Tests">
  <img src="https://img.shields.io/badge/crates-37-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v4.0.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Still life rendered by Prism Engine">
</p>

<p align="center">
  <sub>Not a mock-up — engine output: 1200×675 · 256 spp · path tracing + physical BSDF + ACES tone mapping. Scene source: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>1017</b> files · <b>37</b> crates · <b>411k</b> lines of Rust · <b>5319</b> tests · <b>25.09 MiB</b> single-file package</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Contents</summary>

- [What the engine can do](#capabilities)
- [Up and running in three minutes](#quickstart)
- [Write a scene](#one-scene)
- [Or just the Rust API](#rust-api)
- [A few designs worth spelling out](#internals)
- [Engineering trade-offs](#engineering)
- [Architecture](#architecture)
- [Build and gates](#build-test)
- [Honest boundaries](#boundaries)
- [Compliance](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## What the engine can do

Prism Engine threads decoding, typesetting, path tracing, physics simulation, audio synthesis, and finished-cut encoding into one pipeline. Feed it a `.prism` scene file, or call the Rust API; it outputs a still, a frame sequence, or a finished cut.

Stills and video come from the same scene description. Freeze one instant and you get a still; advance along the timeline and record it and you get video. Both go through the same evaluation path.

Below is the walkthrough by stage; the full list is in the source.

### Reading in

Bitmaps: PNG (8/16-bit, filter inversion), baseline JPEG (fixed-point IDCT, bit-identical across platforms), EXR (read/write, compression families, DWA), camera RAW, and frame-by-frame GIF and APNG. Sound reads WAV.

Scene formats cover glTF, OBJ, and USDA, and it can also decode USD binary `.usdc` and `.usdz`; the export write side covers glTF / OBJ / USD as well, with lossless round-trips. MaterialX node graphs read 21 node types, 45 aliases, and 17 BSDF slots. Fonts load TTF/OTF with a four-level fallback: built-in → user → multi-script seed subsets → math symbols.

### Composing and painting

Typesetting covers OpenType parsing, GSUB/GPOS shaping, UAX #9 bidirectional text, four Arabic forms, and vertical layout. Formula typesetting handles sub/superscripts, fractions, radicals, matrices, and large operators. The DSL compiles v1/v2 to a triple graph. On top sit five high-level combinators (title card / lower third / split screen / Ken Burns / scene morph), plus four transitions and morph, all sampleable at any instant.

Rendering uses path tracing with physical BSDFs: diffuse, specular, glass, metal, subsurface. Glass and metal go through stochastic inversion (Neumann-series Monte Carlo). Volumes use the Woodcock heterogeneous model. The rendering side also offers spectral rendering, SVGF-OIDN denoising, per-pixel adaptive sampling, physical cameras with distortion / flare, ACEScg and NPR style presets; long-tail criteria are reachable through the delivery chain.

Intersection takes two routes. Spheres, cylinders, cones, tori, and surfaces of revolution use analytic solutions, with quartics solved by Ferrari's closed form; on the GPU this becomes chord-tolerance-controlled tessellation plus an SAH-BVH, with zero difference across the four primitives. Triangle meshes use an SAH-BVH with stable sorting for deterministic builds. Meshes can also be baked to SDF for booleans, domain warping, and exact collision.

The texture pipeline covers UV, bilinear and trilinear filtering, 7 mip levels, normal and roughness maps, and sRGB decoding. Lighting is HDR environment plus IBL importance sampling with MIS. The rest includes geometry instancing (112 B instance slots plus shared local BLAS), Catmull-Clark subdivision and displacement, per-pixel adaptive sampling, multi-region participating media (disjoint regions plus a priority total order), hair strand geometry and Marschner sampling.

The expression layer uses 10 pixel-blind primitives (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, optionally `func_φ`) to describe any integrable film; the primitives are total, non-truncating, and arbitrarily nestable, with `Track::Field` as the general exit, complete under L¹. On top are 19 ready-made building blocks (math explainers, emotional shorts, 3D, data visualization, motion graphics) covering about 99% of day-to-day needs. Extending a Track family uses the `register_track!` declaration table, collapsing the five places to change into one with compile-time exhaustiveness checking; `Viewport` / `GroupTrack` support nested recursive composition, and the field-evaluation context now carries continuous time and resolution. On the approximation side it offers rational approximation (total-function division), spectral methods (sin / cos / exp), wavelets (Haar) and polynomial optimization (Cheb basis change): Padé pole families are reconstructed exactly, analytic families converge exponentially, and Cheb basis changes measurably cut error, backed by a math proof document. On the geometry side there are marching-squares contours, procedural icospheres, a 3D camera, scale_ruler / gauge / board3d, plus a set of 3D modeling verbs (extrude / bevel / inset / loopcut / knife / bridge, decimate / remesh, skeletal skinning, Bezier / NURBS / loft) and a 35+ block registry; 3D completeness is a constructive-capability claim, not an approximation argument.

### Moving

Rigid bodies, soft bodies, cloth, joints, fluids, and fracture share a single XPBD solver — essentially six parameter sets of the same constraint-projection loop. Beyond that: FLIP smoke, particle systems (with AudioReactive), hair constraints and shading, flow fields, L-systems, cellular automata, reaction-diffusion, fractals, Voronoi, plus closed-form springs and keyframes.

### Grading and sound

Secondary grading uses HSL selections plus RGB curves. There are cinematic, film, and anime presets, with parameters for each of the draft / standard / film tiers. Besides blur, bloom, vignette, chromatic aberration, sharpen, glitch, and dissolve, there is halation, dual-scale film grain derived in pixel space, and a three-in-one denoiser. NPR offers four style presets: toon, watercolor, halftone, oil. Color management covers PQ / HLG transfer functions, linear sRGB ↔ ACEScg, the ACES output transform, and turning config.ocio into a Q24 fixed-point 1D/3D LUT.

Sound is a built-in DAW kernel: PolyBLEP anti-aliased oscillators, closed-form ADSR envelopes, 4 mood presets, a scale library and 12-TET, a functional-grammar state machine for chord progressions with voice leading, an arpeggiator, a step drum machine, and a bar-and-beat grid. Also hand-written SMF parsing, SFZ sampler, granular synthesis, physical modeling, spatial panning, effects chains, multitrack mixing, and peak-safe limiting. Beat / onset / FFT, AudioReactive baking, and loudness normalization are all supported. WAV 16/24/32-bit byte-exact round-trip. The audio side also has a one-dimensional E* expression system (`AudioExpr`) covering synthesis, mixing, spatialization and effects — any audio can be produced.

### Output and integration

A private PRMV container (v2/v3, v3 reads v1/v2) with I/P-frame temporal coding, water-filling rate control plus qpel sub-pixel motion estimation, measured at PSNR +2.577 dB and −21.6% size. Containers and codecs are written in-house for FLAC, MKV and MP4 (zero third-party crates, real playable bitstreams), with Metal VideoToolbox producing real bitstreams; MJPEG has stepped back from the default, and AVI / MP4 / MKV multi-container is supported. There are also EXR sequences, a multi-process frame farm (resumable, parallel MD5 == serial MD5), and NLE time mapping with keyframes.

Entry points include three MCP stdio tools (`scene_check` / `render_submit` / `diagnose`), a node SDK (semantic-version negotiation plus an example node package), a CLI (`render` / `preview` / `film` and other subcommands), an interactive editor with two preview tiers (Draft geometric patterns, Real low spp, same source as the final cut, byte-identical, with subgraph-signature increments), a Web code viewport (code on the left, image on the right, two switchable tiers, AI via external MCP), batch manifest Cartesian products, and a hardware-encoder probe skeleton for three platforms (VideoToolbox / NVENC / VAAPI). A unified film description makes picture, audio, field, probe, AOV and interaction state first-class tracks, with three modes sharing one state tree; previously disconnected capabilities are all reachable from the delivery chain, and the film's audio track is verified by ffprobe as real non-silent PCM.

On the side sit generative art (flow fields, L-systems, cellular automata, reaction-diffusion, Mandelbrot, Voronoi, vector draw-on and charts) and a deterministic mock AI inference layer (storyboard / subtitles / color cues): model weights are read as data, the multiply-add code is written in-house, and no ML framework is pulled in. There are also digital twins (CSV / voxel-field import, optical-thermal and force-deformation coupling, probes, arbitrary-room acoustic RIR), synthetic data (15-channel AOV / G-Buffer, domain randomization, dataset pipeline, 4K HEVC), games (input / state machine / replay, destruction, gameplay primitives, dynamic mixing, playable demo) and a single-file terminal (1.49 MiB offline HTML, annotation tool, persistence).

The limits of each capability are in [Honest boundaries](#boundaries).

<a id="quickstart"></a>
## Up and running in three minutes

```bash
# 1. Fetch the single-file source package and verify its SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/prism-engine-v4.0.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/SHA256SUMS.txt
grep 'v4.0.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Extract the unpack script embedded in the package (Node 18+ only, no npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v4.0.0-source.txt > unpack.cjs
node unpack.cjs                    # restores 1017 files

# 3. Build and run the full test suite
cargo test --workspace --release     # 5319 passed / 0 failed

# 4. Write nothing, just watch it render
cargo run -p prism-app --release     # built-in demo scene
```

After unpacking you get a standard Cargo workspace (37 crates under `src/`); from there it behaves like any Rust project. The first build takes a few minutes.

> Shortest path: skip steps 1 and 2 and just run `cargo run -p prism-app --release` in the publisher's full repository.

<a id="one-scene"></a>
## Write a scene

`.prism` is the engine's scene description language. Below is a complete, directly renderable three-second shot — sphere, material, orbit camera, directional light, duration, grade, and output spec all written in one text file.

```prism
scene "spin_red_ball" {
    sphere ball {
        radius 1.0
        material {
            albedo #c0392b
            roughness 0.3
            metalness 0.05
        }
    }

    camera main {
        orbit {
            center 0,0,0
            radius 8.0
        }
        fov 45
    }

    light sun {
        direction (1.0, -1.0, -0.5)
        color #fff4e6
        intensity 3.0
    }
}

timeline {
    duration 3s
    fps 12
}

aesthetic {
    teal-orange
    contrast 1.12
    filmic
}

output {
    resolution 480x270
    format frames
}
```

```bash
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # frame sequence
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # finished movie in one call
```

A first line of `// prism-dsl 2` switches to the V3.0 front end: single-file form (assets locked by content hash), `seed` and `finish` as first-class fields, and any parameter drivable over time through named channels. No version header, or `// prism-dsl 1`, keeps the v2 path with byte-identical output. `render` compiles, evaluates frame by frame, and encodes straight into a container with no intermediate frames on disk. Unsupported nodes produce an explicit `R5xxx` error, never a silent skip.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Title frame rendered from DSL">
  <sub>Frame 10 of `examples/w2d_showcase.prism`: a 3D sphere, a text layer, a grade, and a fade track all sharing one timeline.</sub>
</p>

<a id="rust-api"></a>
## Or just the Rust API

If you would rather skip the DSL, call the library directly. This is the skeleton of the hero image; the full scene is 190 lines, see [`docs/gallery/gallery.rs`](gallery/gallery.rs).

```rust
use prism_core::node::EvalCtx;
use prism_math::Vec3;
use prism_rt::camera::Camera;
use prism_rt::integrator::{render_pixel, MaterialKind, RenderParams, Scene, Sphere};

let scene = Scene {
    spheres: vec![(
        Sphere { center: Vec3::new(0.0, 0.6, 0.0), radius: 0.6 },
        MaterialKind::Lambert { albedo: Vec3::new(0.8, 0.2, 0.15) },
    )],
    ..Default::default()
};
let cam = Camera::new(
    Vec3::new(0.0, 1.2, 4.8),   // eye
    Vec3::new(0.0, 0.72, 0.0),  // target
    Vec3::new(0.0, 1.0, 0.0),   // up
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 256 samples per pixel, up to 10 bounces

// One pixel: scene, camera, sampling context, pixel coordinate, resolution, params
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` is a pure function: scene, camera, sampling context, and pixel coordinate in; linear RGB out. With the same parameters it returns identical bits regardless of thread or call order, so parallel rendering needs no synchronization.

<a id="internals"></a>
## A few designs worth spelling out

The following are infrastructure inside the engine, unrelated to format support.

### Why audio can hang off the same timeline

What sound can do is in the previous section; here is how it runs:

- **Every function is a pure function of its parameters**: the same score recomputed at any seek position yields bit-identical samples, with no dependency on playback history
- **AudioReactive is baked into a per-frame pure function**: frame N reads a fixed window, so skipping frames, playing backwards, or parallel chunking never changes the result
- **Mixing is offline-parallel linear algebra**: multitrack summing plus fades plus peak-safe limiting, with no hidden state machine

> Boundary: AAC / mp3 encoding is not implemented in-house (patent history plus effort); it goes through external ffmpeg.

### A definable kernel registry

Every node type in the engine is a particular solution of a "kernel + lattice + dual" triple. Third parties can statically register new solutions with `registry!`, without touching the engine core:

- Static inclusion: the macro expands inside the defining crate; `inventory` and proc-macros are forbidden, keeping the dependency count at zero
- Registration performs a three-question check (kernel form / lattice / dual); incomplete answers are rejected with a three-part error
- Official and custom solutions share one registry and are indistinguishable at runtime
- Mathematically this maps to the six inversion strategies for the operator equation `f = g + Kf` (exact / stochastic / local / regularized / iterative / spectral). Adding a feature means declaring a triple, not patching the render loop

### GPU: three backends, all really running

| Backend | Status | Evidence |
| --- | --- | --- |
| **Vulkan** | Really runs | Compute + rendering pipelines; runs on lavapipe, output **bit-identical (0 difference)** to the CPU reference; `is_available()` is a compute ∧ render self-check. A five-stage wavefront path tracer (`render_wavefront_frame`, generate / extend / connect / shade / accumulate kernels) is pixel-for-pixel 0 difference from the megakernel, 4 vs 8 bounces at PSNR 47.23 dB |
| **Metal** | Really runs | Real compute + rendering dispatch on macOS 26 Apple Paravirtual, bit-exact against the CPU reference |
| **WebGPU** | Really runs | Real run on SwiftShader + headed Chromium, cross-checked against the CPU reference; delivery chain works |

All three backends run real compute + representative kernels on hardware, SKIP is forbidden, and the anti-false-green self-test is retained.

<a id="engineering"></a>
## Engineering trade-offs

A few trade-offs that run through development:

- **No third-party code dependencies**: runtime and test dependencies are all in-repo `path` dependencies, with no `build.rs` and no native linking, and builds don't hit the network. The cost is that every format, algorithm, font, and codec is written here.
- **Bit-for-bit deterministic output**: fixed-point IDCT, fixed sampling sequences, a four-dimensional configuration hash; identical input gives identical bits on every platform.
- **Single-file distribution**: all source is merged into one UTF-8 text file and restored with `node unpack.cjs`, making uploads and downloads convenient.
- **Explicit rejection of invalid input**: physics steps (XPBD / SPH / hair / camera motion) return structured errors for non-finite or non-positive values; field coupling construction (`CoupledState::new`) rejects non-finite ambient temperature and light/stress fields (TW2008 / TW2009); divergence is caught by `DivergenceDetector`. Boundary inputs never silently produce NaN.

How determinism is checked: signature closure (change one parameter, the cache key must change), byte fixed points (USD / WAV round-trips, EXR bitstream compared against official OpenEXR), packaging round-trip (packing twice gives the same SHA-256; unpack compares every byte), golden test values (tolerance 1e-6, measured residual 4.53e-7). On the CPU side SIMD covers x86_64 AVX2 and aarch64 NEON with a scalar fallback, and cross-path bit identity is a hard line; on the GPU side the wavefront physics-kernel benchmark really runs on all three backends. The SHA-256 of the v4.0.0 source package is `def1cd5324504065232f6da36ed9ece8006e12f191ab7467d02ec944ad8d8e95`.

<a id="architecture"></a>
## Architecture

```mermaid
flowchart LR
    IN["Input<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Compose<br/>prism-dsl<br/>node graph · channels · timeline"]
    DSL --> RT["Evaluate<br/>2D raster · 3D path tracing<br/>physics · particles · generative art"]
    DSL --> AU["Audio<br/>prism-audio<br/>synthesis · arrangement · mixing"]
    RT --> FX["Post<br/>grade · bloom · denoise · NPR"]
    FX --> OUT["Deliver<br/>PRMV · ffmpeg · EXR sequences"]
    AU --> OUT
```

37 crates grouped by responsibility:

| Group | Crates |
| --- | --- |
| Core | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| Media I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Rendering | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` · `prism-v4render` |
| Animation / generative | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Text / UI | `prism-text` · `prism-code` · `prism-app` |
| Advanced | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Cross-domain / delivery | `prism-twin` · `prism-synth` · `prism-game` · `prism-terminal` · `prism-webview-wasm` · `prism-film` |
| Sidecar (feature gate) | `prism-ffi-hwenc` |

Layout after unpacking:

| Path | Contents |
| --- | --- |
| `src/` | Source of the 37 crates (named `crates/` in the repository, reorganized for distribution) |
| in-package `Compliance/` | Zero-dependency verification, third-party notices, asset registry |
| `开发者指南.md` | Developer guide: getting started / architecture / math kernel / gates / extension |
| `tools/` | Gate and packaging scripts |
| `examples/` | `.prism` samples and node packages (read via `include_str!`, so a missing file breaks the build) |
| `.github/workflows/` | CI configuration |

> Design documents (`docs/设计/`) live only in the publisher's full repository and are not distributed; the demo crate `prism-anim-demo` is not packaged either.

<a id="build-test"></a>
## Build and gates

```bash
cargo test --workspace --release      # 5319 passed / 0 failed / 0 ignored
cargo xtest                           # equivalent alias
cargo test -p prism-core --release    # single-crate smoke test

node tools/ghost_guard.mjs --check    # ghost-write defense: G1 redefinition / G2 strict superset / G3 top-level docs / G4 build
node tools/hygiene_scan.mjs           # hygiene: lists every leftover internal term (file:line), exits 1 on a hit
node tools/compliance_check.mjs       # compliance self-check: must pass 9/9
node tools/compliance_check.mjs --self-test  # reverse proof: must fail, proving the criteria discriminate
node tools/pack_source_txt.mjs --verify      # pack and unpack round-trip, byte by byte
```

- Full suite: 5319 passed / 0 failed / 0 ignored, 292 test binaries, all cores (release).
- CI has seven green jobs: ghost-write defense, build + full tests, wasm32 build, Node-host tests, DWA cross-implementation check, WGSL static check, macOS Metal compute pipeline.
- The hygiene scan still has hits: the distributed documentation layer is clean, the rest sit in source comments and repository-only files. The script keeps leftovers visible and fixable one by one, not pretending the tree is spotless.

Four zero-dependency gate scripts (Node only): ghost-write defense (including a reverse self-test), open-source hygiene scan, compliance self-check (9/9 pass plus 8/8 must-fail proofs), and a pack round-trip check. A gate has exactly two outcomes: pass, or fail.

<a id="boundaries"></a>
## Honest boundaries

Here is what is explicitly unsupported or partially supported today:

- **DNG compression**: supports `Compression=1/7/8` (including 32946 Deflate), but real camera models have not been validated with samples; values 6/34892/34712/52546 are rejected structurally.
- **mp3 / AAC**: decoding goes through external ffmpeg probing; encoding is not implemented in-house; FLAC is written in-house (zero third-party crates, real playable bitstreams). Install ffmpeg, or just use WAV.
- **2D vector path rasterization on GPU**: lit; Vulkan SPIR-V and WebGPU/WGSL compute follow the same formula, byte-identical to the CPU scanline; automatically falls back to CPU when no device is present. 3D curved primitives use the existing GPU stack traversal and are outside this scope.
- **Metal**: real compute + rendering runs on macOS 26 Apple Paravirtual, bit-exact against the CPU reference; this backend is only available on Apple platforms.
- **WebGPU**: real run on SwiftShader + headed Chromium, cross-checked against the CPU reference, delivery chain works; requires a WebGPU-capable browser environment.
- **Hardware encoding**: probe skeleton for three platforms; Metal VideoToolbox produces real bitstreams.
- **GPU speedup**: correctness verified only on lavapipe; real-GPU speedup is not measured and no number is written. The lavapipe numbers are pseudo-values.
- **Hygiene scan**: existing hits in source comments, cleaned one by one; the script tracks them.

<a id="compliance"></a>
## Compliance

Third-party code dependencies are zero, verified by self-check:

- **C1 Zero third-party code**: runtime and test dependencies are all in-repo `path` dependencies; no `build.rs`, no native link directives; `Cargo.lock` contains only in-repo packages.
- **C2 Complete asset registry**: all five asset entries have their main-table fields; fonts are distributed under SIL OFL 1.1 with the full license text next to the font at `src/prism-text/font_data/LICENSE`.
- **C3 Third-party notices**: `Compliance/THIRD-PARTY-NOTICES.md` explicitly separates data assets from code dependencies.

Apache License 2.0, see [`LICENSE`](../LICENSE). When redistributing, keep the notices and asset registry under `Compliance/`.

<p align="center">
  <sub>The hero image and DSL screenshot are both rendered by the engine itself; parameters are in the captions and in <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
