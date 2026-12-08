//! `prism-app render` 子命令端到端测试。
//!
//! 用 `CARGO_BIN_EXE_prism-app` 起真实二进制进程，验证：
//! 1. 合法 v2 示例 → 退出码 0 + 输出 MP4 文件非空（内置 MJPEG 出口，
//!    不依赖外部 ffmpeg，保证任何环境可跑）；
//! 2. 语法错误 → 退出码 1 + stderr 含行号（P 码消息）；
//! 3. V3.0 W2：`particles` 节点**不再拒绝**（R5010 全销号）→ 退出码 0 +
//!    非空 MP4，且 stderr 不含任何 R5010；节点参数进逐帧接线凭证。

use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// 进程内自增序号（临时目录唯一化用；配合 pid + 纳秒）。
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// 最小合法 v2 示例：camera / material / sphere / text 四类已支持节点
/// + title_card 展开形态（opacity 淡入淡出轨道）。1s @ 8fps = 8 帧。
const MINIMAL_PRISM: &str = r#"// prism-dsl 1
movie "cli-min" { duration 1s fps 8 resolution 96x54 format png }
scene "s" {
  duration 1s
  stage3d {
    camera main { orbit { center 0,0,0 radius 6 } fov 45 }
    sdf ball { kind sphere radius 1.0 }
    material hero { albedo #e2b53f roughness 0.35 metalness 0.05 }
  }
  layer text title { content "CLI" x 48 y 24 size 14px color #ffffff opacity { key 0s 0 linear key 0.5s 1 linear key 1s 0 linear } }
}
"#;

/// 起子进程跑 `prism-app render <file> --codec mjpeg --out <out>`。
fn run_render(prism_path: &PathBuf, out_path: &PathBuf) -> Output {
    Command::new(env!("CARGO_BIN_EXE_prism-app"))
        .args([
            "render",
            prism_path.to_str().expect("路径应可转 str"),
            "--codec",
            "mjpeg",
            "--out",
            out_path.to_str().expect("路径应可转 str"),
        ])
        .output()
        .expect("子进程应可启动")
}

/// 唯一临时目录（RAII）：`Drop` 递归清理——断言失败 panic 展开时也清理。
///
/// 名字 = `<temp_dir>/prism-render-cli-<case>-<pid>-<seq>-<nanos>`。原来输入与输出
/// 都写死 `prism-render-cli-<tag>/`：两轮 `cargo test` 重叠时，一方可能读到另一方
/// 写了一半的 `case.prism` / `out.mp4`（"次次不同"的偶发失败正是这么来的）。
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn create(case: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "prism-render-cli-{case}-{}-{seq}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("临时目录应可创建");
        Self { path }
    }
}

impl Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// 把源码写进给定临时目录并返回路径。
fn write_prism(dir: &Path, source: &str) -> PathBuf {
    let path: PathBuf = dir.join("case.prism");
    fs::write(&path, source).expect("临时 .prism 应可写");
    path
}

#[test]
fn render_cli_exits_zero_and_writes_nonempty_mp4() {
    let dir = TempDir::create("ok");
    let prism: PathBuf = write_prism(&dir, MINIMAL_PRISM);
    let out: PathBuf = dir.join("out.mp4");

    let output: Output = run_render(&prism, &out);

    assert!(
        output.status.success(),
        "退出码应为 0；stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes: Vec<u8> = fs::read(&out).expect("输出 MP4 应存在");
    assert!(!bytes.is_empty(), "输出 MP4 不应为空");
    // MP4 容器魔数（……ftyp）：前 12 字节内应出现 b"ftyp"。
    assert!(
        bytes.len() >= 12 && &bytes[4..8] == b"ftyp",
        "输出应是 MP4 容器（ftyp box），实际头部: {:?}",
        &bytes[..bytes.len().min(16)]
    );
    // stdout 应输出帧数（8 帧 = 1s @ 8fps）。
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("帧数      : 8 帧"), "stdout 应含帧数输出: {stdout}");
}

#[test]
fn render_cli_syntax_error_reports_line_and_exits_one() {
    let bad: &str = "// prism-dsl 1\nmovie \"x\" { duration 1s fps 8 }\nscene \"s\" { duration bogus }\n";
    let dir = TempDir::create("syntax");
    let prism: PathBuf = write_prism(&dir, bad);
    let out: PathBuf = dir.join("out.mp4");

    let output: Output = run_render(&prism, &out);

    assert!(!output.status.success(), "语法错误应以退出码 1 终止");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("第 3 行"), "错误应带行号: {stderr}");
    assert!(stderr.contains("[P2102]"), "错误应带 DSL 防呆码: {stderr}");
    assert!(!out.exists(), "失败时不应留下输出文件");
}

#[test]
fn render_cli_particles_node_is_no_longer_rejected_r5010() {
    // W2 §5.3 出口：旧 R5010 断言改为「不再拒绝」——particles 接进求值链
    // 源头后照常出片，绝不静默拒绝，也不静默降级。
    let src: &str = "// prism-dsl 1\nmovie \"x\" { duration 1s fps 8 resolution 96x54 }\nscene \"s\" {\n  duration 1s\n  layer particles { count 50 speed 1 }\n}\n";
    let dir = TempDir::create("particles");
    let prism: PathBuf = write_prism(&dir, src);
    let out: PathBuf = dir.join("out.mp4");
    // 目录是本进程唯一新建的，`out.mp4` 必然不存在（守卫会把它连同目录一起清掉）。
    assert!(!out.exists(), "临时目录里不该已有 out.mp4: {}", out.display());

    let output: Output = run_render(&prism, &out);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "R5010 已销号，粒子节点应照常出片；stderr: {stderr}"
    );
    assert!(!stderr.contains("R5010"), "stderr 不应再出现 R5010：{stderr}");
    let bytes: Vec<u8> = fs::read(&out).expect("输出 MP4 应存在");
    assert!(!bytes.is_empty(), "输出 MP4 不应为空");
    assert!(
        bytes.len() >= 12 && &bytes[4..8] == b"ftyp",
        "输出应是 MP4 容器（ftyp box）"
    );
}
