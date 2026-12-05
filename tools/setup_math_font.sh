#!/usr/bin/env bash
# ============================================================================
# Prism 引擎 · 数学字体用户导入脚本（V3.3）
#
# 作用：从 CTAN 拉 Latin Modern Math（LPPL 1.3c，GUST Font License），把 CFF
# 轮廓的 OTF 转成 TrueType glyf（本项目 ttf.rs 只吃 glyf），改名 PrismMath，
# 落到两级字体目录之一。**脚本内只有 URL 与转换逻辑，绝无字体二进制**——
# LM Math 按许可不得随项目分发，由用户自行获取。
#
# 用法：
#   bash tools/setup_math_font.sh            # 默认装到项目级 .prism/fonts/
#   bash tools/setup_math_font.sh --user     # 装到用户级 ~/.prism/fonts/
#
# 前置依赖（仅构建期 / 用户机器，非运行时）：
#   python3 -m pip install fonttools cu2qu
#
# 装完立即生效：渲染每次启动都重新扫描两级目录，替换文件即可，无需重编译。
# 优先级：项目级 .prism/fonts/ > 用户级 ~/.prism/fonts/ > 内置 PrismMathFallback > 手绘残余。
# ============================================================================
set -euo pipefail

# ---- 可配置项 ---------------------------------------------------------------
CTAN_URL="https://mirrors.ctan.org/fonts/lm/fonts/opentype/public/lm-math/lm-math.zip"
# 上游 OTF 在 zip 内的路径（Latin Modern Math，CFF 轮廓）。
OTF_IN_ARCHIVE="opentype/latinmodern-math.otf"
FONT_NAME="PrismMath"
# cu2qu 最大允许误差（font units）；1.0 已实测零宽高比漂移。
CU2QU_MAX_ERR="1.0"

# ---- 目标目录 ---------------------------------------------------------------
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
if [[ "${1:-}" == "--user" ]]; then
    DEST_DIR="${HOME}/.prism/fonts"
else
    DEST_DIR="${PROJECT_ROOT}/.prism/fonts"
fi
mkdir -p "${DEST_DIR}"

# ---- 临时目录 ---------------------------------------------------------------
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

echo "[1/4] 下载 lm-math.zip …"
curl -fSL --retry 3 -o "${TMP_DIR}/lm-math.zip" "${CTAN_URL}"

echo "[2/4] 解出 Latin Modern Math OTF …"
unzip -q -o "${TMP_DIR}/lm-math.zip" -d "${TMP_DIR}/lm"
SRC_OTF="${TMP_DIR}/lm/${OTF_IN_ARCHIVE}"
if [[ ! -f "${SRC_OTF}" ]]; then
    # 部分 CTAN 镜像目录层级不同，退而求其次按文件名查找。
    SRC_OTF="$(find "${TMP_DIR}/lm" -name 'latinmodern-math.otf' -print -quit)"
fi
if [[ -z "${SRC_OTF}" || ! -f "${SRC_OTF}" ]]; then
    echo "错误：zip 内未找到 latinmodern-math.otf" >&2
    exit 1
fi

echo "[3/4] CFF → TrueType glyf 转换 + 改名（保留版权/许可 name 字段）…"
DEST_TTF="${DEST_DIR}/${FONT_NAME}.ttf"
python3 - "${SRC_OTF}" "${DEST_TTF}" "${CU2QU_MAX_ERR}" <<'PY'
import sys
from fontTools.ttLib import TTFont, newTable
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.ttGlyphPen import TTGlyphPen

src, dst, max_err = sys.argv[1], sys.argv[2], float(sys.argv[3])
font = TTFont(src)

# CFF → glyf：逐字形用 Cu2Qu 转二次曲线（reverse_direction=True 保证绕向正确）。
glyph_order = font.getGlyphOrder()
glyph_set = font.getGlyphSet()
font["loca"] = newTable("loca")
font["glyf"] = glyf = newTable("glyf")
glyf.glyphOrder = glyph_order
glyphs = {}
for name in glyph_order:
    pen = TTGlyphPen(glyph_set)
    glyph_set[name].draw(Cu2QuPen(pen, max_err, reverse_direction=True))
    glyphs[name] = pen.glyph()
glyf.glyphs = glyphs
del font["CFF "]
glyf.compile(font)

# maxp 改为 TrueType v1.0。
maxp = newTable("maxp")
maxp.tableVersion = 0x00010000
maxp.maxZones = 1
maxp.maxTwilightPoints = 0
maxp.maxStorage = 0
maxp.maxFunctionDefs = 0
maxp.maxInstructionDefs = 0
maxp.maxStackElements = 0
maxp.maxSizeOfInstructions = 0
maxp.maxComponentElements = max(
    (len(g.components) if hasattr(g, "components") else 0) for g in glyphs.values()
)
font["maxp"] = maxp
maxp.compile(font)

post = font["post"]
post.formatType = 3.0
post.extraNames = []
post.mapping = {}
post.glyphOrder = glyph_order
post.compile(font)
font.sfntVersion = "\000\001\000\000"

# 只改 family/full/postscript 名；版权/许可 name 字段（0/13/14）逐字保留
# —— LPPL/GUST 合规要求：不得抹除上游版权声明。
font["name"].setName("PrismMath", 1, 3, 1, 0x409)
font["name"].setName("PrismMath Regular", 4, 3, 1, 0x409)
font["name"].setName("PrismMath", 6, 3, 1, 0x409)

font.save(dst)
print(f"    → {dst}")
PY

echo "[4/4] 验证 …"
python3 - "${DEST_TTF}" <<'PY'
import sys
from fontTools.ttLib import TTFont
f = TTFont(sys.argv[1])
cmap = f.getBestCmap()
keys = "Σ∏∫ζη∞√≈≤≥"
missing = [c for c in keys if ord(c) not in cmap]
assert not missing, f"关键符号缺失：{missing}"
assert "MATH" in f, "MATH 表缺失（大算子 display 变体依赖它）"
print(f"    OK: {len(f.getGlyphOrder())} glyphs, MATH 表在, 关键符号齐全")
PY

echo "完成：${DEST_TTF}"
echo "现在重新运行任意 prism 渲染即可用上 PrismMath（变量斜体 + 大算子 display 变体）。"

# ---- 更新 / 卸载说明 --------------------------------------------------------
# 更新：直接重跑本脚本覆盖同名文件即可（渲染每次重新扫描，即时生效）。
# 卸载：删除 ${DEST_DIR}/${FONT_NAME}.ttf；引擎自动降级到内置 PrismMathFallback，
#       不会 panic、不出 tofu。若要连内置一起移除（仅用于反证测试），删除
#       crates/prism-text/font_data/PrismMathFallback.ttf 并重新编译——相关
#       字体系统断言会变红，这是设计上的负向自证。
