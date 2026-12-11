<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Procedural media engine</h3>

<p align="center">
  <sub>Decode · Typeset · Path-trace · Simulate · Synthesize · Encode &nbsp;|&nbsp; Still · Sequence · Finished cut &nbsp;|&nbsp; CPU + Vulkan backends</sub>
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
  <img src="https://img.shields.io/badge/crates-30-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v3.5.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Still life rendered by Prism Engine">
</p>

<p align="center">
  <sub>Not a mock-up, engine output: 1200×675, 256 spp, path tracing + physical BSDF + ACES tone mapping. Scene source: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>875</b> files &nbsp;·&nbsp; <b>30</b> crates &nbsp;·&nbsp; <b>376k</b> lines of Rust &nbsp;·&nbsp; <b>5016</b> tests &nbsp;·&nbsp; <b>23.74 MiB</b> single-file package</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Contents</summary>

- [What the engine does](#capabilities)
- [Up and running in three minutes](#quickstart)
- [Write a scene](#one-scene)
- [Or just the Rust API](#rust-api)
- [A few things worth spelling out](#internals)
- [Engineering trade-offs](#engineering)
- [Architecture](#architecture)
- [Build and gates](#build-test)
- [Honest boundaries](#boundaries)
- [Compliance and license](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## What the engine does

Prism Engine puts decoding, typesetting, path tracing, physical simulation, audio synthesis, and final encoding on one pipeline. Feed it a `.prism` scene file or call it from Rust; it outputs a still, a frame sequence, or a finished cut.

Stills and video come from the same scene description. Freeze an instant and you get a still; advance along the timeline and record it and you get video. Both go through the same evaluation path.

Below, by stage. The full list is in the source.

### Reading in

Bitmap formats: PNG (8/16-bit, filter inversion), baseline JPEG (fixed-point IDCT, bit-identical across platforms), EXR (read and write, compression families, DWA), camera RAW, and frame-by-frame GIF and APNG. Audio reads WAV.

Scene formats: glTF, OBJ, and USDA import, plus the USD binary forms .usdc and .usdz. MaterialX node graphs cover 21 node types, 45 aliases, and 17 BSDF slots. Fonts load TTF and OTF through a four-level fallback: built-in, user, multi-script subsets, then math symbols.

### Typesetting and rendering

Typesetting covers OpenType parsing, GSUB/GPOS shaping, UAX #9 bidirectional text, four Arabic forms, and vertical layout. Formula typesetting handles sub/superscripts, fractions, radicals, matrices, and large operators. DSL v1 and v2 compile to a triple graph. On top sit five combinators: title card, lower third, split screen, Ken Burns, and morph between scenes, plus four transitions and morph, all sampleable at any instant.

Rendering uses path tracing with physical BSDFs: diffuse, specular, glass, metal, and subsurface. Glass and metal use stochastic inversion (Neumann-series Monte Carlo). Volumes use the Woodcock heterogeneous model.

Intersection splits two ways. Spheres, cylinders, cones, tori, and surfaces of revolution use analytic solutions, with quartics solved by Ferrari's closed form. On the GPU these become chord-tolerance tessellation plus SAH-BVH, with all four primitives at zero difference. Triangle meshes use SAH-BVH with stable sorting for deterministic builds. Meshes can also be baked to SDF for booleans, domain warping, and exact collision.

The texture pipeline covers UV, bilinear and trilinear filtering, 7-level mipmaps, normal and roughness maps, and sRGB decoding. Lighting is HDR environment plus IBL importance sampling with MIS. Other capabilities include geometry instancing (112 B instance slots plus shared local BLAS), Catmull-Clark subdivision with displacement, per-pixel adaptive sampling, multi-region participating media (disjoint regions with a priority order), hair strand geometry, and Marschner sampling.

The expression layer describes any integrable film with 10 pixel-blind primitives (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, with optional `func_φ`). All are total functions, non-truncating, and freely nestable, exposed through `Track::Field` and complete for integrable films under L¹. On top are 19 ready-made building blocks across five film categories: math explainers, mood pieces, 3D, data visualization, and motion graphics. They cover about 99% of everyday needs. Adding a Track type uses the `register_track!` declaration table, which reduces five edit sites to one with a compile-time exhaustiveness check. `Viewport` and `GroupTrack` support recursive nested composition, and the field evaluation context carries continuous time and resolution. Geometry adds marching squares isolines, procedural icospheres, a 3D camera, and scale_ruler / gauge / board3d.

### Motion

Rigid bodies, soft bodies, cloth, joints, fluids, and fracture share one XPBD solver: six parameter sets of the same constraint-projection loop. Others include FLIP smoke, particle systems (with AudioReactive), hair constraints and shading, flow fields, L-systems, cellular automata, reaction-diffusion, fractals, Voronoi, closed-form spring solutions, and keyframes.

### Color and sound

Secondary grading uses HSL selections plus RGB curves. There are cinematic, film, and anime presets, with separate settings for the draft, standard, and film tiers. Beyond blur, bloom, vignette, chromatic aberration, sharpen, glitch, and dissolve, there is halation bleed, dual-scale film grain derived in pixel space, and three-in-one denoising. NPR has four styles: toon, watercolor, halftone, and oil. Color management covers PQ and HLG transfer functions, linear sRGB to ACEScg conversion both ways, the ACES output transform, and OCIO configs turned into Q24 fixed-point 1D and 3D LUTs.

Sound is a built-in DAW kernel: PolyBLEP anti-aliased oscillator, closed-form ADSR envelope, 4 mood presets, a scale library with 12-TET, a functional-grammar state machine for chord progressions with voice leading, arpeggiator, step drum machine, and bar-and-beat grid. It also has hand-written SMF parsing, SFZ sampler, granular synthesis, physical modeling, spatial panning, effect chains, multitrack mixing, and peak-safe limiting. Beat, onset, and FFT analysis, AudioReactive baking, and loudness normalization are all supported. WAV 16/24/32-bit round-trips byte for byte.

### Output and integration

A private PRMV container (v2 and v3, with v3 reading v1 and v2) carries I/P-frame temporal coding, water-filling rate control, and qpel sub-pixel motion estimation; measured PSNR is +2.577 dB and size is down 21.6%. ffmpeg is probed at runtime: if installed, it pipes to H.264 or HEVC over stdin; if not, it falls back to MJPEG. There are also MP4 plus MJPEG containers, EXR sequences, a multi-process frame farm with resumable jobs (parallel MD5 equals serial MD5), and NLE time mapping with keyframes.

Integration points include three MCP stdio tools (`scene_check` / `render_submit` / `diagnose`), a node SDK with semantic-version negotiation and an example node package, a CLI (`render` / `preview` and others), an interactive editor with two preview tiers (Draft for geometric patterns, Real for low-spp, sharing the final frame's renderer byte for byte) plus subgraph-signature increments, batch manifest Cartesian products, and a hardware-encoder probe skeleton for three platforms (VideoToolbox / NVENC / VAAPI, with no backend wired).

On the side there is generative art: flow fields, L-systems, cellular automata, reaction-diffusion, Mandelbrot, Voronoi, vector draw-on, and charts. There is also a deterministic mock inference layer for storyboards, subtitles, and color cues: model weights are read as data, the multiply-add code is written in-house, and no ML framework is pulled in.

Each capability's limits are in [Honest boundaries](#boundaries).

<a id="quickstart"></a>
## Up and running in three minutes

```bash
# 1. Fetch the single-file source package and verify its SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/prism-engine-v3.5.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/SHA256SUMS.txt
grep 'v3.5.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Extract the unpack script embedded in the package (Node 18+, no npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-source.txt > unpack.cjs
node unpack.cjs                    # restores 875 files

# 3. Build and run the full test suite
cargo test --workspace --release     # 5016 passed / 0 failed

# 4. Write nothing, just watch it render
cargo run -p prism-app --release     # built-in demo scene
```

What you get is a standard Cargo workspace (30 crates under `src/`); from here it behaves like any Rust project. The first build takes a few minutes.

> Shortest path: skip steps 1 and 2 and just run `cargo run -p prism-app --release` in the publisher's full repository.

<a id="one-scene"></a>
## Write a scene

`.prism` is the engine's scene description language. Below is a complete, renderable three-second shot: sphere, material, orbit camera, directional light, duration, grade, and output spec, all in one text file.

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

A first line of `// prism-dsl 2` switches to the V3.0 front end: single-file form (assets locked by content hash), `seed` and `finish` as first-class fields, and any parameter drivable over time through named channels. No version header, or `// prism-dsl 1`, keeps the v2 path with byte-identical output. `render` compiles, evaluates frame by frame, and encodes straight into a container, with no intermediate frames on disk. Unsupported nodes produce an explicit `R5xxx` error and are never skipped silently.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Title frame rendered from DSL">
  <sub>Frame 10 of <code>examples/w2d_showcase.prism</code>: a 3D sphere, a text layer, a grade, and a fade track all sharing one timeline.</sub>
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

`render_pixel` is a pure function: scene, camera, sampling context, and pixel coordinate in, linear RGB out. With the same parameters it returns identical bits on any thread and in any call order, so parallel rendering needs no synchronization.

<a id="internals"></a>
## A few things worth spelling out

These are infrastructure inside the engine, separate from format support.

### Why audio can hang off the same timeline

The sound capabilities are listed above; here is how they run:

- **Every function is a pure function of its parameters**: the same score recomputed at any seek position yields bit-identical samples, with no dependency on playback history
- **AudioReactive is baked into a per-frame pure function**: frame N reads a fixed window, so skipping frames, playing backwards, or parallel chunking never changes the result
- **Mixing is offline-parallel linear algebra**: multitrack summing, fades, and peak-safe limiting, with no hidden state machine

> Boundary: AAC and mp3 encoding are not implemented in-house (patent history plus effort); they go through external ffmpeg.

### A definable kernel registry

Every node type in the engine is a particular solution of a kernel / lattice / dual triple. Third parties can statically register new solutions with `registry!` without touching the engine core:

- Static inclusion: the macro expands inside the defining crate, and `inventory` and proc-macros are forbidden, keeping the dependency count at zero
- Registration runs a three-question check (kernel form / lattice / dual); incomplete answers are rejected with a three-part error
- Official and custom solutions share one registry and are indistinguishable at runtime
- Mathematically this maps to the six inversion strategies for the operator equation `f = g + Kf` (exact, stochastic, local, regularized, iterative, spectral). Adding a feature means declaring a triple, not patching the render loop

### GPU: three paths, three states

| Backend | Status | Evidence |
| --- | --- | --- |
| **Vulkan** | Really runs | Compute and ray-tracing pipelines; verifiable without a GPU on Mesa's lavapipe software ICD; `render_scene` output is bit-identical (0 difference) to the CPU reference; `is_available()` is a compute and render self-check. There is also a five-stage wavefront path tracer (`render_wavefront_frame`, with generate / extend / connect / shade / accumulate kernels): 0 per-pixel difference from megakernel on the software ICD, 47.23 dB PSNR between 4 and 8 bounces. The shipping path is unchanged; the WebGPU leg was not sampled at runtime |
| **Metal** | Code-ready (no standalone Metal backend, not lit), not verified on hardware | Isomorphic port complete (historical asset), `is_available()` always false |
| **WebGPU** | Code-ready (T1/T2/T3 green), supported surface still Chrome and Edge only; T3 is 19/19 green on two devices with the same wasm (neither is a Chrome or Edge brand, so the brand item stays pending) | Feasibility assessment done (4–6 person-days of porting), render path landed in T03; 19/19 on real devices across 4 browser environments and 2 devices |

<a id="engineering"></a>
## Engineering trade-offs

A few trade-offs that run through the project:

- **No third-party code dependencies**: runtime and test dependencies are all in-repo `path` dependencies, with no `build.rs`, no native linking, and no network access at build time. The cost is that every format, algorithm, font, and codec is written here.
- **Bit-for-bit deterministic output**: fixed-point IDCT, fixed sampling sequences, and a four-dimensional configuration hash give identical bits on every platform for the same input.
- **Single-file distribution**: all source is merged into one UTF-8 text file and restored with `node unpack.cjs`, which makes one file easy to upload and download.

How determinism is checked: signature closure (change one parameter and the cache key must change), byte fixed points (USD and WAV round-trips, EXR compared byte for byte against official OpenEXR), packaging round-trip (packing twice gives the same SHA-256, and unpacking compares every file byte for byte), and golden test values (tolerance 1e-6, measured residual 4.53e-7). The SHA-256 of the v3.5.0 source package is `cb3ce4d8617ad21e0e3d74c464b025bdf3ef92ca4632573526bfc094d3ba52b0`.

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

The 30 crates, grouped by responsibility:

| Group | Crates |
| --- | --- |
| Core | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| Media I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Rendering | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` |
| Animation / generative | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Text / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| Advanced | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Sidecar (feature gate) | `prism-ffi-hwenc` |

Layout after unpacking:

| Path | Contents |
| --- | --- |
| `src/` | Source of the 30 crates (named `crates/` in the repository, reorganized for distribution) |
| in-package `Compliance/` | Zero-dependency verification, third-party notices, asset registry |
| `开发者指南.md` | Developer guide: getting started / architecture / math kernel / gates / extension |
| `tools/` | Gate and packaging scripts |
| `examples/` | `.prism` samples and node packages (read via `include_str!`, so a missing file breaks the build) |
| `.github/workflows/` | CI configuration |

> Design documents (`docs/设计/`) live only in the publisher's full repository and are not distributed; the demo crate `prism-anim-demo` is not packaged either.

<a id="build-test"></a>
## Build and gates

```bash
cargo test --workspace --release      # 5016 passed / 0 failed / 0 ignored
cargo xtest                           # equivalent alias
cargo test -p prism-core --release    # single-crate smoke test

node tools/ghost_guard.mjs --check    # ghost-write defense: G1 redefinition / G2 strict superset / G3 top-level docs / G4 build
node tools/hygiene_scan.mjs           # hygiene: lists leftover internal terms and exits 1 on a hit
node tools/compliance_check.mjs       # compliance self-check: must pass 9/9
node tools/compliance_check.mjs --self-test  # reverse proof: must fail, proving the criteria discriminate
node tools/pack_source_txt.mjs --verify      # pack and unpack round-trip, byte by byte
```

- Full suite: 5016 passed / 0 failed / 0 ignored, 262 test binaries, all cores in release mode.
- CI has seven jobs: ghost-write defense, build plus full tests, wasm32 build, WGSL static check, bitstream interop against official OpenEXR, Node-host cross-check, and package size plus first-frame trend.
- The hygiene scan still has hits: the distributed documentation layer is clean, the rest sit in source comments and repository-only files. The script keeps leftovers visible and fixable one by one.

Four zero-dependency gate scripts (Node only): ghost-write defense with a reverse self-test, open-source hygiene scan, compliance self-check (9/9 pass plus 8/8 must-fail proofs), and a pack round-trip check. A gate has two outcomes, pass or fail.

<a id="boundaries"></a>
## Honest boundaries

These are explicitly unsupported today:

- **DNG compression**: `Compression=1/7/8` is supported (including 32946 Deflate), but real camera models have not been validated with samples. Values 6, 34892, 34712, and 52546 are rejected structurally.
- **mp3 / AAC / FLAC**: decoding goes through an external ffmpeg probe; encoding is not implemented in-house. Install ffmpeg, or stay on WAV.
- **2D vector path rasterization on GPU**: lit and matching Vulkan SPIR-V and WebGPU/WGSL compute kernels, byte-identical to the CPU scanline; it falls back to CPU when no device is present. 3D curved primitives keep their existing GPU stack-traversal path and are outside this scope.
- **Metal**: code-ready but with no standalone backend and not lit; `is_available()` is always false and it has not been verified on hardware. It can be wired up once Apple hardware and a standalone backend task exist.
- **WebGPU**: code-ready, but the supported surface is still Chrome and Edge; 4 browser environments / 2 devices / 2 artifact builds each pass 19/19, the hardware adapter is confirmed (`isFallbackAdapter=false`), and the desktop tier is untested.
- **Hardware encoding**: a probe skeleton for three platforms, with no implementation.
- **GPU speedup**: correctness verified only on lavapipe; real-GPU speedup is neither measured nor given a number, since lavapipe figures are pseudo-values.
- **Hygiene scan**: existing hits in source comments are being cleaned one by one, and the script tracks them.

<a id="compliance"></a>
## Compliance and license

Third-party code dependencies are zero, verified by self-check:

- **C1 Zero third-party code**: runtime and test dependencies are all in-repo `path` dependencies; no `build.rs`, no native link directives; `Cargo.lock` contains only in-repo packages.
- **C2 Complete asset registry**: all five asset entries have their main-table fields; fonts are distributed under SIL OFL 1.1 with the full license text next to the font at `src/prism-text/font_data/LICENSE`.
- **C3 Third-party notices**: `Compliance/THIRD-PARTY-NOTICES.md` explicitly separates data assets from code dependencies.

Apache License 2.0, see [`LICENSE`](../LICENSE). When redistributing, keep the notices and asset registry under `Compliance/`.

<p align="center">
  <sub>The hero image and the DSL screenshot are both rendered by the engine itself; parameters are in the captions and in <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
