<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">程序化媒体引擎</h3>

<p align="center">
  <sub>解码 · 排版 · 路径追踪 · 物理仿真 · 音频合成 · 成片编码 &nbsp;|&nbsp; 单帧 · 帧序列 · 成片</sub>
</p>

<p align="center">
  <b><a href="README.md">中文</a></b>
  · <a href="docs/README.en.md">English</a>
  · <a href="docs/README.de.md">Deutsch</a>
  · <a href="docs/README.es.md">Español</a>
  · <a href="docs/README.fr.md">Français</a>
  · <a href="docs/README.ja.md">日本語</a>
  · <a href="docs/README.ko.md">한국어</a>
  · <a href="docs/README.pt-BR.md">Português</a>
  · <a href="docs/README.ru.md">Русский</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue.svg" alt="License">
  <img src="https://img.shields.io/badge/tests-all%20passed-brightgreen.svg" alt="Tests">
  <img src="https://img.shields.io/badge/crates-30-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v3.5.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Prism Engine">
</p>

<p align="center">
  <sub>不是效果图，是引擎输出：1200×675 · 256 spp · 路径追踪 + 物理 BSDF + ACES 色调映射 <br>场景源码 <a href="docs/gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a></sub>
</p>

<p align="center">
  <sub><b>875</b> 个文件 &nbsp;·&nbsp; <b>30</b> 个 crate &nbsp;·&nbsp; <b>37.6 万</b> 行 Rust &nbsp;·&nbsp; <b>5016</b> 条测试 &nbsp;·&nbsp; <b>23.74 MiB</b> 单文件</sub>
</p>

<!-- TOC-START -->
<details>
<summary>目录</summary>

- [引擎能做什么](#capabilities)
- [三分钟跑起来](#quickstart)
- [写一段场景](#one-scene)
- [或者只用 Rust API](#rust-api)
- [几个值得说清的设计](#internals)
- [工程上的取舍](#engineering)
- [架构](#architecture)
- [构建与门禁](#build-test)
- [诚实的边界](#boundaries)
- [合规与许可](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## 引擎能做什么

Prism Engine 把解码、排版、路径追踪、物理仿真、音频合成和成片编码串成一条流水线。输入一段 `.prism` 场景文本，或者从 Rust 代码调用，输出单帧、帧序列或成片。

静帧和视频来自同一份场景描述。定住某一刻就是静帧，沿时间轴推进并录制就是视频。两者走同一套求值路径。

下面按环节说，完整清单在源码里。

### 读进来

位图支持 PNG（8/16 bit，做滤波逆运算）、基线 JPEG（定点 IDCT，跨平台逐位一致）、EXR（读写、压缩族、DWA）、相机 RAW，以及逐帧的 GIF 和 APNG。声音读 WAV。

场景格式支持 glTF、OBJ、USDA，也能解 USD 二进制的 .usdc 和 .usdz。MaterialX 节点图能读 21 种节点、45 个别名、17 个 BSDF 槽。字体装载 TTF/OTF，按「内置 → 用户 → 多语种子集 → 数学符号」四级回退。

### 排与画

排版覆盖 OpenType 解析、GSUB/GPOS 整形、UAX #9 双向、阿拉伯四态和竖排。公式排版支持上下标、分式、根号、矩阵和大型算子。DSL 的 v1/v2 编译成三元组图。上层有五个组合子：片头、人名条、分屏、肯·伯恩斯、场景变形，加四种转场和 morph，任意时刻可采样。

渲染用路径追踪配物理 BSDF：漫反射、镜面、玻璃、金属、次表面。玻璃和金属走随机逆（Neumann 级数蒙特卡洛）。体积用 Woodcock 异质模型。

求交分两条路。球、柱、锥、环、旋转曲面走解析解，四次方程用 Ferrari 闭式解；GPU 侧改成弦高受控的三角化加 SAH-BVH，四种图元零差异。三角网格配 SAH-BVH，稳定排序保证构建确定性。网格还能烘焙成 SDF，用于布尔、域变形和精确碰撞。

纹理管线覆盖 UV、双线性与三线性、7 级 mip、法线与粗糙度贴图、sRGB 解码。光照是 HDR 环境光加 IBL 重要性采样与 MIS。其余能力包括几何实例化（112 B 实例槽加共享局部 BLAS）、Catmull-Clark 细分与位移贴图、逐像素自适应采样、多层参与介质（互斥区域加优先级全序）、毛发曲线几何与 Marschner 采样。

表达层用 10 个像素盲原语（`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`，可选 `func_φ`）描述任意可积影片，原语全函数、不截断、可任意嵌套，以 `Track::Field` 作通用出口，在 L¹ 下完备。上层给了 19 个开箱即用的高层积木（数学科普、情绪短片、3D、数据可视化、动态图形），覆盖约 99% 的日常需求。扩展一类 Track 用 `register_track!` 声明表，把要改的 5 处收敛为 1 处，编译期穷尽检查；`Viewport` / `GroupTrack` 支持嵌套组递归合成，场求值上下文补齐了连续时间与分辨率。几何侧另有 marching squares 等值线、程序化 icosphere、3D 相机、scale_ruler / gauge / board3d。

### 动起来

刚体、软体、布料、关节、流体和破碎共用一套 XPBD 求解器，本质上是同一个约束投影循环的六组参数。其余还有 FLIP 烟雾、粒子系统（带 AudioReactive）、毛发约束与着色、流场、L 系统、元胞自动机、反应扩散、分形、Voronoi，以及 Spring 解析解和关键帧。

### 调色与声音

二级调色用 HSL 选区加 RGB 曲线。cinematic、film、anime 三套预设，草稿、标准、电影三档各有参数。除了 blur、bloom、vignette、色差、sharpen、glitch、dissolve，还有 halation 渗光、按像素域派生的双尺度胶片颗粒和三合一降噪。NPR 有 toon、watercolor、halftone、oil 四种风格。色彩管理覆盖 PQ/HLG 传输函数、线性 sRGB 与 ACEScg 互转、ACES 输出变换，以及把 config.ocio 落成 Q24 定点 1D/3D LUT。

声音是一套内置 DAW 内核：PolyBLEP 防混叠振荡器、ADSR 闭式包络、4 个情绪预设、音阶库与 12-TET、和弦进行的功能语法状态机与声部引导、琶音器、step 鼓机、小节节拍网格。此外有手写 SMF 解析、SFZ 采样器、颗粒合成、物理建模、空间声像、效果器链、多轨混音和峰值防削波。节拍 / onset / FFT、AudioReactive 烘焙、响度归一都支持。WAV 16/24/32 bit 逐字节往返。

### 输出与接入

私有 PRMV 容器（v2/v3，v3 可读 v1/v2）配 I/P 帧时序编码，water-filling 率控加 qpel 子像素运动估计，实测 PSNR +2.577 dB、体积 −21.6%。ffmpeg 在运行时探测：装了就从 stdin 管道转 H.264/HEVC，没装就降级 MJPEG。另有 MP4 + MJPEG 容器、EXR 序列、多进程帧农场（断点续算，并行 MD5 等于串行 MD5）、NLE 时间映射与关键帧。

接入口有 MCP stdio 三工具（`scene_check` / `render_submit` / `diagnose`）、节点 SDK（语义化版本协商加示例节点包）、CLI（`render` / `preview` 等子命令）、双档预览的交互式编辑器（Draft 出几何图案、Real 出低 spp，与成片同源、逐字节相同，配子图签名增量）、batch manifest 笛卡尔积，以及三平台硬编探测骨架（VideoToolbox / NVENC / VAAPI，未接后端）。

旁路还有生成艺术（流场、L 系统、元胞自动机、反应扩散、Mandelbrot、Voronoi，矢量 draw-on 与图表）和一层确定性的 mock AI 推理（分镜、字幕、色彩提示）：模型权重当数据读，乘加代码自己写，不引 ML 框架。

每项能力的限制写在[诚实的边界](#boundaries)。

<a id="quickstart"></a>
## 三分钟跑起来

```bash
# 1. 取单文件源码包，顺便校验 SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/prism-engine-v3.5.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/SHA256SUMS.txt
grep 'v3.5.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. 抽出包内的解包脚本（只需 Node 18+，不需要 npm install）
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-source.txt > unpack.cjs
node unpack.cjs                    # 还原 875 个文件

# 3. 编译并跑全量测试
cargo test --workspace --release     # 5016 passed / 0 failed

# 4. 什么都不写，先看它出片
cargo run -p prism-app --release     # 内置演示场景
```

解包后是标准 Cargo workspace（`src/` 下 30 个 crate），后续和普通 Rust 项目一样。首次编译需要几分钟。

> 最短路径：跳过第 1、2 步，直接在发布方的完整仓库里 `cargo run -p prism-app --release`。

<a id="one-scene"></a>
## 写一段场景

`.prism` 是引擎的场景描述语言。下面是一段完整、可直接渲染的 3 秒镜头，球体、材质、环绕相机、方向光、时长、调色和输出规格都写在同一份文本里。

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # 帧序列
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # 一次出成片
```

首行写 `// prism-dsl 2` 走 V3.0 前端：单文件形态（资产按内容哈希锁定），`seed` 和 `finish` 是一等字段，任意参数可用命名通道按时间驱动。不写版本头或写 `// prism-dsl 1` 走 v2，产物逐字节不变。`render` 编译后逐帧求值、直接编码封装，中间不落临时帧。不支持的节点会得到明确的 `R5xxx` 错误，不会静默跳过。

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="DSL 渲染的标题帧">
  <sub>`examples/w2d_showcase.prism` 的第 10 帧：同一个场景里，3D 球体、文字层、调色与淡入淡出轨道共用一条时间线</sub>
</p>

<a id="rust-api"></a>
## 或者只用 Rust API

不想写 DSL 可以直接调库。下面是门面图的骨架；完整场景 190 行，见 [`docs/gallery/gallery.rs`](docs/gallery/gallery.rs)。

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
    Vec3::new(0.0, 1.2, 4.8),   // 视点
    Vec3::new(0.0, 0.72, 0.0),  // 看向
    Vec3::new(0.0, 1.0, 0.0),   // 上方向
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 每像素 256 样本，最多 10 次弹射

// 单像素：场景、相机、采样上下文、像素坐标、分辨率、参数
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` 是纯函数：输入场景、相机、采样上下文和像素坐标，输出线性 RGB。同样的参数，无论在哪个线程、以什么顺序调用，结果逐位相同，并行渲染因此不需要同步。

<a id="internals"></a>
## 几个值得说清的设计

下面几样属于引擎内部的基础设施，和格式支持无关。

### 音频为什么能挂在同一条时间线上

声音能做什么看上一节，这里说它怎么运行：

- **每个函数是参数的纯函数**：同一段乐谱在任意 seek 位置重算，采样值逐位一致，不依赖播放历史
- **AudioReactive 烘焙成帧级纯函数**：第 N 帧读固定窗，跳帧、倒放、并行分块都不改变结果
- **混音是可离线并行的线性代数**：多轨求和加淡入淡出和峰值防削波，没有隐藏状态机

> 边界：AAC / mp3 编码不自研（专利历史包袱加工程量），走外部 ffmpeg 协作。

### 可定义核库

引擎里每个节点类型都是一个「核 + 格 + 对偶」三元组的特解。第三方可以用 `registry!` 静态注册新特解，不改引擎核心：

- 静态汇入：宏在定义 crate 内展开，禁 `inventory` / proc-macro，保持零依赖
- 注册时三问校验（核形式 / 格 / 对偶），答不齐直接拒绝并给三段式报错
- 官方特解与自定义特解走同一张注册表，运行时无差别
- 数学上对应算子方程 `f = g + Kf` 的六种求逆策略（精确 / 随机 / 局部 / 正则化 / 迭代 / 谱）。接新特性是声明三元组，不用往渲染循环里打补丁

### GPU：三条路径，三种状态

| 后端         | 状态                                                                                             | 证据                                                                                                                                                                                                                                                                                                           |
| ---------- | ---------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Vulkan** | 真实运行                                                                                           | compute + 光追双管线；Mesa lavapipe 软件 ICD 上无 GPU 可验证；`render_scene` 出帧与 CPU 参考**逐字节 0 差异**；`is_available()` 是 compute ∧ render 双自检。另有 wavefront 五段式路径追踪（`render_wavefront_frame`，generate/extend/connect/shade/accumulate 五 kernel）：与 megakernel 在软件 ICD 上逐像素 0 差异，4 vs 8 弹射 PSNR 47.23 dB；产品出片路径不变，WebGPU 腿运行时未采 |
| **Metal**  | 代码就绪（不提供独立 Metal 后端，不点亮），未实机验证                                                                 | 同构移植完成（历史资产），`is_available()` 恒 false                                                                                                                                                                                                                                                                        |
| **WebGPU** | 代码就绪（T1/T2/T3 绿），对外支持面仍限 Chrome/Edge；T3 已在 2 台真机各 19/19 全项通过（同一份 wasm）（非 Chrome/Edge 品牌，品牌项待验） | 可行性评估完成（迁移量 4–6 人日），渲染路径 T03 落地；真机 19/19（4 个浏览器环境 / 2 台设备）                                                                                                                                                                                                                                                   |

<a id="engineering"></a>
## 工程上的取舍

几个贯穿开发的取舍：

- **不引第三方代码依赖**：运行期和测试依赖全是仓内 `path` 依赖，没有 `build.rs`、没有原生链接，构建不联网。代价是每种格式、算法、字体和编解码器都得自己写。
- **输出逐字节确定**：定点 IDCT、固定采样序列、四维配置哈希，同输入跨平台逐位一致。
- **单文件分发**：全部源码合并成一个 UTF-8 文本，用 `node unpack.cjs` 还原，方便上传和下载。

确定性怎么验的：签名闭包（改一个参数，缓存键必变）、字节不动点（USD / WAV 往返一致，EXR 与官方 OpenEXR 跨实现对拍）、打包回环（两次打包 SHA-256 一致，解包逐文件逐字节比对）、测试黄金值（容差 1e-6，实测残差 4.53e-7）。v3.5.0 源码包的 SHA-256 是 `cb3ce4d8617ad21e0e3d74c464b025bdf3ef92ca4632573526bfc094d3ba52b0`。

<a id="architecture"></a>
## 架构

```mermaid
flowchart LR
    IN["输入<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["编排<br/>prism-dsl<br/>节点图 · 属性通道 · 时间线"]
    DSL --> RT["求值<br/>2D 光栅 · 3D 路径追踪<br/>物理 · 粒子 · 生成艺术"]
    DSL --> AU["音频<br/>prism-audio<br/>合成 · 编排 · 混音"]
    RT --> FX["后期<br/>调色 · bloom · 降噪 · NPR"]
    FX --> OUT["交付<br/>PRMV · ffmpeg · EXR 序列"]
    AU --> OUT
```

30 个 crate 按职责分组：

| 类别 | crate |
| --- | --- |
| 内核 | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| 媒体 I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| 渲染 | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` |
| 动画 / 生成 | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| 文本 / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| 高级 | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| 旁路（feature gate） | `prism-ffi-hwenc` |

解包后的目录结构：

| 路径 | 说明 |
| --- | --- |
| `src/` | 30 个 crate 的源码（仓库内原名 `crates/`，分发时重组） |
| 包内 `Compliance/` | 零依赖核验、第三方声明、资产登记 |
| `开发者指南.md` | 开发者文档：上手 / 架构 / 数学内核 / 门禁 / 扩展 |
| `tools/` | 门禁与打包脚本 |
| `examples/` | `.prism` 示例与节点包（`include_str!` 读取，缺了编译不过） |
| `.github/workflows/` | CI 配置 |

> 设计权威文档（`docs/设计/`）只在发布方的完整仓库中，不随分发；演示 crate `prism-anim-demo` 同样不进包。

<a id="build-test"></a>
## 构建与门禁

```bash
cargo test --workspace --release      # 5016 passed / 0 failed / 0 ignored
cargo xtest                           # 等价别名
cargo test -p prism-core --release    # 单 crate 冒烟

node tools/ghost_guard.mjs --check    # 幽灵写入防御：G1 重复定义 / G2 严格超集 / G3 顶格文档 / G4 编译
node tools/hygiene_scan.mjs           # 开源卫生：逐条列出残留内部用语，命中即 exit 1
node tools/compliance_check.mjs       # 合规自检：应 9/9 通过
node tools/compliance_check.mjs --self-test  # 反向自证：应判红，证明判据有判别力
node tools/pack_source_txt.mjs --verify      # 打包并解包回环校验（逐文件逐字节）
```

- 全量：5016 passed / 0 failed / 0 ignored，262 个测试段，全核并行（release）。
- CI 七个 job：幽灵写入防御、编译 + 全量测试、wasm32 构建、WGSL 静态检查、与官方 OpenEXR 跨实现对拍、Node 宿主交叉判对、包体与首帧趋势门禁。
- 卫生扫描仍有存量命中：随包分发的文档层已清零，余下在源码注释与不随包分发的仓库文件中。脚本让残留可见、可逐条清，不假装干净。

四个零依赖门禁脚本（只用 `node`）：幽灵写入防御（含反向自证）、开源卫生扫描、合规自检（9/9 通过 + 8/8 反证判红）、打包回环校验。门禁只接受两种结果：通过，或者判红。

<a id="boundaries"></a>
## 诚实的边界

以下是当前明确不支持的部分：

- **DNG 压缩**：支持 `Compression=1/7/8`（含 32946 Deflate），但真实机型未经样本验证；取值 6/34892/34712/52546 会结构化拒绝。
- **mp3 / AAC / FLAC**：解码走外部 ffmpeg 探测，编码不自研。装 ffmpeg，或者只用 WAV。
- **2D 矢量路径 GPU 光栅**：已点亮，Vulkan SPIR-V 与 WebGPU/WGSL compute 同式，与 CPU 扫描线逐字节一致；无设备时自动回退 CPU。3D 曲线图元走既有 GPU 栈式遍历，不在此口径内。
- **Metal**：代码就绪但不提供独立后端、不点亮，`is_available()` 恒 false，未实机验证。有 Apple 设备且立独立后端项后再接。
- **WebGPU**：代码就绪，对外支持面仍限 Chrome/Edge；4 个浏览器环境 / 2 台设备 / 2 个产物版本各 19/19，硬件适配器已确认（`isFallbackAdapter=false`），桌面档未实测。
- **硬件编码**：三平台探测骨架，未接实现。
- **GPU 加速比**：只在 lavapipe 验证正确性，真实 GPU 加速比不测、不写数字。lavapipe 的数字是伪值。
- **卫生扫描**：源码注释有存量命中，逐条清理，脚本可追踪。

<a id="compliance"></a>
## 合规与许可

第三方代码依赖为零，经自检核验：

- **C1 零第三方代码依赖**：运行期与测试依赖全部为仓内 `path` 依赖；无 `build.rs`、无原生链接指令；`Cargo.lock` 只含本仓包。
- **C2 资产登记完备**：5 项资产主表字段齐全；字体以 SIL OFL 1.1 分发，许可证全文随字体置于 `src/prism-text/font_data/LICENSE`。
- **C3 第三方归属声明**：`Compliance/THIRD-PARTY-NOTICES.md` 明确区分数据资产与代码依赖。

Apache License 2.0，见 [`LICENSE`](LICENSE)。再分发时请保留 `Compliance/` 下的归属声明与资产登记。

<p align="center">
  <sub>门面图与 DSL 截图均由引擎自身渲染，参数写在各图图注与 <a href="docs/gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a> 中</sub>
</p>
