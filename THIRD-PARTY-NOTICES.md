# 第三方字体资产与许可声明（V3.3 数学字体系统）

本项目分发的内置字体资产、以及由用户自行导入的可选字体，其来源与许可如下。
Rust 运行时**零第三方 crate 依赖**；fontTools / cu2qu 仅在构建期或用户脚本中使用。

## 1. PrismMathFallback（内置数学兜底字体）

- **文件**：`crates/prism-text/font_data/PrismMathFallback.ttf`
- **来源**：Noto Sans Math（Google / Monotype），从
  `/usr/share/fonts/truetype/noto/NotoSansMath-Regular.ttf` 取子集。
- **许可**：**SIL Open Font License 1.1**（OFL 1.1）。
- **修改**：用 fontTools 取数学符号区 + 希腊 + 常用运算符 + 拉丁斜体段子集
  （约 56 KB / 264 字形）；family / full / postscript name 改为 PrismMathFallback；
  **版权与许可 name 字段（0/13/14）逐字保留**。
- **构建脚本**：`tools/build_math_fallback.py`（可复现，产物入库）。
- **许可全文**：见 `crates/prism-text/font_data/LICENSE`（随 Noto Sans SC 一并分发的
  OFL 1.1 全文，适用于本项目所有 OFL 字体资产）。

## 2. PrismSansSC Regular / Bold（内置正文字体，V3.2 及以前）

- **文件**：`crates/prism-text/font_data/PrismSansSC-{Regular,Bold}.ttf`
- **来源**：Noto Sans SC（Google / Adobe），SIL OFL 1.1。
- 详见 `crates/prism-text/font_data/README.md` 与 `MODIFICATIONS.md`。

## 3. PrismMath（可选，用户自行导入，**项目不分发**）

- **来源**：Latin Modern Math（GUST Font Team），由用户脚本
  `tools/setup_math_font.sh` 从 CTAN 拉取。
- **许可**：**GUST Font License / LPPL 1.3c**。
- **合规**：该许可与 OFL **不兼容**，故其字体二进制（原 OTF 或 cu2qu 转换后的
  TTF，**含任何子集**）**绝不进入本仓库**。脚本内只有下载 URL 与转换逻辑。
- 用途：装了它才有小写希腊斜体与 Σ/∫/∏ 的 display 变体（MATH 表）。
- 卸载：删除 `.prism/fonts/PrismMath.ttf` 即自动降级内置兜底。

## 合规自检

- 仓库内不得出现任何 LPPL / GUST 字体二进制：`git ls-files | grep -iE 'latinmodern|lm-math'`
  应为空；`.prism/` 已在 `.gitignore` 排除。
- 内置字体仅 OFL：`PrismMathFallback.ttf` 的 name 表 13 含 "SIL Open Font License"。
