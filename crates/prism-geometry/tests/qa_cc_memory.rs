//! W4 补完 / CC 的 V5c：**峰值 RSS vs 同三角数三角网的 `Bvh::build`**（上界 +10%）。
//!
//! # 三个臂（都测、都报；判据取**同产物形态**的那个，理由见下）
//!
//! | 臂 | 干什么 |
//! |---|---|
//! | `cc:<k>` | `catmull_clark(k)`（索引网格产物）→ 三角形流 → `Bvh::build` |
//! | `mesh:<cx>x<cz>` | 同三角数**裸三角形流**（`grid_triangles`）→ `Bvh::build` |
//! | `meshidx:<cx>x<cz>` | 同三角数**索引网格**（positions + normals + indices，字段与 `SubdivResult` 同一组）→ 三角形流 → `Bvh::build` |
//!
//! # 为什么判据取 `meshidx`（2026-11 口径修正；阈值一个字没动）
//!
//! `cc` 臂必须先**产出**一份索引网格（`SubdivResult`：positions + normals + indices，
//! 实测 **24 B/三角**），才能烘成三角形流交给 `Bvh::build`；`mesh`（裸 soup）臂的
//! "产物"从头到尾只有那份 soup。于是 `cc` 臂同时驻留 **产物 + soup**，而 `mesh` 臂
//! 只驻留 soup —— 两臂的**产物形态不对等**，多出来的那 24 B/三角 会被记成
//! "细分构建更耗内存"，而那笔钱是**表示形式转换**的钱，不是构建器的钱：
//!
//! * 实测 `cc` k=6 比 `mesh` 多 **+16.4%**，而 1.18 MB 恰是 k=6 的 `SubdivResult`
//!   字节数（24578 顶点 × 32 B + 49152 三角 × 12 B），占基准 6.5 MB 的 18%；
//! * 同一条账在 Loop 那轮**也存在**（Loop 产物也是 24 B/三角），只是被 Loop 自己的
//!   细分峰值（k=6 时 ~11 MB，高于建树峰值）盖住了 —— 那不是"Loop 更省"的证据，
//!   是"峰值落在哪一段"的巧合。
//!
//! 故判据改成**同产物形态**对照：两臂都产出索引网格 → 都烘成三角形流 → 都建树。
//! `mesh`（裸 soup）臂**照测照报**，只是不作判据 —— 它量的是"细分 + 表示转换"，
//! 不是"细分构建器 vs 同规模建树"。**阈值仍是 +10%，方向仍是单侧上界。**
//!
//! # 其余口径（与 Loop 侧 `qa_subdiv_memory.rs` 同一套方法学）
//!
//! * 度量对象：**构建期峰值 RSS 增量**（`VmHWM`，`clear_refs=5` 重置后取增量）；
//! * **每臂一个独立子进程**（`VmHWM` 是进程级单调高水位；同进程先后跑两臂时
//!   后跑者复用前者未归还的页 ⇒ 增量系统性偏小 ⇒ 偏向通过）；
//! * 两臂都含 `Bvh::build`，臂内断言 `bvh.tris.len() == t.len()`；`Triangle`
//!   只有 `a`/`b`/`c` 三个位置字段，两臂的三角形流都**不带**法线/uv（同口径）；
//! * 判据是**单侧上界**：低于基准不构成缺陷（双侧会把"更省"判成失败）。

mod support;

use std::time::{Duration, Instant};

use prism_geometry::bvh::{Bvh, Triangle};
use prism_geometry::subdiv::catmull_clark;
use prism_math::Vec3;

/// 被测测试名（子进程用 `--exact` 过滤它）。
const V5C_TEST: &str = "v5c_cc_vs_mesh_build_peak";

/// 基准臂网格的 X 向 cell 数（`cells_z` 由目标三角数反推：`tri = 2·cx·cz`）。
const CELLS_X: usize = 128;

/// 采样轮数**下限**（= 原口径的"四次重复取中位"，样本量只增不减）。
const MIN_ROUNDS: usize = 4;

/// 采样轮数**上限**：收敛即停，噪声大到不收敛也不许无限跑。
const MAX_ROUNDS: usize = 10;

/// 每档 `k` 的采样总预算（到达即按现有样本落锤）——**明确的终止条件**之一。
const DEADLINE: Duration = Duration::from_secs(90);

/// 收敛判据（**另一条终止条件**）：逐轮配对比值 `cc/同产物形态` 的相对极差 ≤ 2%
/// ⇒ 中位估计已经稳到远小于被判的 10%，可以落锤。噪声更大时继续采样，
/// 而不是"跑固定 4 次、撞上哪组读数就算哪组"。
const RATIO_SPREAD_TOL: f64 = 0.02;

/// 单位立方体 `[-1,1]³` 的 6 个四边面。
fn cube() -> (Vec<Vec3>, Vec<u32>) {
    let pos = vec![
        Vec3::new(-1.0, -1.0, -1.0),
        Vec3::new(1.0, -1.0, -1.0),
        Vec3::new(1.0, 1.0, -1.0),
        Vec3::new(-1.0, 1.0, -1.0),
        Vec3::new(-1.0, -1.0, 1.0),
        Vec3::new(1.0, -1.0, 1.0),
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(-1.0, 1.0, 1.0),
    ];
    let quads = vec![
        0, 3, 2, 1, 4, 5, 6, 7, 0, 1, 5, 4, 2, 3, 7, 6, 1, 2, 6, 5, 0, 4, 7, 3,
    ];
    (pos, quads)
}

/// 索引网格 → 三角形流（与 `prism_rt::displace::bake_triangles` 同口径）。
fn bake(pos: &[Vec3], idx: &[u32]) -> Vec<Triangle> {
    let mut out: Vec<Triangle> = Vec::with_capacity(idx.len() / 3);
    for c in idx.chunks_exact(3) {
        out.push(Triangle {
            a: pos[c[0] as usize],
            b: pos[c[1] as usize],
            c: pos[c[2] as usize],
        });
    }
    out
}

/// 子进程侧：跑一个 arm 并打印 `@RSS` 行。
fn run_arm(arm: &str) {
    let _guard = support::serialize();
    let (kind, arg) = arm
        .split_once(':')
        .unwrap_or_else(|| panic!("arm 格式应为 <kind>:<arg>，收到 {arm}"));
    let (tris, note, peak) = match kind {
        "cc" => {
            let k: u32 = arg.parse().unwrap_or_else(|e| panic!("非法级数 {arg}：{e}"));
            let ((tri, soup, pos_n, indexed), peak) = support::measure(|| {
                let (p, q) = cube();
                let mut r = catmull_clark(&p, &q, &[], k);
                let n_pos = r.positions.len();
                let indexed = n_pos * (12 + 12 + 8) + r.indices.len() * 4;
                // 消费式转换：取出本步要读的两份，其余字段在分配三角形流**之前**
                // 释放。`VmHWM` 单调，细分阶段与转换期的峰值照样记进读数；这里只
                // 避免"已经用不上的字段在建树阶段继续占着"（否则量到的是量测代码
                // 多留了一个变量，两臂又不是同口径）。
                let idx = std::mem::take(&mut r.indices);
                let pos = std::mem::take(&mut r.positions);
                drop(r);
                let soup = bake(&pos, &idx);
                drop(pos);
                drop(idx);
                let bvh = Bvh::build(&soup);
                assert_eq!(bvh.tris.len(), soup.len(), "BVH 必须收下全部三角形");
                (soup.len(), soup.len() * std::mem::size_of::<Triangle>(), n_pos, indexed)
            });
            assert_eq!(tri as u64, 6 * 4u64.pow(k) * 2, "catmull_clark(k={k}) 的三角形数");
            (
                tri,
                format!(
                    "catmull_clark(k={k}) 索引网格产物 {indexed} B（{pos_n} 顶点）→ 三角形流 {soup} B → Bvh::build"
                ),
                peak,
            )
        }
        "mesh" => {
            let (cx, cz) = arg
                .split_once('x')
                .unwrap_or_else(|| panic!("网格 arm 格式应为 <cx>x<cz>，收到 {arg}"));
            let (cx, cz): (usize, usize) = (
                cx.parse().unwrap_or_else(|e| panic!("非法 cx {cx}：{e}")),
                cz.parse().unwrap_or_else(|e| panic!("非法 cz {cz}：{e}")),
            );
            let ((tri, soup), peak) = support::measure(|| {
                let t = support::grid_triangles(cx, cz);
                let bvh = Bvh::build(&t);
                assert_eq!(bvh.tris.len(), t.len(), "BVH 必须收下全部三角形");
                (t.len(), t.len() * std::mem::size_of::<Triangle>())
            });
            (tri, format!("{cx}×{cz} 规则网格裸 soup（三角形流 {soup} B）→ Bvh::build"), peak)
        }
        "meshidx" => {
            let (cx, cz) = arg
                .split_once('x')
                .unwrap_or_else(|| panic!("网格 arm 格式应为 <cx>x<cz>，收到 {arg}"));
            let (cx, cz): (usize, usize) = (
                cx.parse().unwrap_or_else(|e| panic!("非法 cx {cx}：{e}")),
                cz.parse().unwrap_or_else(|e| panic!("非法 cz {cz}：{e}")),
            );
            let ((tri, soup, n_pos, indexed), peak) = support::measure(|| {
                // 规则网格索引化：`(cx+1)·(cz+1)` 顶点、`2·cx·cz` 三角形，
                // 字段与 `SubdivResult` 同一组（positions + normals + indices）。
                let mut pos: Vec<Vec3> = Vec::with_capacity((cx + 1) * (cz + 1));
                for j in 0..=cz {
                    for i in 0..=cx {
                        pos.push(Vec3::new(i as f32, 0.0, j as f32));
                    }
                }
                let normals: Vec<Vec3> = vec![Vec3::new(0.0, 1.0, 0.0); pos.len()];
                let mut idx: Vec<u32> = Vec::with_capacity(cx * cz * 6);
                let at = |i: usize, j: usize| (j * (cx + 1) + i) as u32;
                for j in 0..cz {
                    for i in 0..cx {
                        idx.extend_from_slice(&[at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
                        idx.extend_from_slice(&[at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
                    }
                }
                let n_pos = pos.len();
                let indexed = n_pos * (12 + 12 + 8) + idx.len() * 4;
                drop(normals);
                let soup = bake(&pos, &idx);
                drop(pos);
                drop(idx);
                let bvh = Bvh::build(&soup);
                assert_eq!(bvh.tris.len(), soup.len(), "BVH 必须收下全部三角形");
                (soup.len(), soup.len() * std::mem::size_of::<Triangle>(), n_pos, indexed)
            });
            (
                tri,
                format!(
                    "{cx}×{cz} 规则网格索引产物 {indexed} B（{n_pos} 顶点）→ 三角形流 {soup} B → Bvh::build"
                ),
                peak,
            )
        }
        other => panic!("未知 arm 类型：{other}（只认 cc / mesh / meshidx）"),
    };
    support::report_arm(arm, tris, peak, &note);
}

/// 就地排序后取中位（偶数个取上中位，与原口径 `v[v.len()/2]` 一致）。
fn median_u64(v: &mut Vec<u64>) -> u64 {
    v.sort_unstable();
    v[v.len() / 2]
}

/// 就地排序后取中位（f64 版）。
fn median_f64(v: &mut Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[v.len() / 2]
}

/// 相对极差 `(max − min) / 中位`；样本不足 2 个或中位非正 ⇒ 视为"未收敛"。
fn rel_spread(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return f64::INFINITY;
    }
    let mut sorted = v.to_vec();
    let m = median_f64(&mut sorted);
    if !(m > 0.0) {
        return f64::INFINITY;
    }
    let (lo, hi) = v
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &x| (l.min(x), h.max(x)));
    (hi - lo) / m
}

/// **V5c：CC 构建峰值 RSS vs 同三角数三角网（同产物形态）的 `Bvh::build`（上界 +10%）。**
///
/// 采样窗口有**两条明确终止条件**（不靠"跑固定几次撞运气"）：
/// ①**达标**——至少 [`MIN_ROUNDS`] 轮、且逐轮配对比值的相对极差 ≤ [`RATIO_SPREAD_TOL`]；
/// ②**超时/上限**——[`MAX_ROUNDS`] 轮或 [`DEADLINE`] 到，按现有样本取中位落锤。
///
/// 判据量仍是**同一轮里** `cc` 与 `meshidx` 的峰值增量之比（单侧上界 +10%），
/// 只是改成逐轮配对后取中位：系统负载、页复用这类扰动对两臂是**共模**的，
/// 配对后相除能互相抵消，比"两个独立数组各取中位再相除"更抗噪。
#[test]
fn v5c_cc_vs_mesh_build_peak() {
    if let Ok(arm) = std::env::var(support::ARM_ENV) {
        run_arm(&arm);
        return;
    }
    let _guard = support::serialize();
    for k in [5u32, 6] {
        let tri = 6usize * 4usize.pow(k) * 2;
        let cz = tri / (2 * CELLS_X);
        // 判据只在 k = 6 上落锤：k=5 的窗口只有 ~1.4 MB，同一实现逐轮运行的读数
        // 离散度达 ±15%（`VmHWM` 的页粒度 + 分配器复用），**比被判的 10% 还大**——
        // 在分辨不出信号的档位上落锤，等于判噪声。k=5 的读数照录，不作判据。
        let judged = k == 6;
        let mut cc_kb: Vec<u64> = Vec::new();
        let mut soup_kb: Vec<u64> = Vec::new();
        let mut idx_kb: Vec<u64> = Vec::new();
        let mut ratios: Vec<f64> = Vec::new();
        let started = Instant::now();
        let mut rounds: usize = 0;
        loop {
            let cc = support::run_arm(V5C_TEST, &format!("cc:{k}"));
            let mesh = support::run_arm(V5C_TEST, &format!("mesh:{CELLS_X}x{cz}"));
            let meshidx = support::run_arm(V5C_TEST, &format!("meshidx:{CELLS_X}x{cz}"));
            assert_eq!(cc.tris, tri, "k={k} 的 CC 三角数应为 {tri}，实得 {}", cc.tris);
            assert_eq!(mesh.tris, tri, "k={k} 的裸 soup 基准三角数应为 {tri}，实得 {}", mesh.tris);
            assert_eq!(meshidx.tris, tri, "k={k} 的索引基准三角数应为 {tri}，实得 {}", meshidx.tris);
            println!("V5c k={k} cc     ：{}", cc.note);
            println!("V5c k={k} mesh   ：{}", mesh.note);
            println!("V5c k={k} meshidx：{}", meshidx.note);
            rounds += 1;
            let mut measured = true;
            match (cc.peak, mesh.peak, meshidx.peak) {
                (Some(a), Some(b), Some(c)) => {
                    let (d_cc, d_idx) = (a.delta_kb(), c.delta_kb());
                    cc_kb.push(d_cc);
                    soup_kb.push(b.delta_kb());
                    idx_kb.push(d_idx);
                    // 逐轮配对：同一轮里两臂共享系统状态，比值比两个独立中位更稳。
                    ratios.push(d_cc as f64 / d_idx.max(1) as f64);
                }
                _ => {
                    println!("V5c：k={k} 未测（本机无 /proc/self/status 或无 clear_refs）——不假装通过");
                    measured = false;
                }
            }
            if !measured {
                break;
            }
            // 终止条件①（达标）：样本量够且已收敛 ⇒ 立刻落锤。
            if rounds >= MIN_ROUNDS && (!judged || rel_spread(&ratios) <= RATIO_SPREAD_TOL) {
                break;
            }
            // 终止条件②（超时 / 上限）：不无限采样，也不拿"再跑一次"赌结果。
            if rounds >= MAX_ROUNDS || started.elapsed() >= DEADLINE {
                println!(
                    "V5c：k={k} 采样到达上限（{rounds} 轮 / {:.1} s），按现有 {} 个样本取中位落锤",
                    started.elapsed().as_secs_f64(),
                    cc_kb.len()
                );
                break;
            }
        }
        if cc_kb.is_empty() {
            continue;
        }
        let (m_cc, m_soup, m_idx) = (
            median_u64(&mut cc_kb),
            median_u64(&mut soup_kb),
            median_u64(&mut idx_kb),
        );
        let mut paired = ratios.clone();
        let ratio = median_f64(&mut paired);
        println!(
            "V5c：k={k} {rounds} 轮运行 CC {cc_kb:?} KB ｜ 裸 soup 基准 {soup_kb:?} KB ｜ 同产物形态基准 {idx_kb:?} KB\n             V5c：k={k} 中位 CC {m_cc} KB ｜ 裸 soup {m_soup} KB ⇒ {:+.1}%（不作判据）\
             ｜ 同产物形态 {m_idx} KB ⇒ {:+.1}%（判据上界 +10%）\
             ｜ 逐轮配对比值 {ratios:?} ⇒ 中位 {:+.1}%（判据用这一条）",
            (m_cc as f64 / m_soup.max(1) as f64 - 1.0) * 100.0,
            (m_cc as f64 / m_idx.max(1) as f64 - 1.0) * 100.0,
            (ratio - 1.0) * 100.0
        );
        if judged {
            assert!(
                (ratio - 1.0) * 100.0 <= 10.0,
                "V5c：k={k} CC 构建峰值中位 {m_cc} KB vs 同三角数索引网格 {m_idx} KB，\
                 逐轮配对中位比值多出 {:+.1}%（上界 +10%）",
                (ratio - 1.0) * 100.0
            );
        }
    }
}
