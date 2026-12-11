<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">プロシージャル・メディアエンジン</h3>

<p align="center">
  <sub>デコード · 組版 · パストレーシング · 物理シミュレーション · 音声合成 · エンコード ｜ 静止画 · 連番 · 完成カット ｜ CPU + Vulkan</sub>
</p>

<p align="center">
  <a href="../README.md">中文</a>
  · <a href="README.en.md">English</a>
  · <a href="README.de.md">Deutsch</a>
  · <a href="README.es.md">Español</a>
  · <a href="README.fr.md">Français</a>
  · <b><a href="README.ja.md">日本語</a></b>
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
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Prism Engine が描画した静物">
</p>

<p align="center">
  <sub>模写ではなくエンジンの出力：1200×675 · 256 spp · パストレーシング + 物理 BSDF + ACES トーンマッピング。シーン：<a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a></sub>
</p>

<p align="center">
  <sub><b>875</b> ファイル &nbsp;·&nbsp; <b>30</b> crate &nbsp;·&nbsp; <b>37.6 万</b> 行の Rust &nbsp;·&nbsp; <b>5016</b> テスト &nbsp;·&nbsp; <b>23.74 MiB</b> 単一ファイル</sub>
</p>

<!-- TOC-START -->
<details>
<summary>目次</summary>

- [エンジンができること](#capabilities)
- [3 分で動かす](#quickstart)
- [シーンを書く](#one-scene)
- [あるいは Rust API だけ](#rust-api)
- [説明しておきたい設計](#internals)
- [エンジニアリングの選択](#engineering)
- [アーキテクチャ](#architecture)
- [ビルドとゲート](#build-test)
- [正直な限界](#boundaries)
- [コンプライアンスとライセンス](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## エンジンができること

Prism Engine はデコード、組版、パストレーシング、物理シミュレーション、音声合成、最終エンコードを一本のパイプラインにまとめている。`.prism` のシーンファイル、あるいは Rust からの呼び出しを入れると、静止画・連番・完成カットのいずれかを出力する。

静止画と動画は同じシーン記述から生まれる。ある瞬間を止めれば静止画になり、タイムラインに沿って進めて記録すれば動画になる。両者は同じ評価経路を通る。

以下、工程ごとに並べる。完全な一覧はソースコードにある。

### 読み込む

ビットマップは PNG（8/16 bit、フィルタ逆演算）、ベースライン JPEG（固定小数 IDCT、プラットフォーム間でビット単位の一致）、EXR（読み書き、圧縮ファミリ、DWA）、カメラ RAW、そして GIF / APNG をフレーム単位で扱う。音声は WAV を読む。

シーン形式は glTF、OBJ、USDA のインポートに加え、USD バイナリの .usdc と .usdz に対応する。MaterialX のノードグラフは 21 種類のノード、45 のエイリアス、17 の BSDF スロットを扱う。フォントは TTF / OTF を「組み込み → ユーザー → 多言語サブセット → 数学記号」の四段のフォールバックで読み込む。

### 組むと描く

組版は OpenType 解析、GSUB/GPOS シェイピング、UAX #9 双方向テキスト、アラビア語の四つの字形、縦組みをカバーする。数式は上下付き、分数、根号、行列、大型演算子に対応する。DSL v1 と v2 は三つ組グラフにコンパイルされる。その上に五つの combinator がある。タイトルカード、ロアサード、分割画面、ケン・バーンズ、シーン間のモーフである。さらに四種類のトランジションと morph があり、どの瞬間でもサンプリングできる。

描画はパストレーシングと物理 BSDF を使う。拡散、鏡面、ガラス、金属、 subsurface に対応し、ガラスと金属は確率的反転（ノイマン級数モンテカルロ）で扱う。ボリュームは Woodcock の不均質モデルを使う。

交差判定は二通り。球、円柱、円錐、トーラス、回転曲面は解析解を使い、四次方程式は Ferrari の閉形式で解く。GPU 側では弦高制御のテセレーションと SAH-BVH に置き換え、四つのプリミティブすべてで差が零になる。三角メッシュは SAH-BVH と安定ソートで決定的な構築を行う。メッシュは SDF に焼き込んで、ブーリアン、領域変形、正確な衝突に使える。

テクスチャ・パイプラインは UV、双線形・三線形フィルタ、7 段の mip、法線・粗さマップ、sRGB デコードをカバーする。照明は HDR 環境光に IBL 重要度サンプリングと MIS を組み合わせる。ほかにジオメトリ・インスタンシング（112 B のインスタンススロットと共有ローカル BLAS）、Catmull-Clark 細分割とディスプレイスメント、ピクセル単位の適応サンプリング、領域を分けた参加媒体（排他領域と優先順位）、毛髪カーブのジオメトリと Marschner サンプリングがある。

表現層は 10 個のピクセル盲プリミティブ（`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`、任意で `func_φ`）で積分可能なあらゆる映画を記述する。いずれも全関数で、切断されず、自由に入れ子にでき、`Track::Field` を出口とし、L¹ の下で積分可能な映画に対して完全である。その上に五つの映画カテゴリ、すなわち数理解説、感情もの、3D、データ可視化、モーショングラフィックスの 19 個の組み立て部品がある。日常の要求のおおよそ 99% をこれで組み立てられる。Track の種類を増やすには `register_track!` 宣言テーブルを使う。五か所の修正が一か所に収まり、コンパイル時に網羅性を検査する。`Viewport` と `GroupTrack` は再帰的な入れ子合成を可能にし、フィールド評価のコンテキストは連続時間と解像度を保持する。ジオメトリには marching squares の等値線、手続的 icosphere、3D カメラ、scale_ruler / gauge / board3d が加わる。

### 動かす

剛体、軟体、布、関節、流体、破砕は一つの XPBD ソルバーを共有する。同じ拘束投影ループの六通りのパラメータ設定である。ほかに FLIP 煙、粒子システム（AudioReactive 付き）、毛髪の拘束とシェーディング、流れ場、L システム、セルオートマトン、反応拡散、フラクタル、Voronoi、バネの閉形式解、キーフレームがある。

### 色と音

二次修正は HSL 選択と RGB カーブを使う。cinematic、film、anime のプリセットがあり、ドラフト・標準・映画の三段階で設定が分かれている。blur、bloom、ビネット、色収差、sharpen、glitch、dissolve に加え、ハレーション、ピクセル領域から導いた二規模のフィルムグレイン、三-in-1 のノイズ除去がある。NPR は toon、watercolor、halftone、oil の四様式。カラー管理は PQ / HLG 伝達関数、リニア sRGB と ACEScg の双方向変換、ACES 出力変換、config.ocio から Q24 固定小数の 1D / 3D LUT への変換をカバーする。

音は組み込みの DAW カーネルである。PolyBLEP アンチエイリアス発振器、閉形式 ADSR エンベロープ、4 つのムードプリセット、12-TET の音階ライブラリ、コード進行を機能文法の状態機械と声部導きで扱うもの、アルペジエータ、ステップドラムマシン、小節・拍グリッド。さらに手書きの SMF 解析、SFZ サンプラー、粒状合成、物理モデリング、空間定位、エフェクトチェーン、マルチトラック・ミックス、ピーク安全のリミッタ。ビート・onset・FFT 解析、AudioReactive の焼き込み、ラウドネス正規化も備える。WAV 16/24/32 bit はバイト単位で往復する。

### 出力と接続

専用の PRMV コンテナ（v2 と v3、v3 は v1 / v2 を読める）が I/P フレームの時間符号、water-filling レート制御、qpel サブピクセル動き推定を運ぶ。実測で PSNR +2.577 dB、容量 21.6% 減。ffmpeg は実行時に探し、あれば stdin 経由で H.264 / HEVC に流し、なければ MJPEG に落とす。ほかに MP4 と MJPEG のコンテナ、EXR 連番、再開可能なマルチプロセスのフレームファーム（並列 MD5 は直列 MD5 と等しい）、NLE の時間写像とキーフレームがある。

接続口は MCP stdio の三ツール（`scene_check` / `render_submit` / `diagnose`）、セマンティック・バージョン交渉とサンプルノードパック付きのノード SDK、CLI（`render` / `preview` など）、二段のプレビューを持つ対話エディタ（Draft は幾何パターン、Real は低 spp で、最終フレームとバイト単位で同一）、さらに部分グラフ署名による増分、バッチマニフェストの直積、三プラットフォームのハードウェア符号器プローブ骨格（VideoToolbox / NVENC / VAAPI、バックエンド未接続）である。

脇にはジェネラティブ・アートがある。流れ場、L システム、セルオートマトン、反応拡散、Mandelbrot、Voronoi、ベクタの draw-on、図表。さらに決定的な mock 推論層があり、ストーリーボード、字幕、色のヒントを扱う。モデルの重みはデータとして読み、乗加算のコードは自前で書き、ML フレームワークは導入しない。

各機能の限界は[正直な限界](#boundaries)に書いてある。

<a id="quickstart"></a>
## 3 分で動かす

```bash
# 1. 単一ファイルのソースパッケージを取得し SHA-256 を検証
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/prism-engine-v3.5.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/SHA256SUMS.txt
grep 'v3.5.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. パッケージ内蔵の展開スクリプトを抽出（Node 18+ のみ、npm install 不要）
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-source.txt > unpack.cjs
node unpack.cjs                    # 875 ファイルを復元

# 3. ビルドして全テストを実行
cargo test --workspace --release     # 5016 passed / 0 failed

# 4. 何も書かず、そのまま描画を見る
cargo run -p prism-app --release     # 内蔵デモシーン
```

得られるのは普通の Cargo ワークスペース（`src/` の下に 30 crate）で、以降は通常の Rust プロジェクトと同じ。初回ビルドには数分かかる。

> 最短ルート：手順 1 と 2 を飛ばし、公開元の完全なリポジトリで `cargo run -p prism-app --release` を実行する。

<a id="one-scene"></a>
## シーンを書く

`.prism` はエンジンのシーン記述言語である。以下は完全に描画可能な 3 秒のカットで、球、材質、周回カメラ、指向性ライト、長さ、グレード、出力仕様が一つのテキストに収まっている。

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # 連番
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # 一括で完成映画
```

先頭行を `// prism-dsl 2` にすると V3.0 フロントエンドになる。単一ファイル形式（アセットは内容ハッシュで固定）、`seed` と `finish` が一等クラスのフィールド、どのパラメータも名前付きチャネルで時間駆動できる。バージョンヘッダがない場合、あるいは `// prism-dsl 1` の場合は v2 の経路のままで、出力はバイト単位で不変。`render` はコンパイルし、フレームごとに評価し、直接コンテナへ符号化する。途中のフレームはディスクに置かない。未対応ノードは明確な `R5xxx` エラーを出し、黙って飛ばされることはない。

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="DSL から描画したタイトルフレーム">
  <sub><code>examples/w2d_showcase.prism</code> の第 10 フレーム。3D 球、テキスト層、グレード、フェードトラックが一つのタイムラインを共有している。</sub>
</p>

<a id="rust-api"></a>
## あるいは Rust API だけ

DSL を使わずライブラリを直接呼んでもよい。以下はメイン画像の骨格で、完全なシーンは 190 行ある。 [`docs/gallery/gallery.rs`](gallery/gallery.rs) を参照。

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
    Vec3::new(0.0, 1.2, 4.8),   // 視点
    Vec3::new(0.0, 0.72, 0.0),  // 注視点
    Vec3::new(0.0, 1.0, 0.0),   // 上方向
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // ピクセルあたり 256 サンプル、最大 10 バウンス

// 1 ピクセル：シーン、カメラ、サンプリング文脈、ピクセル座標、解像度、パラメータ
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` は純粋関数である。シーン、カメラ、サンプリング文脈、ピクセル座標を入れ、リニア RGB を返す。同じパラメータなら、どのスレッドからどの順で呼んでもビットは同一で、並列描画に同期は不要である。

<a id="internals"></a>
## 説明しておきたい設計

以下は形式対応ではなく、エンジン内部の基盤である。

### 音声が同じタイムラインに載る理由

音声で何ができるかは上の節を見てもらい、ここではその動かし方を述べる。

- **各関数はパラメータの純粋関数**：同じ楽譜をどのシーク位置でも再計算すると、再生履歴に依存せずビット単位で同じサンプルが出る
- **AudioReactive はフレーム単位の純粋関数に焼き込まれる**：第 N フレームは固定窓を読むので、フレーム飛ばし、逆再生、並列分割のいずれをしても結果は変わらない
- **ミックスはオフライン並列の線形代数**：マルチトラックの和、フェード、ピーク安全のリミッタで、隠れた状態機械はない

> 限界：AAC / mp3 符号化は自前で実装していない（特許の経緯と工数）ため、外部の ffmpeg を通す。

### 定義可能なカーネル・レジストリ

エンジンの各ノード型は、「カーネル + 格子 + 双対」の三つ組の特別解である。サードパーティは `registry!` で新しい解を静的に登録でき、エンジンの中核を変更する必要はない。

- 静的な取り込み：マクロは定義元の crate 内で展開され、`inventory` と proc-macro は禁止され、依存数は零のまま
- 登録時に三つの問い（カーネル形式 / 格子 / 双対）を検査し、答えが揃わなければ三段のエラーで拒否する
- 公式の解と独自の解は同じレジストリを共有し、実行時に見分けがつかない
- 数学的には演算子方程式 `f = g + Kf` の六つの反転戦略（厳密、確率的、局所、正則化、反復、スペクトル）に対応する。機能を足すとは三つ組を宣言することであり、描画ループにパッチを当てることではない

### GPU：三つの経路、三つの状態

| バックエンド | 状態 | 根拠 |
| --- | --- | --- |
| **Vulkan** | 実際に動く | compute とレイトレーシングの二本のパイプライン。Mesa の lavapipe ソフトウェア ICD なら GPU なしで検証可能。`render_scene` の出力は CPU 参照とビット単位で同一（差 0）。`is_available()` は compute と render の二重自己検査。また五段の wavefront パストレーサ（`render_wavefront_frame`、generate / extend / connect / shade / accumulate の五カーネル）があり、ソフトウェア ICD 上で megakernel とピクセル単位で差 0、4 と 8 バウンスの間で PSNR 47.23 dB。出荷経路は不変で、WebGPU 脚は実行時にサンプリングしていない |
| **Metal** | コードは用意済み（独立 Metal バックエンドは提供せず、点灯しない）、実機未検証 | 同型移植は完了（過去の資産）、`is_available()` は常に false |
| **WebGPU** | コードは用意済み（T1/T2/T3 緑）、対応面は依然 Chrome と Edge のみ。T3 は同じ wasm で二台の実機それぞれ 19/19（いずれも Chrome / Edge ブランドではないためブランド項目は保留） | 可行性評価は完了（移植量 4〜6 人日）、描画経路は T03 に到達。実機 19/19（4 つのブラウザ環境 / 2 台のデバイス） |

<a id="engineering"></a>
## エンジニアリングの選択

プロジェクト全体を通る、いくつかの選択がある。

- **サードパーティのコード依存なし**：実行時とテストの依存はすべてリポジトリ内の `path` 依存で、`build.rs` もネイティブリンクもなく、ビルド時にネットワークへアクセスしない。代償は、あらゆる形式、アルゴリズム、フォント、コーデックを自前で書くことである。
- **ビット単位で決定的な出力**：固定小数 IDCT、固定のサンプリング列、四次元の設定ハッシュにより、同じ入力ならどのプラットフォームでも同じビットが出る。
- **単一ファイル配布**：全ソースを一つの UTF-8 テキストにまとめ、`node unpack.cjs` で復元する。一つのファイルを上げ下げするのが便利だからである。

決定性の検証方法：署名の閉包（パラメータを一つ変えたらキャッシュキーが変わる）、バイトの不動点（USD と WAV の往復、EXR を公式 OpenEXR とバイト単位で比較）、包装の往復（二回包装すると同じ SHA-256 になり、展開時に各ファイルをバイト単位で比較）、テストのゴールデン値（許容 1e-6、実測残差 4.53e-7）。v3.5.0 ソースパッケージの SHA-256 は `cb3ce4d8617ad21e0e3d74c464b025bdf3ef92ca4632573526bfc094d3ba52b0` である。

<a id="architecture"></a>
## アーキテクチャ

```mermaid
flowchart LR
    IN["入力<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["組む<br/>prism-dsl<br/>ノードグラフ · チャネル · タイムライン"]
    DSL --> RT["評価<br/>2D ラスタ · 3D パストレーシング<br/>物理 · 粒子 · ジェネラティブ"]
    DSL --> AU["音声<br/>prism-audio<br/>合成 · 編曲 · ミックス"]
    RT --> FX["後処理<br/>グレード · bloom · ノイズ除去 · NPR"]
    FX --> OUT["出力<br/>PRMV · ffmpeg · EXR 連番"]
    AU --> OUT
```

30 個の crate を役割ごとに分けると次の通り。

| 区分 | crate |
| --- | --- |
| 中核 | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| メディア I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| 描画 | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` |
| アニメーション / ジェネラティブ | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| テキスト / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| 高度なもの | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| 脇（feature gate） | `prism-ffi-hwenc` |

展開後のディレクトリ構成：

| パス | 内容 |
| --- | --- |
| `src/` | 30 crate のソース（リポジトリ内では `crates/`、配布時に組み替え） |
| パッケージ内の `Compliance/` | 零依存の検証、サードパーティ告知、アセット登記 |
| `开发者指南.md` | 開発者向け文書：入門 / アーキテクチャ / 数学カーネル / ゲート / 拡張 |
| `tools/` | ゲートと包装のスクリプト |
| `examples/` | `.prism` の例とノードパック（`include_str!` で読まれ、欠落するとビルドが通らない） |
| `.github/workflows/` | CI 設定 |

> 設計の权威文書（`docs/设计/`）は公開元の完全なリポジトリにだけあり、配布されない。デモ用 crate `prism-anim-demo` もパッケージには入らない。

<a id="build-test"></a>
## ビルドとゲート

```bash
cargo test --workspace --release      # 5016 passed / 0 failed / 0 ignored
cargo xtest                           # 同じ別名
cargo test -p prism-core --release    # 単一 crate のスモークテスト

node tools/ghost_guard.mjs --check    # ゴースト書き込み防御：G1 再定義 / G2 真の上位集合 / G3 最上位文書 / G4 ビルド
node tools/hygiene_scan.mjs           # 衛生：残存する内部用語を列挙し、該当すれば exit 1
node tools/compliance_check.mjs       # コンプライアンス自己検査：9/9 通過であるべき
node tools/compliance_check.mjs --self-test  # 逆証明：赤になるべきで、判据に識別力があることを示す
node tools/pack_source_txt.mjs --verify      # 包装と展開の往復をバイト単位で検証
```

- 全体：5016 passed / 0 failed / 0 ignored、262 のテストバイナリ、release ですべてのコアを並列利用。
- CI は七つの job：ゴースト書き込み防御、ビルドと全テスト、wasm32 ビルド、WGSL 静的検査、公式 OpenEXR とのビットストリーム相互検証、Node ホストによる交差検証、パッケージ容量と先頭フレームのトレンド。
- 衛生スキャンにはまだ該当がある。配布される文書層は片付いており、残りはソース内のコメントと配布されないリポジトリ内ファイルにある。スクリプトは残存を可視化し、一つずつ消せるようにするためのものである。

依存のないゲート用スクリプトは四つ（Node のみ）：逆自己検査付きのゴースト書き込み防御、オープンソース衛生スキャン、コンプライアンス自己検査（9/9 通過と 8/8 の赤化証明）、包装往復の検証。ゲートの結果は二通り、通過するか赤になるかだけである。

<a id="boundaries"></a>
## 正直な限界

以下は現在の状態で明確に未対応の部分である。

- **DNG 圧縮**：`Compression=1/7/8`（32946 Deflate を含む）に対応するが、実機のカメラモデルはサンプルで検証していない。6、34892、34712、52546 は構造的に拒否する。
- **mp3 / AAC / FLAC**：デコードは外部 ffmpeg の探索に通し、符号化は自前で行わない。ffmpeg を入れるか、WAV だけを使う。
- **2D ベクタパスの GPU ラスタライズ**：点灯済みで、Vulkan SPIR-V と WebGPU/WGSL の compute カーネルは同式、CPU スキャンラインとバイト単位で一致する。デバイスがなければ CPU に戻る。3D 曲線プリミティブは既存の GPU スタック走査の経路を保ち、この範囲には入らない。
- **Metal**：コードは用意済みだが独立バックエンドは提供せず点灯しない。`is_available()` は常に false で実機未検証。Apple のハードウェアと独立バックエンドの課題ができた時点で接続する。
- **WebGPU**：コードは用意済みだが対応面は依然 Chrome と Edge。4 つのブラウザ環境 / 2 台のデバイス / 2 つの生成物版がそれぞれ 19/19 で、ハードウェア・アダプタは確認済み（`isFallbackAdapter=false`）、デスクトップ帯は未検証。
- **ハードウェア符号化**：三プラットフォームのプローブ骨格だけで、実装はない。
- **GPU 高速化**：lavapipe でのみ正しさを検証している。実 GPU の高速化は測らず、数字も書かない。lavapipe の数字は疑似値だからである。
- **衛生スキャン**：ソースコメントに残存があり、一つずつ片付けている。スクリプトが追跡する。

<a id="compliance"></a>
## コンプライアンスとライセンス

サードパーティのコード依存は零で、自己検査で確認済みである。

- **C1 サードパーティのコードなし**：実行時とテストの依存はすべてリポジトリ内の `path` 依存。`build.rs` もネイティブリンク指定もなく、`Cargo.lock` にはこのリポジトリ内のパッケージだけが入る。
- **C2 アセット登記が完全**：五件のアセット項目すべてに principal 表の欄がある。フォントは SIL OFL 1.1 で配布され、ライセンス全文は `src/prism-text/font_data/LICENSE` にフォントと共に置かれる。
- **C3 サードパーティ告知**：`Compliance/THIRD-PARTY-NOTICES.md` はデータ資産とコード依存を明確に区別する。

Apache License 2.0。詳細は [`LICENSE`](../LICENSE) を参照。再配布時は `Compliance/` の告知とアセット登記を残すこと。

<p align="center">
  <sub>メイン画像も DSL スクリーンショットもエンジン自身の描画である。パラメータは各図の注釈と <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a> にある。</sub>
</p>
