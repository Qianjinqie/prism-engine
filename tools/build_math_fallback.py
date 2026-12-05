#!/usr/bin/env python3
"""构建期脚本：从 OFL 授权的 Noto Sans Math 生成内置数学兜底字体。

本脚本只在**构建期/维护期**运行，产物 `PrismMathFallback.ttf` 提交入库。
运行时 Rust 侧零第三方依赖、fontTools 不参与构建（与既有 PrismSansSC 资产同口径）。

来源与许可
----------
* 输入：/usr/share/fonts/truetype/noto/NotoSansMath-Regular.ttf
  （Google / Monotype，SIL Open Font License 1.1）。
* 输出：crates/prism-text/font_data/PrismMathFallback.ttf
  * name 表 1/4/6 改为 PrismMathFallback；
  * name 表 0/13/14（版权 / 许可全文 / 许可 URL）**逐字保留**；
  * 不引入任何 LPPL / GUST 字体内容。

用法：python3 tools/build_math_fallback.py
"""

from __future__ import annotations

import io
import pathlib
import sys

from fontTools import subset
from fontTools.ttLib import TTFont

SOURCE = pathlib.Path("/usr/share/fonts/truetype/noto/NotoSansMath-Regular.ttf")
TARGET = pathlib.Path(__file__).resolve().parents[1] / "crates" / "prism-text" / "font_data" / "PrismMathFallback.ttf"

# 33 个关键数学符号（BigOp / 关系 / 集合 / 逻辑 / 箭头 / 希腊大小写）。
KEY_SYMBOLS = set(
    map(
        ord,
        list("Σ∏∫∑∞√≈≤≥≠→←∈∉∪∩∂∇±∓×÷⋅·∀∃¬∧∨≅≡∼≪≫⇒⇔")
        + list("ζηαβγδεθλμπσφψωΓΔΘΛΞΠΣΦΨΩ"),
    )
)

# 基本拉丁：变量名（正体码位），数字恒正体；斜体由 U+1D4xx 段承载。
LATIN = (
    set(range(0x30, 0x3A))  # 0-9
    | set(range(0x41, 0x5B))  # A-Z
    | set(range(0x61, 0x7B))  # a-z
    | {
        0x20, 0x2B, 0x2D, 0x3D, 0x2A, 0x2F,
        0x28, 0x29, 0x5B, 0x5D, 0x7B, 0x7D,
        0x2C, 0x2E, 0x3B, 0x3A, 0x7C,
    }
)

# 数学字母斜体段：斜体大写 A-Z（U+1D434–1D44D）+ 斜体小写 a-z（U+1D44E–1D467）。
# 注意：U+1D400–1D41A 是 **bold** 大写，不是 italic；真正 italic 在 1D434 起。
# LaTeX 规则：变量斜、数字正、函数名正、小写希腊斜、大写希腊正。
ITALIC = set(range(0x1D434, 0x1D44E)) | set(range(0x1D44E, 0x1D468))

# 常用数学运算符（U+2200 区精选，覆盖分式/极限/集合/微积分常见写法）。
OPERATORS = {
    0x2200, 0x2201, 0x2203, 0x2204, 0x2206, 0x2207, 0x2209, 0x220B,
    0x2212, 0x2213, 0x2215, 0x2216, 0x2217, 0x2218, 0x2219, 0x221A,
    0x221D, 0x221E, 0x2220, 0x2221, 0x2225, 0x2226, 0x2227, 0x2228,
    0x2229, 0x222A, 0x222B, 0x222C, 0x222D, 0x222E, 0x222F, 0x2230,
    0x2234, 0x2235, 0x2236, 0x2237, 0x223C, 0x2243, 0x2245, 0x2248,
    0x2249, 0x224A, 0x224C, 0x2260, 0x2261, 0x2264, 0x2265, 0x226A,
    0x226B, 0x226E, 0x226F, 0x2270, 0x2271, 0x2282, 0x2283, 0x2284,
    0x2285, 0x2286, 0x2287, 0x22C5, 0x22C6, 0x22EE, 0x22EF,
}

CODEPOINTS = KEY_SYMBOLS | LATIN | ITALIC | OPERATORS


def main() -> int:
    if not SOURCE.exists():
        print(f"ERROR: 来源字体不存在：{SOURCE}", file=sys.stderr)
        print("请安装 fonts-noto（Debian/Ubuntu）或自行提供 OFL 版 Noto Sans Math。", file=sys.stderr)
        return 1

    font = TTFont(str(SOURCE))
    options = subset.Options()
    options.name_IDs = [0, 1, 3, 4, 5, 6, 13, 14]  # 0/13/14 保留 OFL 版权与许可
    options.name_legacy = True
    options.name_languages = ["*"]
    options.notdef_glyph = True
    options.layout_features = "*"
    options.drop_tables = ["DSIG"]

    sub = subset.Subsetter(options=options)
    sub.populate(unicodes=CODEPOINTS)
    sub.subset(font)

    # 只改 family/full/postscript 名；版权/许可字段保持 Noto 原文（合规要求）。
    font["name"].setName("PrismMathFallback", 1, 3, 1, 0x409)
    font["name"].setName("PrismMathFallback Regular", 4, 3, 1, 0x409)
    font["name"].setName("PrismMathFallback", 6, 3, 1, 0x409)

    output = io.BytesIO()
    font.save(output)
    data = output.getvalue()
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    TARGET.write_bytes(data)

    check = TTFont(str(TARGET))
    cmap = check.getBestCmap()
    required = "Σ∏∫∑∞√≈≤≥≠→∈∂ζηαΓΔ"
    missing = [ch for ch in required if ord(ch) not in cmap]
    if missing:
        print(f"ERROR: 子集缺少关键符号：{missing}", file=sys.stderr)
        return 1
    italic_hits = sum(1 for cp in range(0x1D400, 0x1D800) if cp in cmap)
    print(f"OK: {TARGET} ({len(data)} B, {len(check.getGlyphOrder())} glyphs, "
          f"cmap={len(cmap)}, italic={italic_hits})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
