//! W4/W5 内存判据共用的量测工具：**峰值 RSS** + **子进程隔离** + **同规模网格基准臂**。
//!
//! # 为什么每个 arm 要一个独立子进程
//!
//! `VmHWM`（peak resident set size）是**进程级**的单调高水位，而 `cargo test` 在同一个
//! 进程里并行跑同一二进制的所有测试。两个后果都会让"对比"失真：
//!
//! 1. **并行污染**：A 测试的峰值会算进 B 测试的读数（哪怕 B 一个字节没多分配）。
//! 2. **释放不还页**：glibc 在 `free` 之后通常不把页还给内核。同一进程里先后跑两个
//!    arm 时，后跑的那个会复用前者留下的页 ⇒ 它的"增量"**系统性偏小**。
//!
//! 这两条都偏向"通过"——正是最坏的一种偏差。故同口径比较一律：**每个 arm 一个全新
//! 子进程**（同一个可执行文件 ⇒ 同一套分配器、同一份启动基线），父进程只读回数字并比较。
//!
//! # 量测窗口（`measure`）
//!
//! 1. 读 `VmRSS` 作起点；
//! 2. 写 `/proc/self/clear_refs = 5`（Linux ≥ 4.0）把 `VmHWM` 重置到**当前** RSS——
//!    子进程本来就接近冷启动，这一步是防止测试框架的前置分配把基线抬高；
//! 3. 跑被测代码；
//! 4. 读 `VmHWM` 作峰值、`VmRSS` 作收尾驻留。
//!
//! **增量 = `peak_kb − start_kb`**。`VmHWM` 单调，故窗口内的"分配→释放→再分配"
//! 交替不影响读到真实峰值；被测对象在窗口末尾被 drop 掉也不影响（高水位不会被回收拉低）。
//! 这正是"构建期瞬态"要度量的东西。
//!
//! 非 Linux ⇒ 所有读数返回 `None`，调用方必须打印"未测"并**跳过**断言（不假装通过）。

//! # 解析口径（为什么不能假设 `@RSS` 行在行首）
//!
//! 子进程是同一个测试二进制加 `--exact <name> --nocapture` 跑的，于是**子进程的 stdout
//! 是 libtest 与测试体共用的**。libtest 有两种输出形态：
//!
//! * 并行路径：先把测试跑完，最后才打印 `test <name> ... ok` ⇒ `@RSS` 独占一行；
//! * **顺序路径**（`--test-threads=1`、`RUST_TEST_THREADS=1`、或 `available_parallelism()` 为 1
//!   的机器/容器）：先打印 `test <name> ... `（**不带换行**）再跑测试，测试体的 `println!`
//!   会接在这半行后面 ⇒ 实际落地的是
//!   `test v5c_... ... @RSS arm=cc:5 tris=...`。
//!
//! 所以「`line.starts_with("@RSS ")` + 找不到就 panic」是**环境相关的偶发失败**：
//! 记录明明完整、却被判成"没打印"。解析必须按"行内找标记 + 整行按字段严格校验"来做，
//! 只接受**字段齐全、数值合法、且 `arm=` 与本次请求一致**的记录，残缺/粘连/他臂一律作废
//! 并重试（见 [`run_arm`]）。这样两种输出形态都能读，坏记录也不会被当成好数据。

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use prism_geometry::bvh::Triangle;
use prism_math::Vec3;

/// 子进程侧读取的 arm 名（父进程通过它指定"这一趟只跑哪个 arm"）。
pub const ARM_ENV: &str = "PRISM_QA_RSS_ARM";

/// 子进程单次等待上限：正常一轮不到 2 s，超时即 `kill`（不无限等，也不靠 sleep 撞运气）。
pub const CHILD_TIMEOUT: Duration = Duration::from_secs(120);

/// 子进程拉起 + 解析的尝试次数。只吸收**瞬时**故障（进程被负载挤掉、输出没取全）；
/// 确定性故障（臂内断言失败）会在每次尝试里重现，最后一次照样把完整输出打出来。
pub const CHILD_ATTEMPTS: usize = 3;

/// 同一二进制内的内存敏感测试**串行化**（子进程隔离之外的第二道保险：
/// 父进程里的其它测试不该在别人量测时分配大块内存）。
static RSS_LOCK: Mutex<()> = Mutex::new(());

/// 取串行锁；毒化（前一个测试 panic）时照常继续，因为这里保护的是**读数质量**而非数据。
pub fn serialize() -> MutexGuard<'static, ()> {
    RSS_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// 从 `/proc/self/status` 读一个 `kB` 字段（如 `VmRSS:` / `VmHWM:`）。
fn status_kb(field: &str) -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix(field) {
            // 形如 "VmHWM:\t  123456 kB"
            return rest.trim().trim_end_matches("kB").trim().parse::<u64>().ok();
        }
    }
    None
}

/// 当前驻留集（KB）；非 Linux ⇒ `None`。
pub fn rss_kb() -> Option<u64> {
    status_kb("VmRSS:")
}

/// 进程峰值驻留集（KB）；非 Linux ⇒ `None`。
pub fn peak_rss_kb() -> Option<u64> {
    status_kb("VmHWM:")
}

/// 把 `VmHWM` 重置到当前 RSS（`clear_refs = 5`，Linux ≥ 4.0）。
fn reset_peak() -> bool {
    std::fs::write("/proc/self/clear_refs", "5").is_ok()
}

/// 一次量测窗口的三点读数（KB）。
#[derive(Debug, Clone, Copy)]
pub struct Peak {
    /// 窗口起点（重置后的高水位基线）。
    pub start_kb: u64,
    /// 窗口内峰值（`VmHWM`）。
    pub peak_kb: u64,
    /// 收尾驻留（`VmRSS`）——只作参考，不参与判据。
    pub end_kb: u64,
    /// `clear_refs` 是否重置成功（失败时基线退化为进程原有高水位，读数偏保守）。
    pub reset_ok: bool,
}

impl Peak {
    /// 判据用的量：窗口内的峰值增量（KB）。
    pub fn delta_kb(&self) -> u64 {
        self.peak_kb.saturating_sub(self.start_kb)
    }
}

/// 在**当前进程**里量一段代码的峰值 RSS 增量。
///
/// 返回值是被测代码的返回值 + 量测结果（无 `/proc` ⇒ `None`）。
pub fn measure<T>(f: impl FnOnce() -> T) -> (T, Option<Peak>) {
    let start = rss_kb();
    let reset_ok = reset_peak();
    // 重置之后读 `VmHWM` 才是本窗口的基线；重置失败则退回起点 RSS（保守）。
    let base = peak_rss_kb().or(start);
    let value = f();
    let peak = match (base, peak_rss_kb(), rss_kb()) {
        (Some(b), Some(p), Some(e)) => {
            Some(Peak { start_kb: b, peak_kb: p.max(b), end_kb: e, reset_ok })
        }
        _ => None,
    };
    (value, peak)
}

/// 一个 arm 的量测结果（从子进程的 `@RSS` 行解析而来）。
#[derive(Debug, Clone)]
pub struct Arm {
    /// arm 名（`strand` / `mesh` / `subdiv:5` …）。
    pub arm: String,
    /// 该臂产出的三角形数（两臂必须相等，否则不是同规模）。
    pub tris: usize,
    /// 峰值量测；`None` ⇒ 本机量不了（必须打印"未测"）。
    pub peak: Option<Peak>,
    /// 人类可读的附加说明（产物字节、输入规模等）。
    pub note: String,
}

/// 子进程侧：打印一行可被 [`run_arm`] 解析的记录。
pub fn report_arm(arm: &str, tris: usize, peak: Option<Peak>, note: &str) {
    match peak {
        Some(p) => println!(
            "@RSS arm={arm} tris={tris} start_kb={} peak_kb={} end_kb={} reset_ok={} note={note}",
            p.start_kb,
            p.peak_kb,
            p.end_kb,
            u8::from(p.reset_ok)
        ),
        None => println!("@RSS arm={arm} tris={tris} unmeasured=1 note={note}"),
    }
}

/// 父进程侧：在**新进程**里只跑 `test_name` 这一个测试的指定 arm，读回 `@RSS` 行。
///
/// 子进程用 `--exact test_name --nocapture` 过滤（`--nocapture` 必需：否则 libtest
/// 会把 `@RSS` 行吞进捕获缓冲，父进程读不到）。
///
/// 三条硬约束，缺一条就会变成偶发失败：
///
/// 1. **等有上限**：等子进程退出有 [`CHILD_TIMEOUT`]，超时 `kill` 并带诊断失败；
/// 2. **输出取全**：stdout/stderr 各起一个读线程读到 EOF（不靠"退出后再读"的时序，
///    也不会被管道缓冲卡死），拿到的永远是完整字节流而非半行；
/// 3. **解析严格 + 重试**：只接受字段齐全、数值合法、`arm=` 与本次请求一致的记录；
///    拿不到就换一次新进程重试（[`CHILD_ATTEMPTS`] 次），而不是把坏数据当读数用。
pub fn run_arm(test_name: &str, arm: &str) -> Arm {
    let exe = std::env::current_exe().expect("取不到测试可执行文件路径");
    let mut last_err = String::new();
    for attempt in 1..=CHILD_ATTEMPTS {
        match try_run_arm(&exe, test_name, arm) {
            Ok(a) => return a,
            Err(e) => last_err = format!("第 {attempt}/{CHILD_ATTEMPTS} 次尝试失败：{e}"),
        }
        if attempt < CHILD_ATTEMPTS {
            // 退避极短：这里只让瞬时故障（负载抖动/pid 回收）过去，不做"多试几次碰运气"。
            std::thread::sleep(Duration::from_millis(50 * attempt as u64));
        }
    }
    panic!("子进程 arm={arm} 连续 {CHILD_ATTEMPTS} 次都没拿到可用的 @RSS 记录；{last_err}");
}

/// 一次尝试：拉起子进程 → 收全输出 → 校验退出码 → 严格解析。
fn try_run_arm(exe: &Path, test_name: &str, arm: &str) -> Result<Arm, String> {
    let cap = spawn_capture(exe, test_name, arm)?;
    if !cap.success {
        return Err(format!(
            "子进程 arm={arm} 退出码 {:?}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            cap.code, cap.stdout, cap.stderr
        ));
    }
    parse_arm(&cap.stdout, arm).ok_or_else(|| {
        format!(
            "stdout 里没有完整且属于 arm={arm} 的 @RSS 记录\n--- stdout ---\n{}\n--- stderr ---\n{}",
            cap.stdout, cap.stderr
        )
    })
}

/// 子进程的一次完整捕获。
struct Captured {
    stdout: String,
    stderr: String,
    code: Option<i32>,
    success: bool,
}

/// 拉起子进程、收全两路输出、在 [`CHILD_TIMEOUT`] 内等它退出。
fn spawn_capture(exe: &Path, test_name: &str, arm: &str) -> Result<Captured, String> {
    let mut child = Command::new(exe)
        .args(["--exact", test_name, "--nocapture"])
        .env(ARM_ENV, arm)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("拉起子进程 {exe:?}（arm={arm}）失败：{e}"))?;
    let mut out_pipe = child
        .stdout
        .take()
        .ok_or_else(|| format!("接不上子进程（arm={arm}）的 stdout"))?;
    let mut err_pipe = child
        .stderr
        .take()
        .ok_or_else(|| format!("接不上子进程（arm={arm}）的 stderr"))?;
    // 每个管道一个读线程：按字节流读到 EOF，输出的完整性由"读到 EOF"保证，与退出时序无关。
    let out_h = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out_pipe.read_to_string(&mut s);
        s
    });
    let err_h = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = err_pipe.read_to_string(&mut s);
        s
    });
    // 终止条件明确：进程退出 **或** 超时（超时即 kill），不靠固定 sleep 猜它跑完了。
    let deadline = Instant::now() + CHILD_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let stdout = out_h.join().unwrap_or_default();
                    return Err(format!(
                        "子进程（arm={arm}）超过 {CHILD_TIMEOUT:?} 未退出，已终止\n--- stdout ---\n{stdout}"
                    ));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(format!("等子进程（arm={arm}）退出失败：{e}")),
        }
    };
    let stdout = out_h.join().unwrap_or_default();
    let stderr = err_h.join().unwrap_or_default();
    Ok(Captured { stdout, stderr, code: status.code(), success: status.success() })
}

/// `@RSS` 记录的标记。**记录不保证位于行首**（见模块头"解析口径"）。
const MARKER: &str = "@RSS ";

/// 解析子进程输出里的 `@RSS` 行（`note=` 之后是自由文本）。
///
/// 逐行扫描、行内定位标记（因此兼容"被 libtest 前缀粘连"的顺序路径），
/// 只接受**完整且合法**的记录，且只认 `arm == want_arm` 的那一条：
/// 残缺行/他臂的行会被跳过而不是被当成读数。
fn parse_arm(stdout: &str, want_arm: &str) -> Option<Arm> {
    for line in stdout.lines() {
        let pos = match line.find(MARKER) {
            Some(p) => p,
            None => continue,
        };
        if let Some(arm) = parse_record(&line[pos + MARKER.len()..]) {
            if arm.arm == want_arm {
                return Some(arm);
            }
        }
    }
    None
}

/// 解析一条记录体（`@RSS ` 之后到行尾）：字段必须齐全且数值合法，否则整条作废。
fn parse_record(body: &str) -> Option<Arm> {
    // `note=` 之后是自由文本（含空格、全角括号、`→`），先切掉再按键值对解析。
    let body = body.trim_end();
    let (head, note) = match body.split_once(" note=") {
        Some((h, n)) => (h, n.to_string()),
        None => (body, String::new()),
    };
    let mut kv: BTreeMap<&str, &str> = BTreeMap::new();
    for tok in head.split_whitespace() {
        // 有残缺 token（`peak_kb=` 这种没有值的）⇒ 整行作废，不猜。
        let (k, v) = tok.split_once('=')?;
        kv.insert(k, v);
    }
    let arm = kv.get("arm")?.to_string();
    let tris: usize = kb_usize(kv.get("tris")?)?;
    let peak = match kv.get("unmeasured").copied() {
        Some("1") => None,
        Some(_) => return None, // `unmeasured` 只认 "1"
        None => {
            let start_kb = kb(kv.get("start_kb")?)?;
            let peak_kb = kb(kv.get("peak_kb")?)?;
            let end_kb = kb(kv.get("end_kb")?)?;
            // 高水位不可能低于基线、也不可能为 0：出现这种值说明读到的不是一次完整量测。
            if start_kb == 0 || peak_kb < start_kb || end_kb == 0 {
                return None;
            }
            let reset_ok = match *kv.get("reset_ok")? {
                "1" => true,
                "0" => false,
                _ => return None,
            };
            Some(Peak { start_kb, peak_kb, end_kb, reset_ok })
        }
    };
    Some(Arm { arm, tris, peak, note })
}

/// 严格解析一个 `kB` 数值：只接受纯十进制数字串。
fn kb(raw: &str) -> Option<u64> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

/// 严格解析三角数（非负十进制整数）。
fn kb_usize(raw: &str) -> Option<usize> {
    kb(raw).and_then(|v| usize::try_from(v).ok())
}

/// 规则网格三角化：`cells_x × cells_z` 个单位 cell，每 cell 2 个三角形。
///
/// 这是"**同规模三角网**"的基准臂——结构上就是一张普通索引网格（与 glTF 导入的地形/
/// 平面同形），用来回答"同样多的三角形、走同一条 `Bvh::build`，普通网格付多少驻留"。
/// 平面网格对 SAH 无害（沿 X/Z 两轴可正常二分，非退化输入）。
pub fn grid_triangles(cells_x: usize, cells_z: usize) -> Vec<Triangle> {
    let mut out: Vec<Triangle> = Vec::with_capacity(cells_x * cells_z * 2);
    for j in 0..cells_z {
        for i in 0..cells_x {
            let (x0, z0) = (i as f32, j as f32);
            let (x1, z1) = (x0 + 1.0, z0 + 1.0);
            let p00 = Vec3::new(x0, 0.0, z0);
            let p10 = Vec3::new(x1, 0.0, z0);
            let p11 = Vec3::new(x1, 0.0, z1);
            let p01 = Vec3::new(x0, 0.0, z1);
            out.push(Triangle { a: p00, b: p10, c: p11 });
            out.push(Triangle { a: p00, b: p11, c: p01 });
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 解析器的回归测试（不依赖 /proc，也不拉子进程，纯字符串口径）
//
// 这些用例锁住"两种 libtest 输出形态都能读、坏行一律不认"的契约：
// 顺序路径下 `@RSS` 会被 libtest 的 `test <name> ... ` 半行粘连，旧实现
// （`line.starts_with("@RSS ")`）在那里 100% 失败——正是这轮 flaky 的根因。
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    /// 完整记录（并行路径形态：独占一行）。
    const CLEAN: &str = "@RSS arm=cc:6 tris=49152 start_kb=3100 peak_kb=10372 end_kb=3400 reset_ok=1 note=catmull_clark(k=6)";

    #[test]
    fn parse_accepts_clean_record() {
        let arm = parse_arm(&format!("running 1 test\n{CLEAN}\ntest v5c ... ok\n"), "cc:6")
            .expect("完整记录必须被解析");
        assert_eq!(arm.arm, "cc:6");
        assert_eq!(arm.tris, 49152);
        let p = arm.peak.expect("应当有量测值");
        assert_eq!((p.start_kb, p.peak_kb, p.end_kb, p.reset_ok), (3100, 10372, 3400, true));
        assert!(arm.note.starts_with("catmull_clark(k=6)"));
    }

    #[test]
    fn parse_accepts_record_glued_after_libtest_prefix() {
        // 顺序路径（`--test-threads=1` / `RUST_TEST_THREADS=1` / 单核容器）的真实形态。
        let stdout = format!("running 1 test\ntest v5c_cc_vs_mesh_build_peak ... {CLEAN}\nok\n");
        let arm = parse_arm(&stdout, "cc:6").expect("被前缀粘连的记录同样必须被解析");
        assert_eq!(arm.arm, "cc:6");
        assert_eq!(arm.tris, 49152);
    }

    #[test]
    fn parse_rejects_truncated_record() {
        // 半行（值没写完）必须作废，而不是把 `peak_kb=` 当成 0 或直接 panic。
        let torn = "@RSS arm=cc:6 tris=49152 start_kb=3100 peak_kb=";
        assert!(parse_arm(torn, "cc:6").is_none(), "残缺记录不得被接受");
        let torn2 = "@RSS arm=cc:6 tris=49152 start_kb=3100 peak_kb=10372";
        assert!(parse_arm(torn2, "cc:6").is_none(), "字段不全的记录不得被接受");
    }

    #[test]
    fn parse_rejects_malformed_numbers() {
        let bad = "@RSS arm=cc:6 tris=49152 start_kb=3100 peak_kb=1O372 end_kb=3400 reset_ok=1 note=x";
        assert!(parse_arm(bad, "cc:6").is_none(), "非数字必须作废");
        let inverted =
            "@RSS arm=cc:6 tris=49152 start_kb=9000 peak_kb=3100 end_kb=3400 reset_ok=1 note=x";
        assert!(parse_arm(inverted, "cc:6").is_none(), "峰值低于基线必须作废");
        let zero_base =
            "@RSS arm=cc:6 tris=49152 start_kb=0 peak_kb=3100 end_kb=3400 reset_ok=1 note=x";
        assert!(parse_arm(zero_base, "cc:6").is_none(), "基线为 0 必须作废");
    }

    #[test]
    fn parse_ignores_other_arms() {
        // 只要本次请求的那一臂：否则一次串味就会把别的臂的读数当成自己的。
        let stdout = "@RSS arm=mesh:128x192 tris=49152 start_kb=3088 peak_kb=6592 end_kb=3400 reset_ok=1 note=y\n";
        assert!(parse_arm(stdout, "cc:6").is_none(), "他臂记录不得被采纳");
        assert!(parse_arm(stdout, "mesh:128x192").is_some(), "本臂记录必须被采纳");
    }

    #[test]
    fn parse_accepts_unmeasured_record() {
        let stdout = "@RSS arm=cc:6 tris=49152 unmeasured=1 note=no /proc\n";
        let arm = parse_arm(stdout, "cc:6").expect("未测记录也必须能读出");
        assert!(arm.peak.is_none(), "未测记录不得伪造量测值");
        assert_eq!(arm.tris, 49152);
    }

    #[test]
    fn parse_skips_noise_lines() {
        // 只有 `arm=` 而没有数值字段的行（例如别的调试输出）不得被当成记录。
        let stdout = "@RSS arm=cc:6 note=partial\n@RSS arm=cc:6 tris=1 unmeasured=1 note=ok\n";
        let arm = parse_arm(stdout, "cc:6").expect("应跳过噪声行、采纳完整的未测记录");
        assert_eq!(arm.tris, 1);
    }
}
