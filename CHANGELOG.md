# Changelog

本文件遵循兼容性宪章 C10/C15：PATCH 级 bug 修复若造成输出字节变化，
必须逐条进顶部固定栏目《渲染行为变化清单》；每条含
「受影响特性 / 变化原因 / 视觉影响描述 / 是否有开关」四要素。

---

## 渲染行为变化清单

### R-2026-12-08-V35-FIELD-PARAM-SNAPSHOT：场层参数快照取消 id<256 上限（V3.5 · QA 审查 BUG-1）

- **受影响特性**：场层 `FieldCtx::param` 读取共享参数快照（能力 C 讲画共轴）；`ParamId ≥ 256` 的场景。
- **变化原因**：参数快照原用硬编码 `for id in 0..256u32` 遍历，而 `ParamId` 是 `u32`、实际用例已用到 id=700/900，导致场层读不到这些参数、换参数画面不变（讲画共轴断裂）。改为遍历 `eval_all` 返回的 `BTreeMap` 全部标量参数，无 id 上限。
- **视觉影响描述**：id≥256 的参数现在正确驱动画面变化（测试 `field_reads_param_id_above_255_via_shared_snapshot` 修前画面全黑、修后换参逐位不同）；id<256 的既有参数取值不变（BTreeMap 键升序、确定性不变）。
- **是否有开关**：无（随 V3.5 出片路径生效）。

### R-2026-12-08-V35-GROUP-PARTICLE-SIM：组内粒子 sim 改为跨帧持久池（V3.5 · QA 审查 BUG-2）

- **受影响特性**：`Track::Group` 内嵌 `ParticleField` 的动画。
- **变化原因**：旧实现 Group 分支每帧重建 sim 并 `advance_to(fi)` 从 frame=0 重放，粒子动画冻结在第 1 帧，且单帧 O(fi)、长片累积 O(n²)。改为按结构路径索引的 `SimPool` 在帧循环外一次预建、每帧统一 `step_all()` 一次，与顶层粒子语义逐位一致。
- **视觉影响描述**：组内粒子相邻帧持续变化（修前 12 帧中 8 对相同、修后 0 对）；顶层粒子输出与旧实现逐位一致；同 seed 双跑逐位一致；sim 推进与组可见性解耦，跳帧与逐帧渲染状态一致。每帧耗时比 0.93×（线性）。
- **是否有开关**：无。

### R-2026-12-05-V35-SYMBOLS-EXPAND：G6 符号表扩容与 ζ/η 回退链护栏（V3.5 · 能力盘点 §4.1 G6）

- **受影响特性**：数论 / 复分析常用符号 `ν ξ ρ τ χ ℂ ℝ ℜ ℑ ∇ ⋯ ′ ⟨ ⟩` 及 `Re/Im` 的公式排版与像素。
- **变化原因**：能力盘点 G6 定位 ρ、ξ、χ 等符号缺失会直接卡死黎曼猜想类内容。本轮扩容合成字形表与 `SYMBOL_NAMES`/`FUNCTION_NAMES`；同时修复 ζ/η 曾被误当合成字形、占用合成 gid 空间而破坏 V3.3 三层回退链护栏的问题——ζ/η 明确改由内置 `PrismMathFallback.ttf` 覆盖、走 `GlyphOrigin::Chain(i)`，不进合成表。
- **视觉影响描述**：新增符号全部出墨、无 tofu（`is_math_gid` + 出墨非空双断言）；ζ/η 经 `Char(1)` 字体链解析 `gid≠0`，V3.3 字体系统反证断言保持成立。
- **是否有开关**：无（随 V3.5 出片路径生效；无渲染期 hack）。

### R-2026-xx-V33-FONT-SYSTEM：数学字形由「手绘残余」改为三层字体系统（V3.3 · 用户裁定替代架构 §3.1 F1）

- **受影响特性**：所有含 `∑ ∫ ∏ ζ η α Γ ∞ √` 等数学符号的公式排版与像素；`MathGlyph` 的 gid 解析、advance、墨迹盒、斜体与大算子尺寸分支。
- **变化原因**：架构 §3.1 原计划的 `Σ/∫/∏` 手绘重绘被用户否决，本轮把 `math_symbols.rs` 整段回滚到 `0023c76`（diff = 0），改为「用户导入字体 → 内置 OFL 兜底 → 手绘残余」三层优先级。新增 `math_fonts.rs`、两级目录运行时扫描（`.prism/fonts/` 优先、`~/.prism/fonts/` 兜底）、`GlyphSource` 溯源、`MathFonts::Single/Set` 统一旧 API；内置 `PrismMathFallback.ttf`（Noto Sans Math 子集，OFL 1.1，约 56 KB）随仓，LM Math 只由 `tools/setup_math_font.sh` 用户自取，项目不分发 LPPL/GUST 字体。
- **视觉影响描述**：同一公式在「仅内置」与「内置 + LM Math」下像素哈希不同（反证断言①）；用户替换字体文件即生效，无需重编译；删掉手绘表 `∑/∫/∏` 条目后测试仍绿（反证⑤），证明不再依赖手绘几何。
- **是否有开关**：有——通过是否安装字体文件选择来源；无渲染期 hack 开关。`layout_math(&Font, …)` 旧签名保留，内部包成 `MathFonts::Single`。

### R-2026-xx-V33-LIMIT-GAP：BigOp 限位改按字体墨迹盒度量（V3.3 · 架构 §3.2 / §3.4 / §9 C1·C3）

- **受影响特性**：`\sum_{…}^{…}` / `\int_{…}^{…}` / `\prod_{…}^{…}` 的上下限水平中心与垂直间隙。
- **变化原因**：架构 §3.2 的 `InkBox` 与 §3.4 的 `BIGOP_METRICS` 落地，但 bbox 来源改为 `MathFonts::ink_box(&source, size)`，按字形来源取对应字体 hmtx/upem/轮廓；`limit_gap` 从「× 算子字号 0.12」改为「× 基座字号 0.10」。`MathGlyph.ink` 仍是 `INK_METRICS` 打开时填充。
- **视觉影响描述**：`\int_{0}^{\infty}` 上下限墨心偏差 ≤ 0.5 px（实测见 `docs/V3.3-验收判据.md` C1）；`\sum` 上下限墨迹间隙落入 `[0.06,0.14] em`，V3.2 的 0.244 em 飘远消失；关 bit 后两条判据都判红。
- **是否有开关**：有——`LayoutFeatures::INK_METRICS`(bit5) / `BIGOP_METRICS`(bit6)，只在 `MathParams::v33()` 打开，默认/v32 全关。

### R-2026-xx-V33-OPERATOR-SPACING：正体算子走同源 hmtx 并补薄间距（V3.3 · 架构 §3.5 / §9 C4）

- **受影响特性**：`\arg s` / `\sin x` / `\lim_{x→0} f` 等正体函数名与后继变量之间的间距。
- **变化原因**：架构 §1.5 定位的 `multiscript` 轮廓 advance 与真实 cmap 字形不同源，累计压缩 10.2 px 导致 `g` 墨迹压住 `s` 4.6 px。本轮按 §3.5 把 `upright` 分支 advance 改走 `advance_px`，`atom_class` 加 `Class::Op`，`space_between` 加 `(Op, Ord) → thin_space`。
- **视觉影响描述**：`g` 墨迹右缘 < `s` 墨迹左缘，间隙落在 `[0.10,0.22] em`（实测见验收文档 C4）；关 bit 后重叠重现。
- **是否有开关**：有——`LayoutFeatures::OPERATOR_SPACING`(bit7)，仅 `v33()` 打开。

### R-2026-xx-V33-ITALIC：斜体严格按 LaTeX 规则分流（V3.3 · 用户裁定替代架构 §11 Q3）

- **受影响特性**：变量（`s/x/n`）、函数名（`sin/log/arg/max`）、数字、小写希腊（α/ζ）与大写希腊（Γ/Δ）的字形选择。
- **变化原因**：架构 §11 Q3 原建议「V3.3 不做斜体、靠剪切伪造」，用户本轮明确要求做真斜体且禁止渲染器剪切。实现在 `math_fonts::italic_codepoint()` 按 Unicode 数学斜体段映射：变量斜、数字/函数名正、小写希腊斜、大写希腊正；缺码位时安全降级到原字符，不退化成错误字形。
- **视觉影响描述**：公式出现真实正斜对比（不再是同一字形 + 不同 advance 的假区分）；落实在 `math_layout::glyph_codepoint()`——`MathFonts::Set` 路径按 `italic_codepoint_for()` 把变量/小写希腊映射到斜体码位再解析 gid，`MathGlyph.ch` 保留原字符供 FormulaSpot 定位。旧 `layout_math(&Font, …)` 单字体路径**不映射**，V3.1.2/V3.2 逐字节基线不变。内置兜底希腊斜体段不全时逐字回退，`v33_font_system::layout_fontset_applies_latex_italic_rules_end_to_end` 正向断言变量斜/数字正/函数名正/小写希腊按覆盖降级。
- **是否有开关**：无独立开关（仅多字体 V3.3 出片路径生效；渲染器零剪切变换）。

### R-2026-xx-V33-BIGOP-VARIANTS：display 大算子走 MATH 表 vertical variants（V3.3 · 架构 §3.1 / §9 C2 用户修订）

- **受影响特性**：`∑ ∫ ∏` 在 display 尺寸下的字形选择与宽高比。
- **变化原因**：用户裁定用字体替代手绘重绘后，架构 §3.1 的「重绘轮廓比例」不可直接执行；改为从 LM Math 的 MATH 表提取 `LM_DISPLAY_VARIANTS`（Σ/∫/∏ 的 base/display gid），排版层按尺寸选专用字形而不是等比缩放。内置 `PrismMathFallback` 无 MATH 表时降级为缩放。
- **视觉影响描述**：安装 LM Math 后大算子比例命中用户实测字体真值（Σ=0.8917、∑=0.9430、∫=0.4977、∏=0.8310，各 ±0.02），与仅内置像素不同；架构 §9 C2 原 `[0.62,0.80]` 区间服务于被否决的手绘重绘方案，已按用户「已实测技术事实」改写为字体真值断言（见 `docs/V3.3-验收判据.md` C2）；手绘表删条目不影响结果。
- **是否有开关**：有——由字体是否提供 MATH 表与 display 尺寸决定；无独立渲染开关。

### R-2026-xx-V33-COMPONENTS：四个数学组件补齐信息量（V3.3 · 架构 §4.1–§4.3 / §9 C6·C7·C9）

- **受影响特性**：`Axes` / `ComplexPlane` / `Table` / `Surface3D` 的刻度数字、轴标签、单位圆、向量箭头、幅角标注、单元格文本与填充面。
- **变化原因**：架构 §1.7 R3 指出组件层「没有笔」；本轮新增 `components/text.rs`（`GlyphMemo`/`draw_text`）与 `components/ticks.rs`（`nice_ticks`），四个组件带默认值新字段 + `*_with_font` 方法，旧构造器与旧方法签名不变。
- **视觉影响描述**：表格从 0.04% 非背景提升到 ≥6%；复平面从 1.56% 提升到 ≥8% 且标签 ≥8；坐标系从 0.72% 提升到 ≥4% 且刻度数字 ≥7；同输入两跑逐字节一致。
- **是否有开关**：有——各新增字段带默认开关（如 `tick_labels` / `unit_circle` / `header_rows`），旧场景零影响。

### R-2026-xx-V33-DOMAIN-COLORING：ζ 全精度 domain coloring 与三趟着色曲面（V3.3 · 架构 §5.1–§5.2 / §9 C5·C8）

- **受影响特性**：S3 解析延拓镜头、S5 极点镜头的着色主视觉；`ParamConsumer::DomainColoring` / `Surface3DDeform`。
- **变化原因**：架构 §5.1 曲面由纯线框改「填充 / 网格 / 微元」三趟 + Lambert；§5.2 新增 `ColoringTable`，ζ 全精度 512 阶不降精度，`BTreeMap` 按表键缓存，一镜头一表，推拉只做双线性采样。
- **视觉影响描述**：曲面非背景占比 ≥40%、Wireframe 填充占比 <5%；色相 12 分箱熵 >2.0 bit；每帧上色实测 **7.339635 ms**（480×320），表构建 **364.287558 ms**（96×72，每镜头一次），已记入本条，不设墙钟断言。
- **是否有开关**：有——`ShadeMode::{Wireframe,Filled,FilledWire}`、`ColorMap`、`ColoringFunc::{Zeta,Identity}`；默认 FilledWire + Zeta。

### R-2026-xx-V33-FILM：声明式分镜 / 字幕 / 标题 / 公式高亮（V3.3 · 架构 §6.1–§6.3 / §9 C10·C11·C12）

- **受影响特性**：`v33_film.mp4` 全片结构；5 段镜头、字幕底条、中文小标题、机位推拉与公式符号脉冲。
- **变化原因**：架构 §6.1 的 `Storyboard`/`Shot`/`Subtitle`/`ComposeGrid`/`TitleCardStyle` 落到 `film.rs`；§6.2 `CameraMove`+`apply_camera` 纯函数作用于 Viewport；§6.3 `FormulaSpot` 走 `MathLayout::glyph_indices_of` + `draw_math_layout` 的 `highlight/pulse` 参数，字幕走 `Track::Caption`、标题走 `Track::Static/Kinetic`。
- **视觉影响描述**：5 shots → 5 clips、总时长 150s；每镜头 ≥2 条中文字幕且用字命中 cmap；相邻抽帧点 IoU <0.6；spec 与抽帧均无 `V3.2/EVALCONTEXT/LAYER` 等开发标识。
- **是否有开关**：有——`CameraMove::{None,Zoom,Pan}`、`trans_sec`（本片设 0 以精确 4500 帧）、`FormulaSpot.amp/hz`。

### R-2026-xx-V33-ACCEPTANCE：T05 出片与全量门禁（V3.3 · 架构 §7.1–§7.3 / §8 T05 / §9）

- **受影响特性**：新增 `v33_film.mp4`、`docs/V3.3-验收判据.md`、`tests/v33_acceptance.rs`；`CHANGELOG.md` 与 `docs/交付矩阵.md` 增补 V3.3 段。
- **变化原因**：架构 §7.1 规格 1280×720 / 30fps / 150s / 4500 帧不变；§7.2 台本 5 段各 30s；§8 T05 要求脚本化抽帧逐条核对 C1–C12、release 全量通过数不降、受保护产物零改动。
- **视觉影响描述**：产出独立 V3.3 样片，不触碰 `dist/`、`output/`、`gallery.png`、`v32_*.mp4`；8 个抽帧点 3/20/45/70/85/105/130/148s 的逐条通过/不通过表写入验收文档；同 spec 两跑帧序列 sha256 一致。全量 release 实测 **4946 passed / 0 failed / 0 ignored**（基线 4856，净增 +90）。
- **是否有开关**：无（门禁只新增文件与断言，不改变既有渲染路径）。

### R-2026-xx-V33-TEXT-FALLBACK：普通文本路径接入字体回退链，修 ζ/θ/∑ 静态 tofu（V3.3 · 阻断性 bug 修复）

- **受影响特性**：`Track::Static`（大标题「黎曼 ζ 函数」）、`ParamConsumer::NumberHud`（`|ζ(s)| = 0.540`）、`Track::Kinetic` / `Typewriter` / `Caption` / `Counter` 等所有**非公式**文本里出现的非 ASCII 数学/希腊字符（ζ/θ/∑/∏/∞/√/±）。
- **变化原因**：V3.3 首版只把公式路径接到 `MathFonts`/`FontSet`，静态文本仍在用内嵌 `PrismSansSC-Regular`（GB2312 + ASCII 子集，无 U+03B6），导致 t=10s 抽帧标题与右上角数值里的 ζ 显示为带叉方框 tofu。本轮新增 `prism_text::text_fallback`（`layout_text_with_fontset` / `draw_resolved_glyphs` / `FontSetCache`，缓存键含来源槽位防串），把普通文本也接到统一回退链：正体字体固定槽 0（V3.1.2/V3.2 已覆盖字符逐位不变）→ 用户字体 → 内置 `PrismMathFallback` → 手绘残余；`build_text_font_set` 从 `prism-author` 导出，出片与测试共用同一条链，避免口径分叉。
- **视觉影响描述**：标题「黎曼 ζ 函数」、数值「|ζ(s)| = 0.540」里的 ζ 改为回退链解析的真实字形，不再是 tofu；ζ 从「Chain 字体槽」取轮廓（实测 gid=4183、origin=Chain(1)，来自 LM Math；仅内置时落到 PrismMathFallback）。`tests/v33_text_tofu.rs` 5 条断言：静态 ζ 墨迹须与回退链字形覆盖 >80%；故意切回纯 PrismSansSC 后同一断言覆盖率 0.200 变红（catch_unwind 反证）；改字 ζ→θ 画面必变；全 6 类文本源用字命中 cmap；θ/∑/∏/∞/√/± 逐一非 .notdef。`v33_film.mp4` sha256 因像素变化而更新。
- **是否有开关**：无（解析/排版层统一回退；旧 `layout_text(&Font, …)` / `render_caption(&Font, …)` 单字体 API 保留，V3.1.2/V3.2 基线不变）。
- **门禁实测**：`cargo test --workspace --release` **4953 passed / 0 failed / 0 ignored**（基线 4856，净增 +97；本条新增 7 条：5 条端到端 tofu 断言 + 2 条 `text_fallback` 单元测试）；`v33_film.mp4` 重出片后 sha256 `74d789f110760eb742ee921380dd9fd4fbb12bff2f625ec0b42a06eb9a3859da`。

### R-2026-xx-V32-ZETA-DISPATCH：ζ(s) 统一入口改走 η 延拓主路径（V3.2 · P0-d）

- **受影响特性**：`prism_mathviz::zeta::zeta(s)` 公开入口在 `Re(s) > 1.05` 的求值结果，
  以及从该入口读取 ζ(s) 的样片复平面动点 / 数字联动。公开函数 `zeta_euler` 保留，
  但其结果不再由统一入口使用。
- **变化原因**：此前私自引入架构外的 `EULER_RE_THRESHOLD = 1.05`，把 `Re(s) > 1.05`
  交给固定 4096 素数的欧拉乘积；该截断在高虚部区域收敛不足，
  `ζ(1.2+3.4i)` 实部误差 `2.216e-3`（超 5e-6 判据 443 倍）。同点 η 路径误差约
  `3.7e-10`，且 `ζ(2)` 的 η 误差 `9.94e-10` 明显优于欧拉乘积的 `3.675e-6`。
  修复移除阈值，让 η 延拓成为 `0 < Re(s)` 全定义域主路径；极点邻域继续走渐近式。
- **视觉影响描述**：样片中 `s` 扫过 `Re(s) > 1.05` 时，复平面动点的 ζ(s) 位置会按更准的
  数值更新；四类组件布局与联动语义不变，确定性仍要求两次出片哈希一致。
- **是否有开关**：无（统一入口分派修正；项数常量与 5e-6 对照判据均未放宽）。

### R-2026-xx-V32-ETA：ζ(s) 的 η 延拓交错级数改用欧拉变换等价重排（V3.2 · P0-d）

- **受影响特性**：`prism-mathviz::zeta::zeta_eta` 在 `0 < Re(s) ≤ 1.05` 的 ζ(s) 求值，
  以及经 `EvalContext` 读取 ζ(s) 的复平面动点 / 数字 HUD / 公式 / Surface3D 联动出片。
  **不受影响**：`Re(s) > 1.05` 的欧拉乘积路径、`|s−1| < 1e-6` 的极点渐近路径、
  V3.1.2 公式解析与排版路径。
- **变化原因**：P0 预算 `ZETA_ETA_TERMS = 8192` 下，直接交错部分和对
  `s=0.5`、`s=0.5+14.13i` 的误差分别为 `1.3e-2`、`2.3e-3`，达不到判据 `≤ 5e-6`。
  欧拉变换是同一交错级数的等价重排（不改 η 解析延拓的数学定义），用它做加速后
  对照误差降至 `ζ(0.5)≈6.7e-16`、第一零点模长误差 `≈3e-15`。实现未引入
  Riemann–Siegel（P1）、未引入系统超越函数库、未改项数常量与容差常量。
- **视觉影响描述**：复平面动点位置、HUD 数值与曲面变形会采用精度达标的 ζ(s) 值；
  同输入再次出片仍逐字节一致。冻结参数 / 无参数轨的旧片完全不受影响。
- **是否有开关**：无（同一 P0 求值路径的数值实现细化；项数、容差、对照判据均未放宽）。

### R-2026-xx-V32-S25D：Surface3D 的 2.5D 降级只降投影维度、不降联动语义（V3.2 · Q2）

- **受影响特性**：`prism_mathviz::components::surface3d::RenderDim::Orthographic25D`
  与 `Surface3DDeform` 在降级模式下的出片。
- **变化原因**：Q2 附加约束要求渲染超时可降级为 2.5D，但微元位置、公式与 HUD
  必须继续读取同一个 `EvalContext`。实现只把透视投影换为正交投影，微元仍从
  `ctx.scalar(PARAM_S)` 读取参数并参与深度排序合成。
- **视觉影响描述**：降级档失去透视收缩（几何投影变平），但改参数 s 仍改变同一帧
  的网格 / 微元 / HUD / 公式；`downgrade_keeps_coupling_semantics` 断言降级前后
  联动像素均发生变化，不冻结帧、不重复帧。
- **是否有开关**：有——`RenderDim::Perspective3D` / `Orthographic25D` 显式选择；
  P0 默认仍走透视网格 + 深度排序 + 半透明示意图，不走物理光追。

### R-2026-11-16：矩形面光（`kind rect`）面积口径修复 —— 2.4 m 面板此前只发 1.2 m 见方

- **受影响特性**：`prism-dsl` 声明了 `light { kind rect … }` 的场景，经
  `prism-render` 一致档（`RtBackend` → `prism_rt::Light::Rect` 的 NEE）与
  `prism-rt` 波前路径出片的所有帧；含面光的 `prism-rt` 单元/集成测试场景。
  **不受影响**：方向光 / 环境光 / 发光球场景、`v31_golden` 资产（直构
  `Light::Sphere`，不经过 `Light::Rect`）、`docs/v3.1-golden/` 全部帧。
- **变化原因**：`Light::Rect` 的 `edge_u/edge_v` 文档与 `prism-gpu` 参考档都按
  **半边**向量解释（面积 `A = 4|e_u×e_v|`），但 `prism_rt::light::sample_nee`
  按 `q = c + (u−½)·e_u + (u−½)·e_v` 采样 —— 采样域只有 ±½·edge（全边），却把
  `|e_u×e_v|` 当面积写进 `pdf_A`。于是声明"2.4 m 见方"实际只发 1.2 m 见方：
  面积、功率、辐照度各少 **4×**，同 `intensity` 下比方向光暗一个档位
  （用户实测整帧均值 0.67/255、只有球顶一条亮边）。修复把采样域改为
  `±edge_u × ±edge_v`，并让面积 / 功率 / `pdf_A` 统一由
  `prism_rt::light::rect_area`（唯一真值点）推出；`Light::rect_area` /
  `Light::rect_power`（`P = 2πLA`，双面）新增为公开 API 供判据对拍。
- **视觉影响描述**：**旧值 → 新值**（8-bit 整帧均值 /255，96×96 球 + 一盏灯）。
  `rect 2.4 m 见方 @y=2.4 intensity 12`：`6.105 → 14.904`；同参数方向光对照
  `22.440`（比值 `0.272 → 0.664`，回到同量级）。`rect @y=5`：`2.699 → 8.891`，
  球面峰值 `95 → 206`/255，受光像素占方向光的比例 `0.473 → 0.752`（"一条亮边"
  形态消失；以上五个 8-bit 数字全部取自同一 96×96 / 16 spp 探针档）。
  采样权重本身**无偏且未改**：NEE 估计器 vs 「半边语义」解析求积的比值
  修复前 `0.394`（近场，面积口径少 4× 的直接读数）/ 修复后 `1.0001`。
  强度 / 面积 / 距离三条线性律
  修复前后都成立（`12.000×`、`3.970/3.992×`、`0.249/0.252`），缺陷只在**绝对面积口径**。
  反证数据与复现命令见 `crates/prism-render/examples/rect_light_probe.rs`。
- **是否有开关**：无（行为修正，无拟调参数、无场景特判）。需旧观感可回退至
  V3.1.1 分发包。

### R-2026-11-15：V3.1.1 场景装配链路修复导致的出片变化（亮度 / 多灯 / 多场景文字层）

- **受影响特性**：所有经 `prism-dsl` → `prism-core::Scene` → `prism-render` 装配出片的场景：
  ① 缺省路径（DSL 未写 `light`）——旧版仅一盏硬编码方向光、无环境光，背光侧与逃逸射线纯黑；
  ② 显式声明 `light` 的场景——旧版灯被忽略，出片与声明无关；③ 多场景时间线上的文字层。
- **变化原因**：V3.1.1 修复装配层四处断链——灯从"硬编码一盏"改为消费 DSL 声明并统一
  `RT_INTENSITY_TO_RADIANCE`（`π`）口径（旧曲线路径少乘 `π`，约暗 3 倍）；缺省补一盏
  低强度冷色 `Ambient` 结构性解黑；文字层改用场景局部时间（`text_base_frame`），修复第 2 个
  及以后场景文字相位整体平移 `scene.start` 秒的串场。
- **视觉影响描述**：**旧值 → 新值**。rt 波前档缺省路径亮度均值 `9.287 → 72.904`（7.85×，
  最暗直方图 bin 归零）；CPU 参考档 `24.785 → 26.564`（+7.2%）；显式单灯场景按声明出片
  （示例均值 9.455，不再自动补光）；多场景文字层自第 2 场景起相位对齐、不再串场
  （反证：错误实现下场景 2 首帧亮像素 105，修复后 0）。`v31_golden` 三帧直构
  `prism_rt::Scene`、不经缺省灯链路，`sha256` 复核未变。
- **是否有开关**：无（行为修正）。需旧观感可整体回退至 V3.1 分发包
  （`prism-engine-v3.1-source.txt`，Release v3.1 仍可下载）。

### R-2026-xx-14：`config.ocio` 生效时色彩管理改走 Q24 定点 1D/3D LUT 链（V2.5-B1）

- **受影响特性**：`prism-app render --ocio <CONFIG.OCIO>` 与 v1 CLI /
  `prism_core::Scene.attach.ocio_config` 显式指定的 RGBA8 出片帧；
  `prism-postfx` 既有 `ColorManage::apply_color_with_ocio` 色彩链。
- **变化原因**：E-7 / 需求池 V2.5-B1 收官——此前 ACES 路径无任何 OCIO 配置入口。
  现自研 `config.ocio` 解析（`colorspaces` / `roles` / `displays`+`views` / `looks`
  + File / Matrix / Exponent / Log / Range / Group 六类 transform），烘焙为 Q24 定点
  1D shaper + 3D cube LUT（纯整数求值、零 libm、零线程），有 config 时在既有
  OETF 编码前插一遍 LUT 变换。
- **视觉影响描述**：**旧值 → 新值**，仅当显式给出非空 config 时帧字节变化（按
  config 的 view/look 链做色彩变换）；**无 config / 空 config 时 `apply_color_with_ocio(c, None)`
  直调 `apply_color(c)`，与既有 ACES 路径 `f32::to_bits()` 逐位相同**，
  `v25_b1_ocio_color::v1_no_config_matches_aces_path_bitwise` 与
  `v25_b1_ocio::v1_empty_config_is_noop` 双证。LUT vs 直接求值在 17³=4913 网格点
  最大偏差 **3.590e-7 ≤ 1e-6**（`v3_lut_vs_direct_evaluation`），双跑逐字节一致。
- **是否有开关**：有——仅 `--ocio <CONFIG.OCIO>` 或 `Scene.attach.ocio_config: Some(path)`
  且 config 非空时进入 LUT 分支；`None` / 空 config 走原 ACES 路径，字节不变。

### R-2026-xx-12：`MaterialKind::Hair` 续弹改走按 f 的 Marschner sampler（旧 Disney 提案退役）

- **受影响特性**：`prism-rt` 路径积分（`integrator.rs`）与 CPU wavefront
  （`wavefront.rs`）里毛发材质的间接续弹方向 / pdf / throughput。
- **变化原因**：R-6② 治本——旧实现方向用 Disney 提案、取值用 Marschner，
  估计量无偏但 pdf 不贴 f；新 sampler 按三瓣权重选瓣、纵向高斯采角、方位
  偏移采角，pdf 与 `eval_full` 同源并传入 MIS / throughput。f 数学零改动。
- **视觉影响描述**：**旧值 → 新值**，毛发场景间接光方向分布与收敛速度改变；
  `t10_marschner_sampler` S5 单股 4×4 spp=2 旧实现帧 vs 新 sampler 帧
  `differing_pixels = 16/16`、最大通道差 1.597087e0；S2 白炉相对差由
  2.472e-4 降到 8.181e-5，S1 ∫pdf dω = 0.999999955，两跑逐字节一致。
- **是否有开关**：无（`MaterialKind::Hair` 单一路径；非毛发材质输出逐位不变）。

### R-2026-xx-13：wavefront 求交接入 112 B 实例层级（Vulkan + WebGPU 双后端）

- **受影响特性**：`prism-gpu` wavefront 路径模式的 `shade` / `extend` /
  `shadow_ray` 求交（`rt_scene.wgsl::scene_intersect`）；含实例的场景帧。
- **变化原因**：G-8① 治本——此前 wavefront 只线性扫描 `tris`，实例表不进求交。
  现按 `prim_mat` 尾部 `W8I1` 描述符逐条逆仿射射线、按 `geom_id` 扫局部
  BLAS、法线 `det(A)·A⁻ᵀ·n` 回世界；`vulkan/wavefront.rs` 与
  `web/scene_gpu.rs` 同步消费同一份 112 B 编码与描述符校验。
- **视觉影响描述**：**旧值 → 新值**，实例场景从渲染错误变为与 CPU 权威
  逐位一致：I1 llvmpipe `0/256`、I2 浏览器 WebGPU `0/256`、I3 双跑 `0/256`；
  故意改错仿射 `13/256` 必 FAIL。无实例场景 `plain == n`，与改动前逐位相同。
- **是否有开关**：有——仅当 `prim_mat` 尾部存在 `W8I1` 描述符时进入实例分支；
  无实例的请求走原线性扫描，字节不变。

### R-2026-xx-10：`rt_wavefront.wgsl` 补环境光 NEE 腿（此前只有逃逸臂 ⇒ 环境直接光整条缺失）

- **受影响特性**：`prism-gpu` wavefront 路径模式 `shade` 段的环境光贡献。
- **变化原因**：CPU 权威 `integrator::nee_env_surface`（CDF 采样环境直接光 +
  `power_heuristic` MIS）在 WGSL wavefront 里没有对应腿——只有 `env_escape`
  逃逸臂。R-10 V1 白炉逐位对拍暴露（像素 18：CPU ~1.011 vs GPU ~0.972）。
- **视觉影响描述**：带环境贴图的 wavefront 帧直接光从缺失到正确，能量分布改变；
  修复后与 CPU 参考 8 帧逐位一致。7 份 `.spv` 已随源同步重生成（`spv_freshness` 7/7）。
- **是否有开关**：无（缺陷修复；无环境贴图的场景该分支不进入，输出不变）。

### R-2026-xx-11：wavefront 路径模式 golden 对拍判据从「逐位」明确为「相对差 ≤ 2e-6」（FMA 收缩跨设备）

- **受影响特性**：`gpu.wavefront_path` 浏览器 golden 判据（`qa_wavefront_golden.rs`
  的 CPU 侧生成器与 `web/abi.rs` 的 `c_gpu_wavefront_path`）。
- **变化原因**：SwiftShader（Dawn/WebGPU）与 naga→SPIR-V→llvmpipe 对**同一条
  WGSL** 的 FMA 收缩点不同，逐位判据在跨设备场景 46/256 采样点出现 1–3 ULP
  偏差——非实现错误，是后端编译器优化点的合法分歧（W2 跨设备判据同先例）。
- **视觉影响描述**：无（判据口径变化；相对差 ≤ 2e-6 远低于 8 bit 量化的 1 LSB），
  判据同时检查符号与有限性一致性。
- **是否有开关**：无。

### R-2026-xx-09：修复 `rt_wavefront` 路径模式的 NEE 口径（入射方向翻了两次 ⇒ 直接光恒为 0；`cos` 乘了两次）

- **受影响特性**：`prism-gpu` 的 **wavefront 五段式路径模式**（`rt_wavefront.wgsl` 的
  `shade` 段，跑在 `crates/prism-gpu/src/vulkan/wavefront.rs` 的派发器上）。
  受影响的是 `rt_shade.wgsl::nee_surface` 一条函数：
  旧式 `eval_bsdf(load_material(0u), -w_in, ls.wi, n) * cos_l`，
  新式 `eval_bsdf(load_material(prim), w_in, ls.wi, n)`。
  **CPU 产品路径（`prism-rt::integrator`）与 megakernel（`spirv_rt.rs`）的代码零改动**，
  故它们的输出字节不变。
- **变化原因**：两处口径错误，都是"编译通过、跑得出图、只是数字不对"的那一类：
  1. `bsdf.rs::eval` 的约定是第 2 参收**射线方向**（函数体内第一件事就是 `-w_in`）。
     旧调用传 `-w_in`，等于把入射方向翻了两次 ⇒ `cos_i = dot(dir, n) < 0` ⇒
     `eval_bsdf` 恒返回 0 ⇒ **NEE 整段失效**。真机现象：4 弹射图整幅 `rms = 0`
     （只剩自发光命中与逃逸背景）。
  2. `eval_bsdf` 的返回值已含 `* cos_o`（= `cos_l`），旧式再乘一次 `cos_l`，
     等效把 Lambert 项按 `cos²` 加权。
  3. 材质旧式硬编码 `load_material(0u)`，多材质场景下所有反射都被算成 0 号材质的颜色；
     改为**命中图元**的材质（`nee_surface` 新增 `prim` 形参）。
- **视觉影响描述**：**旧值 → 新值**（`prism-gpu/tests/qa_wavefront.rs`，64×48、
  1 盏球面灯、2 种材质、spp=1、seed `0x5EED1234`）：
  - 4 弹射：参照 RMS **0.0 → 0.08473**（旧值整幅全黑，`rms = 0` 会让 W3 的 PSNR 退化
    成"两张黑图相等"的 ∞，判据因此失去意义）；
  - 有光像素 **0/3072 → 1826/3072**；
  - 4 vs 8 弹射：**PSNR 47.23 dB / 相对 RMSE 0.0513**（旧值不可测）。
  能量方向只增不减（旧式少乘一次 `cos` 且 NEE 为 0），故这是**修复**而不是"调色"。
- **是否有开关**：有——①`WavefrontMode::Path` 才会走到 `nee_surface`；兼容模式
  （`CpuRefCompat`，W1 逐位对拍专用）与 megakernel 都不经过它，字节不受影响；
  ②`WFParams.nee_only != 0` 时 `shade` 跳过 MNEE 焦散段（与 CPU 侧同一条开关语义）；
  ③整条 wavefront 路径只在 `VulkanBackend::render_wavefront_frame` /
  `WebGpuBackend::render_wavefront` 被显式调用时执行，既有产品出片路径
  （`GpuDevice::render_scene` 走 megakernel）不受影响。

### R-2026-xx-08：修复 GI 存储布局对 `vec3<f32>` 的依赖（真机驱动 size 与规范不一致 → 字段整体错位）

- **受影响特性**：`prism-gpu` 实时 GI 的 GPU 路径存储布局——`gi_compute.wgsl` 的四个
  布局结构体 `GiPrim` / `GiParams` / `GiProbe` / `GiPoint`，以及新增的布局自检入口
  `gi_layout_census` + 新测试项 `gpu.gi_layout`。Rust 侧 `gi_pack_probes` /
  `gi_params_bytes` / `gi_unpack_sh` 的**偏移一个字节都没改**（布局零变化）。
- **变化原因**：真机（Android 12 / Chrome 144 内核 / Quark 10.18 / 真 GPU）实测：
  驱动对**结构体成员** `vec3<f32>` 的 `size` 处理与 WGSL 规范不一致（规范
  `size=12 / align=16`，真机表现为更大）→ 后续字段偏移整体重排：
  `GiProbe.normal`（应 `@16`）被推移到 `samples` 区（读到哨兵 `-1`），`samples`/`sh`
  被压缩（`samples[6]` 落到 `sh[0]` 的位置）。判定实验（沙箱内用真实 Rust 代码）：
  用候选 normal `(-1,-1,-1)` 跑 CPU 参考 `gi_probe_trace_ref`，**逐方向位掩码**
  `[0,0,1,0,1,0,0,0]` 与真机 GPU 的位掩码**逐位完全相同**；用正确 normal `(0,1,0)`
  得到全 1；用 `(0.9,0.8,0.7)`（`GI_TEST.env`）与 `(0,0,1)` 均不吻合。同时
  `gpu.params_roundtrip` 真机 **PASS**（256/256 字节回环一致）→ uniform 传输链无问题，
  排除"参数没到 GPU"。旁证：`gi_compute.wgsl` 是全仓**唯一**用 `array<vec3<f32>>`
  做存储布局的 shader，也是**唯一**真机 FAIL 的项；其余全部用 `array<vec4<f32>>` 的
  storage shader（`rt_wavefront` / `sim_particles` / `sim_sph` / `sim_cloth` /
  `scene_frame`）真机全 PASS。（`rt_wavefront.wgsl:79` 的 `array<vec3<f32>, 2>` 是
  函数返回值，不涉 buffer 布局，不受影响。）
  修复：把参与存储布局的 `vec3<f32>` 全部换成 `vec4<f32>`（第 4 分量恒 0）。
  `vec4` 的 `align/size` 都是 16，与原「`vec3` + 隐式/隐式填充」**逐字节等价**，
  故 Rust 侧全部偏移常量不变；shader 内对 vec3 字段的访问一律加 `.xyz`、写入
  一律 `vec4(xyz, 0.0)`，数学语义一分不改（`w=0` 不参与任何运算）。
  同时新增两侧静态门禁：`web/wgsl_lint.mjs` **规则 H**（存储布局禁 `array<vec3<f32>>`，
  函数返回类型白名单仅 `rt_wavefront.wgsl::cast_ray` 3 处）+ `web/host_test.mjs` 第 4 节
  同口径断言 + `web::abi::tests::gi_wgsl_layout_matches_abi_constants`（从 WGSL 源码
  按规范算逐字段偏移与 size，与 `GI_*_STRIDE_BYTES` 交叉核对）。
- **视觉影响描述**：这是**布局修复**，不改任何数学。**旧值 → 新值**（同一组固定输入）：
  - 新测试项 `gpu.gi_layout`：真机 `samples[1]`（= `GiProbe.normal`）**旧值读到 `-1`
    （samples 的哨兵）→ 新值应为 `(0,1,0)`**；`samples[3]`（`probe2.normal`）
    **旧值 `-1` → 新值 `(1,0,0)`**；`samples[6]` = `(probe_count, prim_count,
    env_radiance.x, albedo.x)` **旧值读到错位内容 → 新值 `(3, 2, 0.9, 0.8)`**。
  - `gpu.gi_compute` 遮挡统计 `visible_total`：真机**旧值 2/8 · 2/8 · 2/8（= 2-2-2）
    → 新值应为 8/8 · 4/8 · 4/8（= 8-4-4）**（与 CPU 参考一致）。
  - 本地（SwiftShader）预期**无变化**：`gpu.gi_compute` 的判据量与
    `gi_cpu_reference_fingerprint_matches_independent_js` 的指纹
    （`0x6adb7c92`）都**不变**——SwiftShader 严格按规范实现，vec3/vec4 两种写法
    在它上面逐字节等价。**这正是"客户端自洽对拍"的盲区：本地只能证明「没改坏」，
    证明不了「真机修好了」**，故本轮专门交付 `gpu.gi_layout` 作为真机判读锚点。
  - wasm 体积：**439,539 B → 453,223 B**（+13,684 B，上限 458,752 B，余量 5,529 B）。
    增量归因：新增 entry `gi_layout_census` 及四个结构体的布局表注释（WGSL 源码
    原文进数据段）+ `gpu.gi_layout` 的 run/collect 代码与诊断文案。已做无损压缩
    （布局表由 Markdown 表格改为单行偏移表，诊断成功路径文案精简），未改任何阈值。
- **是否有开关**：无。旧行为不保留——`vec3<f32>` 做存储布局在真机上是**不可用**的
  （驱动与规范分歧），保留开关等于保留崩溃路径。若某设备真的严格按规范实现，
  vec4 写法与旧写法逐字节等价，行为完全相同，故不需要开关。
- **真机验证（2026-10-30，已闭环，4 个浏览器环境 / 2 台设备 / 2 个产物版本，各 19/19）**：
  旧产物 `?v=54d66a8e` 在 **三星 Galaxy S10（SM-G9730 / 骁龙 855 / Adreno 640 / Android 12 / Quark）**、
  **荣耀 X40（骁龙 695 / Adreno 619）**、**Edge for Android 153（`EdgA/153`，Chrome/153 内核）**
  上各 19/19；新产物 `?v=8772008b` 在 **SamsungBrowser 30.1（Chromium 143）** 上 19/19。
  设备间是**同一份 wasm 字节**——换机型换驱动代际仍全绿，排除「针对某台设备调参」。
  （两台的 GPU 同为 Qualcomm Adreno，**不构成"跨厂商"证据**；Mali / PowerVR 未覆盖。）
  **新产物那轮首次拿到 `adapter` 字段**：`vendor=qualcomm` / `architecture=adreno-6xx` /
  `isFallbackAdapter=false` / `subgroup 64·128`（SwiftShader 为 `4·4`）——**硬件适配器直接确认**，
  不再依赖推断。上述"新值"全部命中：`gpu.gi_layout` 的 `samples[1]` 读出
  `(0,1,0)`（不再是 `-1`）、`gpu.gi_compute` 的 `visible_total` 为 `8/8 · 4/8 · 4/8`、
  `gpu.scene_frame` PSNR 52 dB 档。**桌面档仍零实测**（四环境均移动端）。
  **结论：责任在驱动侧**（偏离 WGSL 对 `vec3<f32>` 的 `size=12/align=16` 规定），
  本仓按规范打包的字节自始正确；改为 `vec4` 后同一设备同一链路立刻全绿。
  证据：`docs/QA/real-device-webgpu-2026-10-30.md` §9。**未改判据、未降 `F32_TOL`、
  未把失败项改 Skip。**

### R-2026-xx-07：修复 GI SDF 的球分支（`q.x` 是沿 x 的无限大板，不是球）+ 容量填充图元改为不可能命中

- **受影响特性**：`prism-gpu` 实时 GI 的 SDF 遮挡求值——CPU 参考
  `crates/prism-gpu/src/web/abi.rs::gi_prim_dist_ref` 与 GPU 镜像
  `crates/prism-gpu/shaders/gi_compute.wgsl::gi_prim_dist` 的**球分支**（`kind == 0`）。
  连带影响 `gpu.gi_compute` 的全部判据量：逐方向可见性 → SH-L2 系数 → 查询点辐照度；
  以及测试侧的容量填充图元 `GI_PRIMS[2..4]`。
- **变化原因**：球分支返回 `q[0]`，即 `|p.x − c.x| − r`——**只与 x 有关，是沿 x 的无限大板**。
  原注释「q 的三分量相等，任取一分量即 |p−c|」不成立：`abs(p−c) − r` 的三个分量
  只有在「仅一个坐标有差」时才相等。后果是测试里**「球」这个图元从未被真实测到**，
  它实际是一个贯穿 y/z 的板：任意 x∈[c.x−r, c.x+r] 的点都被判为"在体内"。
  真机实测（`gpu.gi_compute` FAIL、GPU 侧 `sh` 整块为零）暴露后，两端**同步**改为
  标准球 SDF `|p − c| − r`（同式同精度路径：先差、再平方和、再 `sqrt`、再减半径；
  **不用 `powi`**，以与 WGSL 的 `x*x` 同一条代码生成路径）。两端必须一起改——
  否则 CPU 参考与 WGSL 不再同式，跨端判对失去意义。
  同时把**容量填充图元**从「球心原点 + r=1」改为「半径 0 + 心在 −Y 轴 1e6」：
  填充数据只占 `GiParams.prims` 的定长容量（`prim_count=2` 时不用），但一旦
  `prim_count` 在任一环节被读成 4，原点 r=1 的球就会把探针起点判成"在球内"
  （`|p|−1 ≈ 5e−7 ≤ hit_eps`）→ 该探针 8/8 全遮挡 → `samples`/`sh`/`irradiance`
  整块零值。安全填充的 SDF 恒 ≈1e6（远大于 `t_max`=20），即使被误用也绝不命中。
- **视觉影响描述**：bug 修复导致**判据参考值变化**（不是画面变化——本路径的 GPU 结果
  与 CPU 参考比对，两者现在都按真球求值）。**旧值 → 新值**（同一组 `GI_TEST` 固定输入）：
  - `web::abi::tests::gi_diag_block_distinguishes_zero_from_reference`：
    逐探针可见方向数 `[5, 0, 1]` → **`[8, 4, 4]`**（probe 0 由 5/8 变 8/8；
    probe 1 由 0/8 变 4/8——旧板把起点 (1.001, 1, 0) 判成 −1e−3「在体内」，
    真球距离是 0.414「在体外」；probe 2 由 1/8 变 4/8）。
    probe 0 的 `sh[0]` `(0.997005, 0.886227, 0.775449)` → **`(1.595208, 1.417963, 1.240718)`**。
  - `gpu.gi_compute` 的 `visible_total`（24 个方向里的可见数）：**6/24 → 16/24**。
  - `web::abi::tests::gi_cpu_reference_fingerprint_matches_independent_js` 的跨实现锚：
    **`0xaf8429a3` → `0x6adb7c92`**。Rust CPU 参考与 `web/host_test.mjs` 的 JS 第三份
    实现**两端同步更新**，指纹仍逐位相等（`js_gi_fingerprint=0x6adb7c92`）。
  - 新增回归钉子 `web::abi::tests::gi_prim_count_misread_does_not_blind_the_scene`
    钉住机制：旧球 SDF + 旧填充在 `prim_count=4` 时 CPU 侧实测 `[0, 0, 0]`
    （三探针全 8/8 遮挡、9 个 SH 系数整块为零），而 `prim_count=2` 是 `[5, 0, 1]`
    ——与真机「GPU 全零 vs CPU `0.9970052`，60 个字段超容差」的形态一致；
    换成安全填充后 `prim_count=2` 与 `=4` **逐位相同**（`[8, 4, 4]`）。
- **为什么 V1.0 真机能 PASS、V2.2 真机不能（本版最重要的一条结论）**：
  把 V1.0 原件（错误球 SDF，未修复）重新构建后在 **SwiftShader 软件适配器**上跑
  `web/realgpu_check.mjs`：**17/17 全 PASS，含 `gpu.gi_compute`**。而同一份构建
  （432,052 B，字节可比）在真机（Android 10 / Chromium 143 内核 / 真 GPU）上 FAIL、
  GPU 侧 `samples`/`sh`/`irradiance` 整块零值。
  ⇒ 该缺陷的性质是**病态 SDF 的球 tracing**：`q.x` 这张板在 y/z 方向梯度恒为 0
  （SDF 不随射线前进变化），迭代收敛与否对浮点实现细节极度敏感——软件适配器的浮点
  行为接近 CPU，两端"同错得一致"；真 GPU 的 FMA 收缩/精度路径一变，就整体翻到
  "全遮挡"一侧。**V1.0 那次全 PASS 是碰巧落在与 CPU 同一侧，不是验对了。**
  ⇒ 方法论结论：**「CPU 参考 vs GPU 镜像」的自洽对拍，只有在两端算法本身正确时才有
  判别力。两端同错时它恒绿，且软件适配器（SwiftShader）永远无法暴露——只有真硬件
  GPU 能。** 该结论已写入 `docs/QA/real-device-webgpu-2026-10-30.md`，并作为
  `gpu.gi_compute` 保留「真机档」而非降级为软件适配器档的理由。
- **是否有开关**：无。旧行为不保留——`q.x` 不是球的 SDF，是缺陷；保留开关等于保留
  一个"看起来测了球、实际测了板"的假判据。

### R-2026-xx-06：修复折射界面法线朝向与 Fresnel 余弦口径（玻璃/折射体曾是「不透明遮挡」，ior 零效应）

- **受影响特性**：`prism-rt` 电介质（`transmission > 0`）的折射瓣——`crates/prism-rt/src/bsdf.rs`
  的 `Bsdf::sample` 中 transmission 分支（`n_in` / `cos_i_s` 两处口径），以及
  `crates/prism-rt/src/wavefront.rs` 的镜像同步实现。影响一切含玻璃/折射体的路径：
  CPU 参考后端、wavefront 及经它们出图的作品帧。
- **变化原因**：`sample` 收到的 `n` 是**几何外向**法线，但介质内出射时入射侧的法线
  应指向介质内部。旧实现两处都直接用了 `n`：
  ① `refract_dir(w_in, n, eta)` 在 `from_inside` 下 `cos_i = −w_in·n < 0`，返回一条
  **折回介质内部**的伪方向（`t·n = −cos_t < 0`），出射面永远走不通；
  ② Fresnel 余弦 `cos_v = wo·n` 在介质内为负、被 `.max(0.0)` 钳成 0，于是
  `schlick(F0, 0) = 1.0` ⇒ `p_reflect ≈ 0.999`（出射面几乎**恒走全反射**），路径在玻璃内
  反复弹射直到 `max_bounces` 耗尽。两条叠加的表现即「玻璃球是一个不透明遮挡体」，
  且 **ior 对图像零效应**。修复：`from_inside` 时把界面法线翻转为 `−n`（`n_in`），
  折射调用与所有 Fresnel 余弦统一用该法线口径。反射对翻转不敏感
  （`reflect_dir(w, −n) ≡ reflect_dir(w, n)`），故只改折射侧。
- **视觉影响描述**：bug 修复导致**输出字节变化**，仅限含折射体的场景——玻璃从
  「不透明遮挡」变为可透视、可聚焦，色散随之可见。**旧值 → 新值**（测试
  `qa_spectral_degeneracy::dispersion_glass_centroid_separation`）：
  旧版 `ior 1.0 / 1.5 / 2.5` 三帧**逐位相同**（色散完全不可见，等效分离度 = 0）→
  新版色心分离 **2.504 px**（阈值 1.0；红簇权 994.41 / 蓝簇权 353.53 / 主导像素 360，
  40×40 spp256 确定性锚定）；`cauchy_b = 0` 对照组 0.917 px 证明判据本身有效。
  非折射材质（金属 / 纯漫反射 / 不透射电介质）输出不变：白炉能量、电介质上界、
  T12 多散射四钉子（`multiscatter_compensation_monotonic_in_f0` /
  `white_metal_compensation_equals_white_furnace_form` /
  `old_colored_multiscatter_form_is_dead` / `eval_is_deterministic`）零回归，
  `prism-rt` 275 passed / 0 failed。**既有 golden 零位移的真相**：现有 golden 未覆盖
  玻璃出射路径（与 R-2026-xx-05 同属测试盲区），故本次位移由新增的
  `qa_spectral_degeneracy`（3/3）承接，而非既有基线漂移。
- **是否有开关**：无。旧行为不保留——旧形式是缺陷（折射方向折回介质内部），
  不是可选口径。

### R-2026-xx-05：修复 Disney BSDF 多散射补偿形式错误（高饱和金属低粗糙度掠射角偏补色）

- **受影响特性**：`prism-rt` 的 Disney BSDF 多散射能量补偿——`crates/prism-rt/src/bsdf.rs`
  的 `Bsdf::eval` 补偿项 `ms`，以及 `energy_dir` / `energy_avg` 的出口。影响一切经
  BSDF 着色的路径：CPU 参考后端光追、Vulkan 光追 kernel 的材质求值，以及
  `metalness→1` 的高饱和金属工作流（金、铜）。
- **变化原因**：旧实现按通道回填
  `ms_ch = (1−E_o)(1−E_i)·f0_ch / (π·(1−E_avg))`，其中 `E` 取自
  `energy_dir(·, ·, f0_ch)`——**每个通道用自己的 F0 查表**。低 F0 通道的 `(1−E)`
  更大、`1−E_avg` 更小，二者相除把回填量在 `f0→0` 侧放大，补偿幅度不随 F0 单调。
  修复改为 Fdez-Agüera 2019 彩色导体形式：幅度取**白炉表**（F0=1）的
  `(1−E_o)(1−E_i)/(π(1−E_avg))`，色相由半球平均 Fresnel
  `F_avg = f0 + (1−f0)/21` 承担；`F_avg=1` 时逐字退化为白炉标准形。
  同时在 `energy_dir` / `energy_avg` 出口加 `clamp(0,1)` 作**防御**——当前 LUT 上
  该 clamp **零触发**（实测金/铜/银在 α∈[0.05,0.35]、μ∈[0.05,0.25] 全域 raw < 1），
  它不是本次修复的主因，主因是补偿形式置换。
- **视觉影响描述**：bug 修复导致**输出字节变化**，仅限彩色金属（尤其高饱和）在
  低粗糙度、掠射角下的多散射补偿项。实测金（f0 = 1.000/0.766/0.336）在
  α=0.05、cosθo=0.25、cosθi=0.25 时，补偿量旧 → 新为
  `[0.019914, 0.046192, 0.050627]` → `[0.019914, 0.012003, 0.002676]`：
  **R 通道逐位不变（比值 1.000）、G 通道旧/新 = 3.85×、B 通道 = 18.92×**；
  更极端的掠射（cosθo=0.1、cosθi=0.8）B 通道达 **49.83×**。即旧版把蓝绿通道
  补了 4–50 倍于正确值的能量，整球偏成补色（金球发青绿）。铜
  （0.955/0.638/0.538）同向，α=0.35、cosθo=0.25、cosθi=0.25 时三通道比
  1.19/3.35/4.52。白金属（f0=1）逐位不变，既有白炉断言与电介质上界断言不受影响。
- **是否有开关**：无。旧行为不保留——旧形式本身是缺陷，不是可选口径。
- **既有 golden 零位移的真相**：本修复未触碰任何 golden 文件，全量回归
  3929 passed / 0 failed。但这不是「无位移」，而是**测试盲区**：现有测试只覆盖
  白金属（f0=1）与彩色电介质（metal=0），从未覆盖高饱和彩色金属。钉子补齐
  归 V2.2-C-4。
- **分发包说明**：`prism-engine-v2.1-source.txt` 打包于本修复之前，**含此缺陷**；
  源码树修复按计划随 v2.2 分发，不单独发 v2.1.1。v2.2 分发说明须显式载明此行。
- **验收（已闭环）**：钉子随 V2.2-C-4（T12）落地于 `crates/prism-rt/src/bsdf.rs` 测试段 ——
  `multiscatter_compensation_monotonic_in_f0`（金/铜 α×cosθ 网格补偿随 F0 单调不减）、
  `white_metal_compensation_equals_white_furnace_form`（白金属 f0=1 补偿逐位等于白炉标准形）、
  `old_colored_multiscatter_form_is_dead`（旧逐通道 F0 查表回填形式负向自证，必须判红）、
  `eval_is_deterministic`（两遍求值逐位一致，G3）。既有白炉 / 电介质上界断言零回归。
  发布说明草稿见 `docs/v2.2-release-note-draft.md`；九语言 README 同步归 PM 的 T02。

### R-2026-xx-03：T4 结清——sRGB ↔ ACEScg（AP1）矩阵由 Hill 拟合件换为官方原色推导（V2.1 流 C）

- **受影响特性**：`prism-math` 矩阵常量 `colorspace::SRGB_TO_ACESCG` /
  `colorspace::ACESCG_TO_SRGB`（`crates/prism-math/src/colorspace.rs`），
  以及一切消费这两块矩阵的路径：`aces.rs` 的 ACES 风格化调色（`ACESInput`/
  `ACESOutput` 拟合链）、`colorspace_registry` 的 legacy/derived 对拍照、
  经 `TransformChain` 的 `Srgb ↔ AcesCg` 互转。
- **变化原因**：T4 债务结清（作者拍板，四件套）。旧主常量是 Stephen Hill
  拟合件，并非由官方 AP1 原色 + Bradford(D65→D60) 推导，实测偏差
  **3.2045e-2 @ [2][2]**（f32/f64 双口径）。本版按官方原色重录主常量
  （同名换值，先例 R-2026-xx-02），逆阵 `ACESCG_TO_SRGB` 由新主常量经
  f64 精确求逆后收窄到 f32；旧 Hill 值保留为
  `colorspace::SRGB_TO_ACESCG_FITTED_HILL` **显式可选口径**（数值一字未改，
  行和仍精确为 1）。
- **视觉影响描述**：bug 修复导致**输出字节变化**——凡经 sRGB↔AP1 的线性域
  互转结果改变。矩阵逐元素最大位移 3.2e-2 量级（`[2][2]` 0.8378→0.8698，
  `[0][0]` 0.5972→0.6131；逆阵 `[0][0]` 1.7647→1.7051）；ACES 指纹 27 字
  全量重录（非黑样本全部位移）。
- **是否有开关**：无运行时开关。旧口径以 `SRGB_TO_ACESCG_FITTED_HILL`
  常量保留（编译期显式引用），二者**不可混用**。
- **黄金值重录清单（G6 逐条对应）**：

  | # | 测试名 | 旧 → 新 | 性质 |
  |---|--------|---------|------|
  | 1 | `c2_color_golden::aces_golden_file_stable`（指纹常量 `ACES_FINGERPRINT`） | `ACES_FINGERPRINT` 27 字全量重录：18% 灰 `3DD8_403D/3A/3B`→`3DD8_402C/3D/44`；中灰 `3EBF_A557/A556/A556`→`3EBF_A558/A556/A554`；白 `3F1E_7E5A/59/5B`→`3F1E_7E63/59/54`；红 `3F41_0AF6`→`3F3F_786E`；绿 `3D6A_D79F/3F24_5E27`→`3D52_E8EA/3F23_F4F4`；蓝 `3F2B_7813`→`3F28_D13F`；超亮 `3F68_B522/20/21`→`3F68_B53A/21/12`；混合 `3D1A_CC7B/3E5B_0065/3F02_9C41`→`3D1B_8FA0/3E5A_E656/3F01_D3D0` | 真实输出位移 |
  | 2 | `qa_edge_attack_math::aces_fitted_vs_independent_reference` | 测试内独立参考矩阵常量同步重录为新口径 | 测试装置同步（无输出位移） |
  | 3 | `aces::tests::reference_aces_fitted` | 同上 | 测试装置同步（无输出位移） |
  | 4 | `colorspace::tests::legacy_srgb_acescg_matrices_debt_t4_is_named` | 结清锁更名 `..._settled_t4_is_named`：判定由「偏差必须 > 1e-2（债务存在）」翻转为「偏差 ≤ 1e-2（已收敛）+ 逆阵可重算 + Hill 旧值未改」 | 债务锁 → 结清锁 |
  | 5 | `colorspace_registry::tests::legacy_constant_is_a_fitted_matrix_not_a_primaries_derivation` | 取值对象由 `SRGB_TO_ACESCG` 改为 `SRGB_TO_ACESCG_FITTED_HILL`，仍锁 3.2e-2 差异 | 参照物随结清换位 |
  | 6 | `colorspace_registry::tests::srgb_to_acescg_fitted_hill_alias_is_bit_identical_to_the_legacy_name` | **删除**（别名同值语义随结清失效），由 `..._preserved_and_diverged_from_recut_main` 接替（锁旧值一字未改 + 二者已分流） | 断言语义翻转 |

验收：`cargo test -p prism-math --release` 全绿；`legacy_srgb_acescg_matrices_settled_t4_is_named`
每次运行重算复核（官方公布矩阵对齐 < 1e-6、主常量收敛 ≤ 1e-2、逆阵 5e-7）。

### R-2026-xx-04：修复 BakedSdf 查询的 brick 边缘插值缺陷（查询点被吸附到格点）

- **受影响特性**：`prism-geometry` 的 `BakedSdf::dist`（烘焙 SDF 的任意点查询，
  `crates/prism-geometry/src/mesh_sdf.rs`），影响一切消费烘焙 SDF 的几何/渲染
  路径（SDF 图元求值、mesh→SDF 距离查询）。
- **变化原因**：查询把 **brick 局部**坐标 clamp 到 `BRICK−2`、权重 clamp 到 1——
  单元落在 brick 末格（局部 `[7,8)`）时查询点被吸附到最近格点，插值不是在被查
  点上求值；brick 无 apron，跨 brick 单元完全无插值。1-Lipschitz 场下定位偏差
  直接变成距离误差，实测最坏 **|SDF| = 0.0693（h=0.05）@ 真实表面点**
  （误差恰等于 `|p−q|`，q 为被吸附后的求值点）。
- **视觉影响描述**：bug 修复导致**几何查询结果变化**——brick 边界邻域的 SDF
  值/等值面位置修正，最坏 6.9e-2（h=0.05）量级的定位误差消除（修复后同点
  1.4e-3）。既有 golden 无位移（本版全仓测试证实），但 SDF 精度行为已变化。
- **是否有开关**：无。
- **验收**：`mesh_sdf::tests::r3_hausdorff_bound_holds_and_tightens_with_resolution`
  （新增 `≤ √3/2·h` 更严断言 + 实测值表）+
  `mesh_sdf::tests::brick_edge_cells_resolve_global_lattice_not_clamped_local`
  （专挑 ≥2 轴同时落末格的 177 个表面点：旧实现最坏 0.06929246 超阈，新实现
  1.4464e-3，余量 ~30×）。

### R-2026-xx-02：修复 ACEScg（AP1）→ ACES2065-1（AP0）色彩矩阵（按官方 S-2014-004 重录 + 精确逆阵重算）

- **受影响特性**：`prism-math` 矩阵常量 `colorspace::ACESCG_TO_ACES2065` /
  `colorspace::ACES2065_TO_ACESCG`（`crates/prism-math/src/colorspace.rs`），
  以及一切经 `TransformChain` 的 `AcesCg ↔ Aces2065` 线性域互转
  （渲染侧可达 postfx color 相关路径，如 `prism-postfx` `ColorManage`
  经 `effects::color` 的 `apply_color` 消费这两块矩阵）。
- **变化原因**：旧轨常量与 ACES 官方 S-2014-004 矩阵**坐实不符**——
  第三行整体抄错（旧 `[0.0283, 0.1292, 0.8593]` vs 官方
  `[-0.0055, 0.0040, 1.0015]`，逐元素 max ≈ 1.42e-1），第一二行另有
  4 位小数级偏差（~3e-4 ~ 4e-3）；两常量互为精确逆，属「自洽地错了
  一对」。本修复按 S-2014-004 官方全矩阵**重录三行**（逐位取官方值），
  逆矩阵由官方矩阵经 f64 求逆（`colorspace_registry::invert3`）**精确
  重算**（非照抄旧值），并由测试 `aces2065_to_acescg_is_recomputed_inverse`
  每次运行重算复核。
- **视觉影响描述**：bug 修复导致**输出字节变化**——凡经 AP1↔AP0 转换的
  结果改变（旧第三行错误使 AP0 输出的绿/蓝分量偏差达 ~1e-1 量级）。
  修复后旧轨直接矩阵与新轨 `colorspace_registry`（原色推导）一致性实测：
  正向 worst ≈ 1.9e-6、逆向 worst ≈ 2.9e-6（预期 1e-5 内，测试
  `aces_ap1_ap0_matches_registry_derivation` 锁定，不调容差）。
  白点守恒：AP1/AP0 同为 D60 名义白点，官方矩阵行和恰为 1.0（实测偏离
  < 1e-7），白点仍映射白点（`white_point_is_preserved` 容差由 1e-4
  加严至 1e-6）。
- **是否有开关**：无开关。属 bug 修复（宪章 C10：PATCH 修 bug——本修复
  导致输出字节变化，故按 C15 逐条进本清单）。重渲兜底：引擎为静态
  二进制，旧版本可并存安装（C10 逃生门），可用旧版本重渲既有基线。

验收：`crates/prism-math/src/colorspace.rs` 单测（互逆对
`matrices_are_inverse_pairs` / 白点守恒加严 / 逆阵重算验证 / 新旧轨
一致性对拍）。

### R-2026-xx-01：`MergeOp::Over` 半透明层叠半透明层改用标准 Porter-Duff 预乘混合

- **受影响特性**：`prism-core` 合成算子 `MergeOp::Over`
  （`compose::blend_pixel` / `compose::merge` / `ComposeNode` 全部求值路径），
  以及渲染侧经 `nodes::ComposeMergeNode`、`nodes::DepthCompositeNode` 的
  over 合成。
- **变化原因**：修复 over 的两处偏离标准 Porter-Duff 的缺陷——缺 αa
  权重（下层色按 `1` 而非 `αa` 加权）与缺归一化（输出未除以合成 alpha）。
  修复按规格《值域层-预乘混合规格》定义 2.1–2.3 在预乘混合域
  （`C = α·c`）实施；对外 `LayerBuf` 仍为直通 RGBA，接口与存储格式不变。
- **视觉影响描述**：仅**半透明层叠半透明层**（`αa < 1` 且 `αb < 1`）的
  象限输出改变（修复前该象限结果非标准 Porter-Duff；嵌套越深误差复利
  越深，实测 legacy 两层即 ~2e-2）。以下象限**逐位不变**：
  上层不透明（`αb = 1` ⟹ 输出 = 上层，最常见用例）、双不透明
  （⟹ 上层）、下层不透明 + 上层半透明、任一层全透明（⟹ 另一层，
  幂二 alpha 下逐位）。其余算子（plus/screen/multiply/mask）公式零
  改动，黄金值不变。修复后 over 满足结合律（规格命题 2.4），误差结构
  从复利 O(nε) 退化为单层 O(ε)（注 2.4.1），覆盖类子树可走
  `eval_flat` 扁平化路径。
- **是否有开关**：无开关。属 bug 修复（宪章 C10：PATCH 修 bug 不改
  行为——本修复导致输出字节变化，故按 C15 逐条进本清单；影响面为
  「半透明叠半透明」单一象限，维持 PATCH 级）。重渲兜底：引擎为静态
  二进制，旧版本可并存安装（C10 逃生门），可用旧版本重渲既有基线。

验收：`crates/prism-core/tests/qa_over_premultiplied.rs`（规格 §5 六条
全量断言，含 f32 逐位结合不可达的如实记录）+
`crates/prism-core/src/compose.rs` 单测（新语义钉子 4 枚）。

## 音频行为变化清单

### A-2026-11-15：压缩器增益缩减包络初值修正 —— 消除首样本爆音

- **受影响特性**：所有经 `prism_audio::fx::Compressor` 处理、且 `attack_secs > 0`
  的音频轨（`Compressor::default()` 的 attack = 5 ms）。`attack_secs = 0.0` 的调用
  不受影响——包络首样本即收敛，旧实现恰好绕开了该缺陷。
- **变化原因**：`env_db` 是**增益缩减包络**（dB，语义域 ≥0 = 不压缩），旧实现按
  「电平最小值」初始化为 `-120`，使首样本增益 `db_to_lin(120) = 10^6`，在 t=0
  产生百万倍放大的爆音瞬态（实测首样本增益 710,983）。修复为初值 `0.0`
  （0 dB 缩减 = 直通），并补 3 条反向断言钉死该语义。
- **听感影响描述**：**旧值 → 新值**。首样本输出幅度从 `5.67×10^5` 量级回落至
  ≤ 输入幅度（增益 1.0）；前 1 ms 内不再出现 RMS 尖峰；超过 attack 时间常数后
  的稳态段逐样本不变。用户侧成片：起播爆音消失，音轨整体电平不变
  （`-14.2 LUFS` / 峰值 `-0.7 dB`）。
- **是否有开关**：无（行为修正）。需旧观感可回退至 V3.1.1 分发包。

## 性能变更清单（非 C15：输出**逐字节不变**，不改画质）

### P-2026-11-14：V3.1 通用渲染路径——稀疏网格重建（域内 720p 均衡 722.3 → 111.3 ms）

- **受影响特性**：新增 `prism-app render --mode 一致/均衡/快速/自定义` 四档出片。
  `一致` = 原有 `RtBackend` 路径原样透传；`均衡`/`快速` = 新增独立通用路径
  （`prism-render::rt_tiles` 稀疏网格 + 门控重建），路线**只由档位决定**，
  与场景内容无关。
- **为何非 C15**：`一致` 档输出逐字节不变，哈希锚 `78366f3e…` / 3,240,988 B 复现；
  `均衡`/`快速` 为本版新增档位（此前不可用），不与旧版比较字节。既有默认路径无改动。
- **变化原因与实测**（720p / 36 帧 / 端到端含编码，7 次弃高低取中位）：
  | 组 | `一致` 基线 | `均衡` | `快速` |
  |---|---|---|---|
  | 真运动 | 722.3 ms | **111.3 ms**（6.5×） | **76.4 ms**（9.5×） |
  | 静止 | 722.3 ms | **101.7 ms**（7.1×） | **68.9 ms**（10.5×） |
  域外片源（相机在球内 / 广角内壁）9–10×，且与独立 golden 逐位一致。
  整体：16 项域内组合 Σ 4238.6 ms，对 ΣA2 基线 35898.4 ms **净降 88.2%（×8.47）**。
- **算法**：第一遍在 4×4（均衡）/ 6×6（快速）网格节点做本帧真实路径追踪（节点
  样本数与逐像素同预算）；第二遍按单元二阶交叉差分 `s00+s11−s10−s01` 与几何键
  分类——平坦单元双线性重建、几何跨档但同容器且辐射连续者插值、其余补 5 个真实
  样本做 2×2 细分或逐像素。平坦率 <25% 整帧退到单遍直渲（重建不再省时）。
  贴图按 `L = albedo⊙E/π` 分离，节点存辐亮度、像素用 albedo 比值还原高频。
- **是否有开关**：四档 `--mode`；`自定义` 暴露 spp / bounces / 重建阈值。
  重建阈值按档位固定（均衡 0.15/0.60/0.90，快速 0.90/2.50/3.50），不随场景变化。

### P-2026-xx-01：W0-C 性能——1080p/16spp 单帧 10.16 s → 0.72 s（4 核 14.0×，单线程 3.68×）

- **受影响特性**：默认档（`prism-rt` 路径追踪，`RtBackend`）的求值速度与线程模型。
  新增 `[profile.release]`、`prism-render::rt_tiles`（tile 并行）、`prism-rt` 采样器
  的三处整数件重写、相机零长快门快路径、`Scene::intersect` 内联。
- **为何非 C15**：C15 只登记"导致输出字节变化的修复"。本条**输出零字节变化**——
  4 核与 1 核、与改动前的原始单线程版，`cmp` 8,294,400 B **全等**
  （`fnv64 = 2f21205ca22f225b`）。改的是"怎么算"，不是"算出什么"。
- **变化原因与实测**（1080p / 16 spp / 6 弹射，单球 + 方向光）：
  | 层 | 改动 | 实测 |
  |---|---|---|
  | L1 | `[profile.release]` | **原案 `lto="fat"`+`cgu=1` 是 −15% 回归**，改取 `thin`+`cgu=16` ⇒ 1.03× |
  | L2 | 无 `perf`，改「只计数 + 单位成本」双测 | 定位热点：**采样器 60.7%**、`cast_ray` 24.7%、求交 7.0%、BSDF 5.7% |
  | L3 | 固定 32×32 tile + 固定序合并 | 1→4 线程 **3.82×**（并行效率 95.5%） |
  | L4 | 像素级 SIMD | **判定不做**：求交+BSDF 合计仅 12.7%，SIMD 上限 1.06×；且 sampling 的位扫描是数据相关循环，向量化更慢 |
  | L5 | 采样器三件套 + 零长快门 + `intersect` 内联 | 单线程 9.87 → **2.77 s**（3.56×） |
- **确定性口径**：新增 7 项 `rt_tiles` 关卡（`cargo test -p prism-render --lib rt_tiles`）。
  其中 `tiled_matches_pre_tiling_reference_loop` 把 **W0-C 之前的逐像素循环原样写在
  测试里**当参考实现，与 tile 版在 1/4/16 线程下比字节。归约（spp 均值、点积、
  BRDF 求和）**一行未动**，tile 边界 = 像素边界 ⇒ 无跨 tile 浮点合并。
- **是否有开关**：无。`RtBackend::threads` 可调（`0` = 自动 = `available_parallelism`），
  但**线程数不进结果**——它只决定谁在算，不决定算出什么，故不构成"行为开关"。
- **性能数字**（判据口径）：W0-C 前 10.1596 s → 后 **0.7239 s**（4 核）/ **2.7664 s**
  （1 核）。3 分钟 4320 帧：**12.8 h → 52.2 min**。`--fast` 未受影响
  （CLI 实测 78 ms，基线 79.6 ms）。
- **未达标项（如实登记）**：出口判据 1080p/16spp **≤ 0.5 s 未达成**（本机 0.724 s）。
  根因是**运行容器 `cpu.max = 400000 100000`，只有 4 核配额**（`nproc` 报 32 但配额 4），
  4 核理论上限 0.692 s。按实测 95.5% 并行效率外推，**0.5 s 需要约 6 核**。
  详见 `docs/v2.5-W0-算法选型报告.md` §14。

## 能力扩容清单（非 C15：特性扩容——此前被拒场景现在可渲染）

### F-2026-12-05：V3.5 表达层能力补齐（24 项规范缺口 + 早期遗漏点，预发行 v3.5.0-rc1）

- **扩容内容**：以漫士《黎曼猜想》为能力基准（五轮全片分析，见 `docs/能力盘点.md` 737 行），把引擎从「讲义级」补到「纪录片级」。四项决策已定：范围 31 项口径、素材用户优先否则程序化占位、无声 + 讲画共轴、能力展示片。落地的规范缺口——
  - **G1 公式时间维度**：`MathLayout` 输出带时间戳 atom 序列，渲染层按 t 过滤 + 逐项高亮 / 变色。
  - **G2 元素附着** / **G3 手绘标注层**（箭头 / 圈选 / 下划线 / 放大框 / 批注，带绘制进度）/ **G4 遮罩与混合** / **G5 镜头自由度**（旋转 / 跟随 / 震动）/ **G6 符号扩容** / **G7 史料五模板**（人物卡 / 文献卡 / 年份大字 / 知识地图 / 时间轴）。
  - **F1 后处理链**（正式依赖 `prism-postfx`，bloom + 暗角 + 颗粒）、**F2 缓动**（`prism-anim`）、**F3 素材轨道**、**F4 路径生长 / 变形**、**F6 纹理**、**F7 调色**。F5 音频链按决策不接（片子无声）。
  - **N13 公式局部改写 + tween**（`xⁿ→nˣ→n⁻ˢ`）/ **N14 计数驱动布局** / **N15+N18 表格重填与逐格着色** / **N16 矢量参与实拍构图** / **N17 讲画共轴**（`TimeRef` 由字幕时间戳驱动画面动作） / **N19 共享元素过渡**（match cut 降级版）/ **N20 方向性入退场** / **N21 节点图** / **N22 进度轴**。
  - **N17 讲画共轴**为本轮性价比最高项：`TimeRef::{Absolute, CaptionAt, CaptionSpan}` 在 `Shot::to_clip_resolved` 一次性解析为绝对秒数，渲染层不改，旧手写秒数向后兼容。
- **为何非 C15**：全部为新增能力 / 接线；新增 Track 变体不改旧 `ClipSpec` 与旧 Track 字段，V3.1–V3.3 黄金测试与台本逐位兼容。字体系统 / 符号扩容的渲染行为变化另见顶部 R 清单。
- **是否有开关**：全部以新增 Track 变体 / 默认开关字段提供，旧场景零影响；后处理与缓动为出片管线接线。
- **验收**：`crates/prism-author/tests/v34_capabilities.rs` 关系断言 11 条 + `prism-text` 229 条；能力级口径见 `docs/能力盘点.md` §6（换参数画面必须变）；V3.3 的 4500 帧回归通过。能力展示片 `output/v34_showcase.mp4`（640×360 / 24fps / 18s / 无声 / 深黑），QA 独立抽帧验过无 tofu、无塑料蓝。

### F-2026-11-15：V3.1.1 场景装配全链路接线（多球 / 多灯 / 新几何 / 材质等）

- **扩容内容**：此前被 DSL→渲染装配层截断的能力全部接通——
  ① **多球**：`prism_core::Scene` 改 `spheres: Vec<SphereDesc>`（各球独立球心 / 半径 / 材质），
  删除 `parser` 的单球拒绝分支与 R5013；② **多灯**：`light` 支持 `kind = directional /
  ambient / rect / sphere / environment`（缺省 `directional`），灯型 / 方向 / 颜色 / 强度
  真实参与 NEE 采样与着色，v2 `stage3d` 的 light 节点从 `deferred` 进入渲染消费面；
  ③ **新几何**：`sdf` 支持 `box / plane / paraboloid / mesh`（含字段白名单与求交翻译）；
  ④ **材质 / 介质 / 纹理 / 实例 / 毛发 / 位移**：按声明的渲染能力路由到 rt 波前路径，
  复用唯一 `translate_scene` 翻译链；⑤ 铁律：DSL 声明但渲染侧不支持的字段 / kind 一律
  编译期报错（P1002 / P1027 / P1028 / P1029），禁止静默忽略。
- **为何非 C15**：能力为新增接线；但缺省路径亮度与文字层相位变化已计入上条 R 清单。
- **是否有开关**：多球 / 多灯 / 新几何为语法扩容（旧文档不受影响、缺省行为保持）；
  渲染能力路由无开关。
- **验收**：`crates/prism-render/tests/qa_v311_wiring.rs` 11 用例（含 10 项「改 DSL → 像素变」
  参数敏感性断言与「声明未支持必报错」反向断言）；全量 `cargo test --workspace`
  **243 组 / 4768 项通过 / 0 失败**。

### F-2026-xx-05：V2.5 能力扩容 T9（R-13 自适应采样接产品路径 + 浏览器 wavefront 运行时腿）

- **扩容内容**：①`prism-app render --adaptive <TOTAL>` 新档——
  `prism-postfx::AdaptiveRtBackend`（同一 `prism-rt` 渲染核 + A5/C2 逐像素预算
  分配；与均匀档共用 `translate_scene`/相机/aesthetic 全部实现；预算不足
  结构化报错不静默降级）；②浏览器 WebGPU wavefront 运行时腿全通
  （realgpu 21/21）：`gpu.wavefront_path` golden 对拍、`gpu.scene_frame_v3`
  V3 剖面（含实例表 + 实例 TLAS）、`gpu.rt_wavefront_multi`——期间修复
  `BG_CAP` 越界、`layout:"auto"` 稀疏绑定（`u32::MAX` 哨兵 + 宿主跳过）、
  `WF_STAGE_GROUPS` 组前缀、`Material.kind@40` 打包、槽位 pixel-major 映射
  五处接线缺陷（详见报告 §29.3）；③`wavefront_path_golden.bin`（WPG1，
  15,580 B，三配置）与 `qa_wavefront_parity` / `qa_wavefront_r10` /
  `qa_wavefront_golden` 三套判据入库。
- **为何非 C15**：全部为新增能力/接线；既有可渲染工程输出逐字节不变。
- **是否有开关**：`--adaptive` 为显式 CLI 档位（默认档不变）；浏览器腿无开关。
- **验收**：`cargo test -p prism-gpu --test qa_wavefront_parity`（R-1/R-6 逐位）、
  `qa_wavefront_r10`（白炉 |L−1|≤1e-2 @1024 样本 + 无偏 ≤5e-3 @8192 样本 + GPU↔CPU 逐位）、
  `qa_wavefront_golden`（三配置）、`cargo test -p prism-postfx`（C2 回路 9 条）、
  `node crates/prism-gpu/web/ci_wasm_verify.mjs`（realgpu 21/21）。

### F-2026-xx-04：V2.5 能力扩容 W3（几何实例化，C1 两级 BVH）

- **扩容内容**：
  1. **共享几何可真实例化**（此前只有"展平"一条路）：`Scene.instances` 的 112 B 定桩记录
     由"无人读"变为**真渲染**。TLAS 复用 `aabb_bvh::AabbBvh`（SAH，12 桶），BLAS 复用
     `bvh::Bvh`（SAH + 严格 `<` tie-break）；**同一原型几何只建一次 BLAS**，构建成本与
     实例数解耦（10,000 实例实测 TLAS 构建 **4.1–4.3 ms**（3 次运行）、TLAS 0.179 MiB / 4095 节点，
     实例表恰 **112.0 B/条**）。剪枝有效性：10k 实例 512 射线，TLAS **3.142 ms** vs
     线性兜底 **202.2 ms**（**64.3×**）。
  2. **逆矩阵只在 CPU 算一次并存进记录**（3×4 仿射 + 3×4 逆，`from_affine` 余子式求逆），
     三个后端读同一份字节——**禁止各后端自行求逆**（§4.2 约束）。`det < 0`（镜像）在
     flags 里记 `INSTANCE_FLAG_MIRRORED`，法线走向按 `det(A)·A⁻ᵀn` 反号，非均匀缩放 +
     剪切下与展平几何**逐位对拍**（含反向自证：直接乘 `A` 的 dot < 0.99 会被判错）。
  3. **`t` 参数不换算**：局部射线取 `o_l = M⁻¹o`、`d_l = A⁻¹d`（**不归一化**），
     故 `o_l + t·d_l ≡ M⁻¹(o + t·d)` 对**同一个 `t`** 成立 ⇒ 世界空间 `T_MIN` /
     `t_max` / `SURFACE_EPS` 直接用于局部求交，零转换、零精度损失（§4 里的"最难点 2"
     被**消掉**而不是"算对"，见报告 §16.2/§16.4-A）。
  4. **glTF 改为保实例**：`parse_gltf_scene` 返回「共享几何表 + 实例记录」，节点变换不再
     烘进顶点；3 节点引用同一 mesh ⇒ 几何 1 份 + 实例 3 条（`saved_copies = 2`）。
     顶点数据本身**不再复制**，`parse_gltf` 变兼容壳（`GltfScene::flatten`，
     与 W3 之前**逐位等价**：合成变换末行恒 `(0,0,0,1)`，`w` 精确为 1）。
  5. **USD 停止展平**：新增 `build_scene_instanced[_report]`，Xform 链留在实例记录里、
     原型顶点保持局部坐标，共享原型按 **FNV-1a 内容指纹**去重。
  6. **运行时校验**：`Scene::validate_layout()` 第 5 步新增 `validate_instances`
     ——`geom_id`/`mat_id` 越界、矩阵非有限、identity 标志与数据不符、`pad != 0`、
     `det(A)·det(A⁻¹) ≉ 1` 全部拒绝。
- **未点亮 / 待验分述**：
  - **GPU 三后端不渲染实例**（`scene_abi` V3 `nodes` 槽仍"只有表、无编码器"）。
    这不是"静默少画"：`SceneRenderRequest` **没有实例字段**，实例从 `prism-render` /
    `prism-gpu` 侧**结构上不可达**，故 CPU/GPU 不会分歧；将来把实例接进 DSL 时，
    须同时接三个后端 + `scene_abi` 编码器，缺一不可。
  - **USD `instanceable` 语义未解析**：本次只做到"不再展平 + 内容指纹去重"，
    `instanceable` 元数据本身仍未读（去重是**保守**的：几何相同即共享，与 `instanceable`
    无关，故不会误共享不同几何）。
  - **glTF 材质映射仍是近似**：`gltf_default_material` 只把 `baseColorFactor` 映成
    Lambert，PBR 全量映射未做（与 W1-B 纹理同批）。
- **开关**：无。老入口输出逐位不变（CLI 默认档 `a81a6b4f…aad5`、`--fast` `ef012e5b…ade6`
  与 §13.4 回归锚完全相同；`parse_gltf` 走 `flatten` 兼容壳）。**唯一偏离规格的是非掠射
  判据的适用条件**：`t` 相对误差 ≤ 1e-6 在 `|cos| ≥ 0.4` 下 **0 条超阈**，掠射
  （`|cos| < 0.37`）下 f32 条件数本身不允许，已按实测登记为偏离（报告 §16.4-B）。

### F-2026-xx-03：V2.2 能力扩容（曲线图元 GPU 覆盖 / 材质库十种 + 各向异性 / SVGF 第二阶段 / 光谱色散切片）

- **扩容内容**：
  1. **曲线图元可渲染**（#A-2）：圆柱 / 圆锥 / 圆环 / 旋转曲面四类解析图元此前**不可渲染**
     （场景只有球 + 灯各 8 槽）。新增 `prism-geometry/curve_tess.rs` 弦高受控三角化
     （`hausdorff_bound = r_max·(1−cos(π/seg))`）+ 扁平 BVH，并**同时接通两条渲染路径**：
     CPU 参考（`CpuRefBackend` 三角化 → `Bvh` → `ray_intersect`，含 tie-break）与
     Vulkan megakernel（`spirv_rt` 参数块 22→24 字、绑定 4→6、`OpTypeArray` 存储数组、
     双栈 BVH 遍历、Möller–Trumbore）。**lavapipe 实机硬判据**：四图元全部
     `max_channel_delta=0 && differing_pixels=0`（`software_icd=true`），双跑逐位一致；
     WebGPU 侧 `scene_frame.wgsl` 同语义（栈式遍历），两目标锚定 + 槽位 ABI 钉偏移。
     场景 ABI 由 V1（4 绑定）升 **V2（6 绑定 `params/spheres/lights/triangles/nodes/out`，
     输出恒为末位）**，`scene_abi` 为唯一真源、`web/device.rs` 全量从它派生。
  2. **材质库扩至十余种 + 各向异性**（#B-3）：`MaterialKind` 由 4 变体扩至 ≥10 预设
     （可渲染口径，测试钉住计数）；principled 新增 **GGX 各向异性**（能量补偿闭式近似，
     无迭代）——`α_t==α_b` 时与既有各向同性 GGX **逐位一致**（退化判据）；DSL `material`
     块新增各向异性字段（含行列号诊断），**老 3 字段场景输出逐位不变**；能量守恒
     furnace 测试常驻（白炉半球积分反射率 ∈ `[1−ε,1+ε]`，含反向自证）。
  3. **SVGF 空域降噪第二阶段**（#B-2）：新增 G-buffer 引导**时域重投影**（motion vector
     闭式给出，不用光流、不引第三方）+ **方差引导 à-trous**（保持有理核、零超越函数）；
     静态相机 + 静态场景下重投影累积与「帧 0 起重放」**逐字节一致**。动态场景实测
     **PSNR = 43.4 dB**（判据 ≥40）、同等画质 **sample 数下降 91.7%**（判据 ≥50%）。
  4. **光谱渲染切片**（#B-1）：采样维度新增 λ 轴，自研 **CMF 分段有理式**拟合
     （零 crate、零超越函数），RGB↔光谱升采样；退化一致性——单波长 + 恒定谱反射率下
     与 RGB 路径**逐字节相等**；色散棱镜 golden 帧红/蓝质心分离 **2.504 px**
     （阈值 1.0，`cauchy_b=0` 对照组 0.917 证明判据对色散真响应）。
  5. **计数与帧池**（#D-2，非渲染能力，随版交付）：自研 `CountingAllocator`（零 crate）
     + `Framebuffer` 帧池 + `as_ptr()` 零拷贝身份判据；同场景两跑计数逐项相等、池中性逐字节。
- **未点亮 / 待验分述（G4/G7）**：
  - **WebGPU 渲染路径**（#A-1）：`scene_frame.wgsl` + `web/device.rs` 真实路径 + 4 绑定
    + `abi.rs` 场景项均已交付（**代码就绪**）；**真机 Chrome/Edge 未验**（沙箱仅 SwiftShader
    软件实现，语义已判对，剩余风险是驱动浮点差异）。README 边界行**不因本项改写**。
  - **Metal**：本仓**不提供独立 Metal 后端（不点亮）**，不引入任何第三方翻译层依赖；
    `metal/`（含 1,484 行 MSL）退为**历史资产**，`is_available()` 恒 false。
  - **硬件编码**（#C-2）：VAAPI 侧推进到「**绑定就绪**」（`extern "C"` 函数表 + `dlopen`
    符号解析 + 结构化 `Unsupported`），**不声称可编码**；真机出码待验。
- **开关**：无。以上均为行为扩容；唯一的行为变化项（折射法线口径）见 `R-2026-xx-06`。

### F-2026-xx-02：V2.1 能力扩容（Vulkan 光追实帧 / USD R1·R3 判据 / 签名闭包 S3 / 异质体积 / Metal 门控）

- **扩容内容**：
  1. **Vulkan 光追管线真实化**（#11）：`render_scene` 由「恒返回空帧、调用方
     回退 CPU」升级为 **lavapipe 实机真实出图**（自研发射器 `vulkan/spirv_rt.rs`
     光追 megakernel + `vulkan/scene.rs` dispatch 编排）。实测 64×48 / 113×47
     与 `CpuRefBackend` **max_channel_delta=0、differing_pixels=0（逐字节
     一致）**，GPU 双跑逐位一致；16×16 空场景全帧背景色 256/256 像素一致。
     `is_available()` 升级为 **compute ∧ render 双自检**（可用却出空帧的组合
     被测试排除）。Metal 同构移植（设备无关部分 + MSL kernel 源）+ 编译门控，
     `is_available()` 保持 false（**未实机验证、不点亮**，诚实留名）；WebGPU
     可行性结论见 `docs/v2.1-WebGPU可行性评估.md`。
  2. **USD 资产 R1/R3 判据**（#9）：新增「同构保持」（表示签名等价）与
     「保真度界」（Hausdorff `≤ √3/2·h`）的形式化与测试；R2 字节往返不动点
     不回归。
  3. **签名闭包 S3 收尾**（#8）：`cache_key_with_mode` —— 迭代节点键含
     `(ε,n)`（经 ChannelDef 0x5333 编码）、流节点键含 frame、S4 逐出中性；
     `mode=None` 时逐字节退化为旧 `cache_key`（零回归）。
  4. **异质体积**（#10）：`HeterogeneousMedium`（Woodcock delta tracking，
     σt 空间变化）+ 格心采样口径修正；σt 恒定场与均匀实现**逐位一致**
     （退化一致性）。**已接入渲染链路**（QA-F2 结清）：场景介质盒统一为
     `enum Medium { Homogeneous, Heterogeneous }`，integrator 与 wavefront
     双路径均可消费；均匀路径的采样流消耗与像素输出**逐字节不变**（单均匀
     分支），异质路径按需多抽一个接受均匀。无偏性口径如实分述：`shadow_transmittance_tracked`
     （调用方喂独立均匀）300k 样本内对 Beer 定律偏差 < 1%；生产入口
     `shadow_transmittance`（2-uniform 签名）的空碰撞派生链已由乘法链改为
     splitmix64 去相关（QA-F1：旧链实测 +1.08% 正偏），修复后由测试
     `shadow_transmittance_production_entry_unbiased_vs_beer` 钉在 2% 内。
- **为何非 C15**：全部为新增能力；既有可渲染工程输出逐字节不变（GPU 出帧与
  CPU 参考 0 差异；新增签名键只在带模式调用时生效）。R3 修复本身另有
  C15 条目（R-2026-xx-04）。
- **是否有开关**：无（新增能力，不改变既有路径行为）。
- **验收**：`prism-gpu/tests/qa_render_scene.rs`、`prism-io/tests/qa_r1_representation_signature.rs`、
  `prism-core/tests/qa_signature_s3_closure.rs`、`prism-render/tests/qa_incremental_s3.rs`、
  `prism-rt/tests/qa_heterogeneous_volume.rs` +
  `integrator::tests::heterogeneous_medium_render_path_is_reachable_and_matches_beer`
  （渲染路径可达性 + 整画面 Beer + 两遍逐位确定性）。

### F-2026-xx-01：movie 成片路径新增 sim（S3 约束梯度流，cloth）节点渲染支持

- **扩容内容**：`prism-render` movie 路径（`render_movie` /
  `render_movie_frame`，`crates/prism-render/src/movie.rs`）新增
  `StructureId::ConstraintFlow`（sim，当前种类仅 cloth）消费：自包含
  XPBD 求解器（半隐式欧拉 + 距离约束投影，数值纪律逐位对齐
  `prism-physics` 的 xpbd.rs）+ 帧循环驱动（`SimTimeline` 跨帧快照库）。
  此前含 sim 节点的场景在 `classify_node` 按 `R5010`「sim 暂不支持」
  显式拒绝；现在该类场景可渲染（粒子叠加为暖橙圆点）。`R5010` 对
  particles / compose / 未知结构的拒绝不变——仅 sim 一族解禁。
- **为何非 C15**：C15 只登记「bug 修复导致的输出字节变化」；本条是
  能力扩容——此前直接报错的场景现在成功出图，既有可渲染工程的输出
  逐字节不变（无字节变化可登记，故不进《渲染行为变化清单》。
- **确定性口径**：模式元数据（substeps / iterations / residual_eps）
  经通道定义（tag = 0x5333）哈希进帧签名——改迭代参数 ⇒ 签名变 ⇒
  快照/缓存不误复用；同参数两遍渲染逐字节一致；快照装配跳帧 ≡
  顺序推进；冷 seek（无前驱快照）按 `P3012` 结构化报错，绝不静默
  fallback 到初态。
- **是否有开关**：无开关（新增能力，不改变既有路径行为）。

验收：`crates/prism-render/tests/movie_sim_timeline.rs`（帧循环出图 /
确定性 / seek 等价 / 冷 seek P3012 / 模式元数据进签名与缓存键）+
`crates/prism-render/src/movie.rs` 单测。

---

## 语言前端与门禁（非 C15：新增 v3 前端，既有渲染字节不变）

### V3.0-W1-01：定桩 + 语言内核 + 确定性求值（W1 收口）

- **扩容内容**：
  - 定桩先行：`docs/v3.0-语言规格.md` 在解析器动工前冻结求值顺序 F-1~F-5
    与种子方案 F-6~F-10；`docs/v3.0-触达规格表.md` 39 行逐行填实
    `api_path:line` 与引擎侧公开参数全集（门禁逐行回读源码复核）。
  - `prism-dsl` 新增 `// prism-dsl 2` 前端：独立词法面（缩进栈 / 三引号 /
    插值）、AST、LL(1) 语句 + Pratt 表达式、确定性受限子集执行器
    （`src/eval.rs`）、降级装配（`codegen::v3`）。`emit` 把计算结果展开为
    **v2 块文本**后交既有 `compile_v2`，语言层不重建节点图、不重实现数学。
  - `prism-app render` 的编译入口改走 `compile_auto` 分派：无头 / 版本 1
    与旧 `compile_v2` 完全等价；版本 2 走 v3 并降级成同一份 `CompileV2Output`。
  - `prism-core::eval::hash_mix` 由测试模块提升为生产 API（算法逐字不变），
    新增 `hash_mix_bytes` / `hash_mix_unit_f32` / `hash_mix_unit_f64`；
    `prism-math::det_scalar` 补齐 15 个零 libm 标量函数（含固定 6 步牛顿 `det_sqrt`）。
- **为何非 C15**：旧 `.prism`（v1 / 版本 1）路径一行未改，三个黄金文件 md5
  对账一致、既有 golden 全绿；`compile_auto` 对旧文件与 `compile_v2` 逐字节等价。
  既有可渲染工程输出帧**无任何字节变化**，故不进《渲染行为变化清单》。
- **确定性口径**：Q32.32 定点数值域、零 libm、零线程；`rand(tag)` 唯一走
  `hash_mix(seed, tag, eval_ordinal)`；seed 与求值轨迹 `trace` 一起进
  `artifact_hash`；求值严格左→右深度优先、容器按声明序、`for` 上界编译期
  可判定（上限 4096 步）；换序 / 换种子 / 换语句序三类反例均可检出。
- **是否有开关**：有——仅首行 `// prism-dsl 2` 进入 v3 前端；版本 1 / 无头
  文档永久走旧路径，零损失契约不变。
- **验收**：`cargo build --workspace` 通过；受影响 5 crate 共 **906 passed /
  0 failed / 0 ignored**；`coverage_gate` 9 条（含 6 类错误注入全判红）、
  `v3_language` 12 条（A1 八类正例 + 逐条负控共 25 例、非法语义静态拒绝、
  版本头 / 求值 / 降级三段式负控、两跑逐字节、换序、md5 对账）、
  `v3_homologous` 4 条（`render_movie` 同源对拍逐字节）全绿。
  覆盖率实录：结构 39/39 = 100.00%，DSL 字段映射行 15/39 = 38.46%，
  参数级全名 0/225 = 0.00% / 末段 18/225 = 8.00%（W1 如实输出，不设阈值）。

### V3.0-W2-01：求值链贯通 + 39 项能力触达（W2 收口）

- **扩容内容**：
  - `prism-dsl` 新增 `cap "编号" { 参数全集 }` 通用声明块（顶层 / scene 内
    双入口）与 `src/wiring.rs` 39 行运行时唯一事实源 `CAPABILITY_ROWS`；
    `CompileV2Output` 新增 `wiring` 装配字段（W1 的 14 个 pub 字段 / 分母 225
    → W2 的 15 个 / 分母 226，如实登记，非迁就代码改判据）。
  - `prism-render::movie` 的 R5010 拒绝点改为七族节点接入求值链源头；
    `Deliverable` 新增 `wiring_trace` 逐帧凭证，`wiring_frame_values` 在
    渲染前逐帧解算任意时序参数。
  - `prism-app::w2_eval` 单向下达七族既有求值器（`prism-rt` / `prism-core` /
    `prism-particles` / `prism-physics` / `prism-audio` / `prism-postfx` /
    `prism-geometry` / `prism-text` 的公开 API），只接线不重实现；
    `prism-app` 新增 3 条 workspace path 依赖，零第三方。
  - `coverage_gate` 扩到 15 条；新增 `w2_wiring`（9 条）与
    `w2_end_to_end`（8 条）运行时对拍 / 错误注入 / L3 / 零损失测试；
    新建 `docs/v3.0-W2-实录.md`，回填 `docs/v3.0-触达规格表.md` 的
    `dsl_fields`、第 8 列 `wiring_ruling` 与覆盖率实录。
- **为何非 C15**：旧 `.prism` 不声明 `cap` ⇒ `wiring` 恒空 ⇒ 求值凭证为空、
  CLI 不打印新字段、材质 / 光源不被覆盖 ⇒ 既有可渲染工程输出帧
  **无任何字节变化**。三个黄金 `.prism` md5 对账一致，同文件同种子两跑
  成片逐字节一致，换序反例可检出。故不进《渲染行为变化清单》。
- **确定性口径**：接线值全整数 / f32 位型，`BTreeMap` 固定序，零 libm、
  零线程；节点通道解算走既有 `sample_binding` → `PropertyChannel::sample_ctx`，
  随机源仍为 `eval.rs:592` 的 `hash_mix`，未新造种子。
- **是否有开关**：有——仅文档显式声明 `cap` 块时启用接线通路；旧文件与
  无 `cap` 的新文件永久走零损失路径。
- **验收**：`cargo build --workspace` 通过；受影响 5 crate 共 **929 passed /
  0 failed / 0 ignored**（W1 基线 906 → +23，只增不减）；`coverage_gate`
  15 条输出 39/39、226/226 = 100.00%；七族端到端样例 7/7、R5010 销号 7/7；
  同源对拍 0 差异；L3 六类核心项两帧值与解析式逐位一致；删任意一行 /
  拆任意单个字段（33 行 / 198 参数）全部判红。详见 `docs/v3.0-W2-实录.md`。

### V3.0-W3-01：观感体系独立波（`finish` 双一等档 + 六族生成源头注入）（W3 收口）

- **扩容内容**：
  - `prism-dsl` 新增 `finish = analytic | crafted { ... }` **一等字段**（D-30）：
    `src/finish.rs` 承载行式扫描 + 等长遮罩（保 W1 前端行号不变）、六族
    `TraceFamily`/`TraceDim`（每族独立 `enabled` + `strength 0..1000`，均可设 0）、
    `FinishPlan` 规范字节序列、`RubricPlan`（f32 位型还原 critic 五维 `Target`）、
    P9001–P9012 九类三段式带行号错误。`WiringPlan.finish` 挂到 W2 唯一事实源，
    `canonical_bytes()` 扩 `0xF3 + FinishPlan`；F-8 产物哈希经
    `mix_artifact_hash` 扩链、F-5 求值轨迹经 `trace_event` 插入首事件。
    诊断行号不进产物，保证「语言声明 ≡ 直接调引擎 API 构造同一观感配置」
    逐字节同源（V5、禁止两端同错）。
  - **生成源头逐帧注入**（§3.4）：`wiring.rs::resolve_frame` →
    `finish::inject_frame_values` → `movie.rs::wiring_frame_values` →
    `render_scene_frame` 渲染前链路写入六族 `w3.<族>.signal`，在组装
    `Material`/`Light`/`Scene`/`Camera` **之前**消费（轨道半径 / fov / 构图中心 /
    球体半径 / 粗糙度 / 金属度 / 光源 / 对比度 / 不等长呼吸）。每族独立开关，
    关闭族连 `signal=0` 键都不写（绝对匀质）。种子化确定性噪声只走
    `prism_core::eval::hash_mix`（五族）与 `prism_noise::pcg::hash2_f32`
    （几何族，与 `generators.rs:145` 同源）。
  - **六族现有 crate 只接线、不重实现**（D-32 / 红线 1）：`prism-app::w3_eval`
    把 `w3.<族>.signal` 作为实参交给 `prism-author`（easing）/`prism-genart`
    （Voronoi）/`prism-postfx`（film/dof）/`prism-aesthetic`（critic 五维）/
    `prism-audio`（score/beats/harmony/reactive）既有 API，真实返回值进
    `digest`；`prism-app::w3_blind` 用确定性可计算判官（三条解析性指标）
    做成对盲测，`prism-aesthetic::critic` 五维只作画质不退化侧证、不进胜率。
  - **两条治本禁令 → 静态门禁**（§3.3）：`posthoc_gate`（帧后贴皮 `P9011`）/
    `true_random_gate`（真随机 `P9012`）编译期全文检查，接在 `codegen_v3`
    之后、与选档无关；`analytic` 同样判红。旧 `post { grain }` 帧后节点保留
    不删（零损失），仅作 §3.3 负控样本，非 W3 通路。
  - 新增 `docs/v3.0-痕迹维度表.md`（§3.4 逐行冻结）、`docs/v3.0-盲测协议.md`
    （冻结样本池 64 对 / 门槛 0.75 / 判官逐对输出）、`docs/v3.0-W3-实录.md`、
    `scripts/w3_blind.sh` 与 `--example w3_blind` 可复现脚本；`prism-app`
    新增 3 条 + `prism-dsl` 新增 1 条 workspace path 依赖，零第三方。
- **为何非 C15**：**受影响特性** = `// prism-dsl 2` 文档的观感档位声明与
  六族渲染前信号，以及 `prism-app render` 的「观感凭证」stdout；
  **变化原因** = 作者指令「塑料感在生成逻辑太解析、太完美、无介质，
  加 CSS 也没用」，须把痕迹注入渲染前生成源头，而非帧后贴皮。
  **视觉影响描述**：**旧值 → 新值仅当显式声明 `finish = crafted`** 时发生
  （六族有界微扰改变轨道/材质/光源/相机/时长 ⇒ 出片帧按声明强度变化）；
  `// prism-dsl 1` / 无头旧文件按 D-24 恒等 `analytic`（非取默认，
  `wiring.finish = None`、求值链零变化），`finish = analytic` 不降级为 v2
  块、`lowered_source` 与 W1 逐字节一致、六族注入恒 0 ⇒ 既有可渲染工程
  输出帧**无任何字节变化**，三份黄金 `.prism` md5 对账一致、两跑成片
  逐字节同帧。V4 明确「匀质同样是能力」，`analytic` 不因「不够搓」判失败。
  故与 W1/W2 同口径**不进《渲染行为变化清单》**。
- **确定性口径**：六族信号全整数 / f32 位型，`BTreeMap` 固定序，零 libm、
  零线程、零系统时间、零真随机；随机源沿用 `hash_mix` / `pcg::hash2_f32`
  未新造；`finish` 规范字节 / `receipts_bytes` / 盲测 `canonical_bytes` /
  成片 MP4 两跑逐字节一致；盲测门槛 0.75 与 critic 容差 0.25 定桩于跑测之前，
  不事后调整。
- **是否有开关**：有——`// prism-dsl 2` 文档**必须显式**写
  `finish = analytic | crafted`（漏填即 `P9001` 报错，编译器不替用户默认选档）；
  仅 `crafted` 启用六族注入与观感凭证，`analytic` 与旧文件永久走零损失路径。
  每族另有独立 `enabled` / `strength`（可设 0），用户要「只有运动带呼吸、
  几何绝对匀质」可直接表达。
- **验收**：`cargo build --workspace` 通过（仅 2 条既有无关警告）；受影响
  5 crate 共 **965 passed / 0 failed / 0 ignored**（W2 基线 929 → +36，只增不减，
  W3 净新增 36 条测试）；`coverage_gate` 15 条输出 **39/39、226/226 = 100.00%**
  不退化；V1 档位忠实 / V2 五负控全 FAIL 带行号 / V4 匀质一等 /
  V5 同源逐字节 / V6 零损失全绿；错误注入集 17 例逐码判红；**V3 成对盲测
  64/64 = 1.0000 ≥ 冻结门槛 0.75**、两跑逐字节一致、反假绿负控 0.4375、
  critic 五维 0 退化（`sharpness` 单维 Δ −0.524983 如实披露，总分 −0.099999
  在容差 0.25 内）。未跑 `cargo test --workspace --release`（按 §5.4 留给 W4）。
  详见 `docs/v3.0-W3-实录.md`。

### V3.0-W4-01：单文件形态 + 统一顶层入口 + 收官（W4 收口 / V3.0 终态）

- **扩容内容**：
  - `prism-dsl/src/film.rs`（新增）：`asset` 一等声明（`exr` / `font` / `audio`
    三类，内容哈希 `hash_mix_bytes` 锁定、产物哈希只混入 `(name,kind,hash,inline)`、
    **永不混入路径**）、`AssetSource`（外部引用为主 / 内嵌可选 / 纯哈希声明）、
    `AssetResolver`（`NullResolver` / `DirResolver` 注入式外部校验）、`asset_ref`
    引用闭环、`ChannelPlan`（`expr` 解析式 / `key` 关键帧，复用既有
    `PropertyChannel::sample_ctx`）与 `apply_timed_channels` 渲染前覆盖层。
    `P9501`–`P9514` 三段式带行号错误。行式扫描 + 空行遮罩（与 W3 `scan_finish`
    同款），W1 冻结的 LL(1)+Pratt 前端一行未改。
  - `compile_film` 统一编译侧：按版本头分派，旧文件 `FilmPlan` 恒空（零损失），
    命名通道降级进既有 `CompileV2Output.channels`（`w4.drive.<target>`，
    **不新增任何结构字段**，E-8 覆盖率门禁 226 分母恒定）；`compile_v3` 把
    单文件声明规范字节扩链进 F-8 产物哈希（空 plan 恒等）。
  - `prism-render/movie.rs::wiring_frame_values` 渲染前覆盖层：命名通道逐帧值
    写进 `WiringFrame`，六族 `w3.<族>.strength` 同步按 W3 同一公式重算 `signal`
    （生成源头，非帧后贴皮）；无 `w4.drive.*` 时立即恒等返回。
  - `prism-app`：`[[bin]] prism` 统一顶层入口（`prism render <file.prism>`，
    复用唯一 `cmd_render::run`）；`cmd_render` 接 `compile_film` + 外部资产
    内容哈希校验（缺文件 `P9508` / 篡改 `P9509` 三段式带行号）+ 单文件凭证。
  - `examples/films/{analytic,crafted}.prism` 双档样例（3 分钟形态低分辨率
    确定性档，K-4）、`scripts/w4_cold.sh` 可复现脚本、`w4_film.rs` /
    `w4_end_to_end.rs` 判据测试、`docs/v3.0-W4-收官实录.md`。
- **为何非 C15**：**受影响特性** = `// prism-dsl 2` 文档的单文件声明面、
  `prism render` 的统一入口与「单文件凭证」stdout、以及显式声明了命名时序通道
  的 v3 片子；**变化原因** = 作者契约 A5/A6/A7、D-27、§5.3 W4 行「一部片子 =
  一个文件、资产内容哈希锁定、一条命令出片、任意参数时序驱动、报错质量全量
  注入」。
  **视觉影响描述**：**旧值 → 新值仅当显式声明 `asset` / `channel`** 的 v3
  文件发生（命名通道在渲染前驱动参数 / 六族痕迹强度）；`// prism-dsl 1` /
  无头旧文件走 `compile_v2`、根本不经过 `film`，不声明 `asset`/`channel` 的
  v3 文件 `FilmPlan` 空 ⇒ 遮罩源码逐字节相同、产物哈希混入恒等、
  `base.channels` 零追加 ⇒ **既有可渲染工程输出帧无任何字节变化**，三份黄金
  `.prism` md5 对账一致、两跑成片逐字节同帧。`analytic` 档编译期门禁
  `gate_analytic_trace_drives` 判红任何 `w3.*` 驱动（不许偷加噪）。
  故与 W1/W2/W3 同口径**不进《渲染行为变化清单》**。
- **是否有开关**：有——`// prism-dsl 2` 文档必须**显式**声明 `asset` / `channel`
  （漏必填即 `P95xx` 报错，不取默认、不静默降级）；`finish = analytic | crafted`
  仍由 W3 强制显式（漏填 `P9001`）；外部资产缺失 / 内容哈希不符由
  `verify_external_assets` 结构化报错，不静默替换。双档样例 3 资产全 `inline`
  自包含，空环境（无 ffmpeg / 无 GPU）`prism render` 退出码 0。
- **验收**：`cargo build --workspace` 通过（仅 2 条 V2.5 既有无关警告）；
  **`cargo test --workspace --release` 4580 passed / 0 failed / 0 ignored /
  exit 0**（基线 4456 → +124，只增不减；237 组 test result 行逐行 0 failed /
  0 ignored；全仓唯一一次，按 §5.4 在 W4 跑）；`coverage_gate` 15 条 **39/39、226/226 =
  100.00%** 不退化；W4 新增 `film.rs` 7 单测 + `w4_film.rs` 8 + `w4_end_to_end.rs` 6
  + `w4_probe.rs` 1 全绿；四类错误域 W1 §2 定义的 **25 个可达码 100% 逐码覆盖**
  + W4 声明域 11 码 = **36 条注入 × 5 项断言 = 180 项全绿**（`W1_FOUR_DOMAIN_CODES`
  硬闸防「代表覆盖冒充全量」）；
  双档两跑逐字节一致（92,192 B / 92,063 B）、空环境冷启动退出码 0、
  3 个 `.prism` md5 未变、`Cargo.lock source=` 0、`spv_freshness` 5/5。
  **D-26**：实测 W1–W4 语言层新增后 `prism_gpu.wasm` = **713,309 B**，对照
  V2.5 收官源码同口径重编同为 713,309 B ⇒ 语言层增量 **0 B**；相对 §8 D-26
  旧口径 458,752 B 超 254,557 B（如实给数字），该超出全部来自 V2.5 期间
  wavefront 对拍链（V2.5 已按 §27 正式重新议定上限 786,432 B 并落档），
  本波**不改任何上限数字、不删功能、不砍判据、不软化阈值**，按 §27 写正式
  裁定条目显式落档。详见 `docs/v3.0-W4-收官实录.md` §8。
