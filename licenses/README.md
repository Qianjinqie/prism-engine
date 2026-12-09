# 第三方资产许可原文（licenses/）

## 为什么有这个文件夹

Prism Engine 的**引擎代码 100% 自研**：零第三方 crate、零 `build.rs`、零外部 C/C++ 库链接。
但随引擎一起分发的**数据资产**（字形、数学表）中，少数来自外部、带明确许可证。
本目录集中存放这些外部资产的**许可原文**，方便查阅与再分发时履行义务。

> **代码依赖 ≠ 数据资产**：前者为「无」，后者允许取自明确许可来源，但须「来源 / 许可 / 合规动作」三者齐备。

## 许可清单

| 许可 | 原文位置 | 对应内容 | 随分发包 |
|---|---|---|:---:|
| **Apache License 2.0**（项目自身） | 仓库根 `LICENSE` | Prism Engine 全部自研代码 | ✅ |
| **SIL Open Font License 1.1** | `licenses/OFL-1.1.txt` | 内置字形子集 | ✅ |
| **BSD 3-Clause** | `licenses/BSD-3-Clause.txt` | Sobol 方向数表（维度 2–64） | ✅ |

**项目自身以 Apache License 2.0 发布**（见仓库根 `LICENSE`）。Apache 2.0 **不适用于**上述字体文件——
字体以 OFL 1.1 分发；Sobol 表保留 BSD 3-Clause 的版权声明义务。

## 与分发包的关系

从 GitHub Releases 下载的 `prism-engine-v*.txt` 单文件分发包内已包含上述许可原文。
本目录是**分发仓库侧的集中副本**，内容与分发包一致，便于直接查阅，不改变任何分发行为。

## 来源锚点

- Apache License 2.0：`https://www.apache.org/licenses/LICENSE-2.0`
- OFL 1.1：`https://scripts.sil.org/OFL`
- BSD 3-Clause（Joe–Kuo 表）：`https://web.maths.unsw.edu.au/~fkuo/sobol/licence`
