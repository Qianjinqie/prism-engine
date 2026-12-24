<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">プロシージャル・メディアエンジン</h3>

<p align="center">
  <sub>デコード · 組版 · パストレーシング · 物理シミュレーション · 音声合成 · エンコード &nbsp;|&nbsp; 静止画 · 連番 · 完成カット</sub>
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
  <img src="https://img.shields.io/badge/crates-37-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v4.0.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Prism Engine がレンダリングした静物">
</p>

<p align="center">
  <sub>イメージ図ではなく、エンジンの出力そのもの：1200×675 · 256 spp · パストレーシング + 物理ベース BSDF + ACES トーンマッピング。シーンのソースは <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>。</sub>
</p>

<p align="center">
  <sub><b>1017</b> ファイル · <b>37</b> crate · <b>41.1 万</b> 行の Rust · <b>5319</b> テスト · <b>25.09 MiB</b> の単一ファイル</sub>
</p>

<!-- TOC-START -->
<details>
<summary>目次</summary>

- [エンジンでできること](#capabilities)
- [3 分で動かす](#quickstart)
- [シーンを書く](#one-scene)
- [あるいは Rust API だけ](#rust-api)
- [説明に値するいくつかの設計](#internals)
- [エンジニアリング上の判断](#engineering)
- [アーキテクチャ](#architecture)
- [ビルドとゲート](#build-test)
- [正直な境界](#boundaries)
- [コンプライアンス](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## エンジンでできること

Prism Engine は、デコード、組版、パストレーシング、物理シミュレーション、音声合成、完成カットのエンコードを一本のパイプラインにつなぎます。`.prism` のシーン記述を渡すか、Rust から呼び出します。出力は静止画、連番、または完成カットです。

静止画と動画は同じシーン記述から生まれます。ある瞬間を止めれば静止画、タイムラインに沿って進めて記録すれば動画です。両者は同じ評価経路を通ります。

以下では工程ごとに案内します。完全な一覧はソースにあります。

### 読み込む

ビットマップ：PNG（8/16 bit、フィルタ逆演算）、ベースライン JPEG（固定小数点 IDCT、プラットフォーム間でビット一致）、EXR（読み書き、圧縮ファミリ、DWA）、カメラ RAW、フレーム単位の GIF と APNG。音声は WAV を読みます。

シーン形式は glTF、OBJ、USDA をカバーし、USD バイナリの `.usdc` と `.usdz` もデコードできます。エクスポート書き出し側も glTF / OBJ / USD をカバーし、往復で無損失です。MaterialX ノードグラフは 21 種のノード、45 のエイリアス、17 個の BSDF スロットを読みます。フォントは TTF/OTF を読み込み、「内蔵 → ユーザー → 多言語シードサブセット → 数学記号」の四段でフォールバックします。

### 組んで描く

組版は OpenType 解析、GSUB/GPOS シェーピング、UAX #9 双方向、アラビア語四形態、縦組みをカバーします。数式組版は上下付き、分数、根号、行列、大型演算子に対応します。DSL は v1/v2 を三つ組グラフにコンパイルします。上には五つの高水準コンビネータ（タイトル / ローワーサード / 分割画面 / ケン・バーンズ / シーン間モーフ）があり、さらに四種のトランジションとモーフ、いずれも任意時刻でサンプリング可能です。

レンダリングは物理 BSDF を伴うパストレーシングです：拡散、鏡面、ガラス、金属、表面下散乱。ガラスと金属は確率的逆変換（ノイマン級数モンテカルロ）を通ります。ボリュームには Woodcock の異種モデルを使います。レンダリング側にはさらにスペクトルレンダリング、SVGF-OIDN デノイズ、ピクセル単位の適応サンプリング、物理カメラと歪み / flare、ACEScg、NPR スタイルプリセットがあり、ロングテール判据も出片チェーンから到達できます。

交差判定は二経路です。球、円柱、円錐、トーラス、回転体は解析解を使い、四次方程式は Ferrari の閉形式で解きます。GPU 側では弦高許容の細分割と SAH-BVH に置き換わり、四つのプリミティブすべてで差はゼロです。三角メッシュは SAH-BVH と安定ソートで決定的に構築されます。メッシュは SDF にベイクして、ブール演算、領域変形、正確な衝突にも使えます。

テクスチャ・パイプラインは UV、バイリニア・トライリニアフィルタ、7 段 mip、法線・ラフネスマップ、sRGB デコードをカバーします。照明は HDR 環境光と IBL の重点サンプリング、MIS です。その他、ジオメトリインスタンシング（112 B のインスタンススロットと共有ローカル BLAS）、Catmull-Clark サブディビジョンとディスプレイスメント、ピクセル単位の適応サンプリング、マルチリージョン参加媒体（互斥領域と優先順序の全順序）、毛束ジオメトリと Marschner サンプリングがあります。

表現層は 10 個のピクセルブラインドなプリミティブ（`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`、任意で `func_φ`）で任意の可積分フィルムを記述します。プリミティブは全関数で、切り詰めず、任意にネストでき、`Track::Field` を共通の出口として L¹ の下で完備です。その上に 19 個のすぐ使える高水準ブロック（数学科普、感情短期、3D、データ可視化、モーショングラフィック）があり、日常のニーズの約 99% をカバーします。Track の種類を増やすには `register_track!` の宣言表を使い、変更箇所を 5 か所から 1 か所に集約してコンパイル時に網羅性を検査します。`Viewport` / `GroupTrack` は入れ子の再帰的合成をサポートし、フィールド評価コンテキストには連続時間と解像度が補われました。逼近側には有理逼近（全関数除算）、スペクトル法（sin / cos / exp）、ウェーブレット（Haar）、多項式最適化（Cheb 基底変換）があり、Padé 极点族は厳密に再構成され、解析族は指数収束し、Cheb 基底変換は誤差を実測で大幅に下げます。数学証明ドキュメントもあります。ジオメトリ側には marching squares の等高線、手続的 icosphere、3D カメラ、scale_ruler / gauge / board3d に加え、3D モデリング動詞一式（extrude / bevel / inset / loopcut / knife / bridge、decimate / remesh、スケルトンスキニング、Bezier / NURBS / loft）と 35+ ブロックレジストリがあります。3D 完備は構成能力の命題であり、逼近論ではありません。

### 動かす

剛体、軟体、布、関節、流体、破壊は単一の XPBD ソルバを共有します。本質的には同じ制約射影ループの六組のパラメータです。さらに FLIP 煙、パーティクル（AudioReactive 付き）、毛の制約とシェーディング、流れ場、L システム、セルオートマトン、反応拡散、フラクタル、Voronoi、そしてばねの解析解とキーフレームがあります。

### 色を調え、音を鳴らす

セカンダリグレーディングは HSL 選択と RGB カーブを使います。cinematic、film、anime のプリセットがあり、下書き / 標準 / 映画の三段階それぞれにパラメータがあります。blur、bloom、ビネット、色収差、sharpen、glitch、dissolve のほかに、ハレーション、ピクセル領域から導出した二スケールのフィルムグレイン、三者一体のデノイザがあります。NPR には toon、watercolor、halftone、oil の四つのスタイルプリセットがあります。カラーマネジメントは PQ / HLG 伝達関数、リニア sRGB と ACEScg の相互変換、ACES 出力変換、config.ocio を Q24 固定小数点 1D/3D LUT に落とす処理をカバーします。

音は内蔵の DAW カーネルです：PolyBLEP アンチエイリアス発振器、ADSR の閉形式エンベロープ、4 つの感情プリセット、音階ライブラリと 12-TET、和音進行を扱う機能文法の状態機械と声部進行、アルペジエイター、ステップドラム、小節・拍グリッド。さらに手書き SMF パーサ、SFZ サンプラー、グラニュラー合成、物理モデリング、空間パンニング、エフェクトチェーン、マルチトラックミックス、ピーク制限。ビート / オンセット / FFT、AudioReactive ベイク、ラウドネス正規化に対応します。WAV 16/24/32 bit のバイト単位往復が可能です。音声側にはさらに 1 次元 E\* 表現系（`AudioExpr`）があり、合成・ミックス・空間化・エフェクトチェーンをカバーします。どんな音声でも出せます。

### 出力と接続

独自の PRMV コンテナ（v2/v3、v3 は v1/v2 を読める）と I/P フレームの時間符号化、water-filling レート制御と qpel サブピクセル動き推定を備え、実測で PSNR +2.577 dB、サイズ −21.6% です。コンテナとコーデックは FLAC / MKV / MP4 を自前実装し（サードパーティ crate ゼロ、再生可能な実ビットストリーム）、Metal 側は VideoToolbox で実ビットストリームを出します。MJPEG は既定から外れ、AVI / MP4 / MKV のマルチコンテナに対応します。他に EXR シーケンス、マルチプロセスのフレームファーム（中断再開可、並列 MD5 が直列 MD5 と等しい）、NLE の時間マッピングとキーフレームがあります。

接続口には MCP stdio の三ツール（`scene_check` / `render_submit` / `diagnose`）、ノード SDK（セマンティックバージョン交渉とサンプルノードパッケージ）、CLI（`render` / `preview` / `film` などのサブコマンド）、二段階プレビューの対話エディタ（Draft は幾何パターン、Real は低 spp、本番出力と同じソースでバイト一致、サブグラフ署名の差分付き）、Web コードビューポート（左にコード、右に画像、二段階切替、AI は外部 MCP 経由）、batch manifest の直積、三プラットフォームのハードウェアエンコーダ探索骨格（VideoToolbox / NVENC / VAAPI）があります。統一された映画記述は画面・音声・場・プローブ・AOV・操作状態を一等トラックとし、三つのモードが一つの状態木を共有します。以前途切れていた能力はすべて出片チェーンから呼べるようになり、映画の音声トラックは ffprobe で実在する非無音 PCM と検証されています。

脇には生成アート（流れ場、L システム、セルオートマトン、反応拡散、Mandelbrot、Voronoi、ベクター draw-on とチャート）と、決定論的なモック AI 推論層（絵コンテ、字幕、カラーヒント）があります。モデル重みはデータとして読み、積和演算は自前で書き、ML フレームワークは導入しません。さらにデジタルツイン（CSV / ボクセル場の取り込み、光熱・力変形の結合、プローブ、任意の部屋の音響 RIR）、合成データ（15 チャンネル AOV / G-Buffer、ドメインランダム化、データセットパイプライン、4K HEVC）、ゲーム（入力 / 状態機械 / リプレイ、破壊、ゲームプレイプリミティブ、動的ミックス、プレイ可能な Demo）、単一ファイル端末（1.49 MiB のオフライン HTML、注釈ツール、永続化）があります。

各能力の制限は[正直な境界](#boundaries)にあります。

<a id="quickstart"></a>
## 3 分で動かす

```bash
# 1. 単一ファイルのソースパッケージを取得し、SHA-256 を検証
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/prism-engine-v4.0.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/SHA256SUMS.txt
grep 'v4.0.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. パッケージに埋め込まれた展開スクリプトを取り出す（Node 18+ のみ、npm install 不要）
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v4.0.0-source.txt > unpack.cjs
node unpack.cjs                    # 1017 ファイルを復元

# 3. ビルドして全テストを実行
cargo test --workspace --release     # 5319 passed / 0 failed

# 4. 何も書かずに、まず映像を出す
cargo run -p prism-app --release     # 内蔵デモシーン
```

展開後は通常の Cargo workspace（`src/` 以下に 37 個の crate）で、以降は普通の Rust プロジェクトと同じです。初回ビルドには数分かかります。

> 最短ルート：手順 1 と 2 を飛ばし、配布元の完全なリポジトリで `cargo run -p prism-app --release` を実行するだけです。

<a id="one-scene"></a>
## シーンを書く

`.prism` はエンジンのシーン記述言語です。以下は完全にレンダリング可能な 3 秒のショットで、球体、マテリアル、周回カメラ、方向光源、長さ、グレーディング、出力仕様のすべてが同じテキストに書かれています。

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # フレーム列
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # 一発で完成映像
```

先頭行に `// prism-dsl 2` を書くと V3.0 フロントエンドに切り替わります。単一ファイル形態（アセットは内容ハッシュで固定）、`seed` と `finish` が一級フィールド、任意のパラメータを名前付きチャネルで時間方向に駆動できます。バージョンヘッダなし、または `// prism-dsl 1` なら v2 経路のまま、出力はバイト一致です。`render` はコンパイルしてフレームごとに評価し、コンテナへ直接符号化します。中間フレームはディスクに残しません。未対応ノードは黙って飛ばさず、明示的な `R5xxx` エラーを返します。

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="DSL からレンダリングしたタイトルフレーム">
  <sub>`examples/w2d_showcase.prism` の 10 フレーム目：3D 球体、テキストレイヤ、グレーディング、フェードトラックが同じタイムラインを共有しています。</sub>
</p>

<a id="rust-api"></a>
## あるいは Rust API だけ

DSL を書かずにライブラリを直接呼ぶこともできます。以下はヒーローイメージの骨格です。完全なシーンは 190 行で、[`docs/gallery/gallery.rs`](gallery/gallery.rs) を参照してください。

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
let params = RenderParams::new(256, 10);  // 1 ピクセル 256 サンプル、最大 10 バウンス

// 1 ピクセル：シーン、カメラ、サンプリング文脈、ピクセル座標、解像度、パラメータ
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` は純関数です。シーン、カメラ、サンプリング文脈、ピクセル座標を入力に、線形 RGB を返します。同じパラメータなら、どのスレッドから、どの順序で呼んでも結果はビット一致するので、並列レンダリングに同期は要りません。

<a id="internals"></a>
## 説明に値するいくつかの設計

以下はエンジン内部の基盤で、フォーマット対応とは関係ありません。

### 音声が同じタイムラインに載せられる理由

音声でできることは前の節を見てください。ここではその動作原理を説明します：

- **各関数はパラメータの純関数**：同じ楽譜を任意のシーク位置で再計算してもサンプル値はビット一致し、再生履歴に依存しない
- **AudioReactive はフレーム単位の純関数にベイクされる**：フレーム N は固定窓を読むので、フレーム飛ばし・逆再生・並列分割で結果が変わらない
- **ミックスはオフライン並列の線形代数**：マルチトラック加算とフェードとピーク制限、隠れた状態機械はない

> 境界：AAC / mp3 の符号化は自前実装しない（特許の経緯と工数）。外部 ffmpeg と連携する。

### 定義可能なカーネルレジストリ

エンジンの各ノード型は、「カーネル + 格子 + 双対」という三つ組の特殊解です。第三者は `registry!` で新しい特殊解を静的に登録でき、エンジンコアに手を入れません：

- 静的取り込み：マクロは定義側 crate 内で展開され、`inventory` と proc-macro を禁止して依存ゼロを保つ
- 登録時に三つの問い（カーネル形式 / 格子 / 双対）を検証し、欠ければ三段構成のエラーで拒否
- 公式の特殊解も自作の特殊解も同じレジストリを通り、実行時に区別されない
- 数学的には作用素方程式 `f = g + Kf` の六つの逆解法（厳密 / 確率 / 局所 / 正則化 / 反復 / スペクトル）に対応する。新機能の追加は三つ組の宣言であって、レンダリングループへのパッチではない

### GPU：三つのバックエンド、すべて実際に動作

| バックエンド | 状態 | 根拠 |
| --- | --- | --- |
| **Vulkan** | 実際に動作 | compute とレンダリングの二系統。lavapipe 上で動作し、出力は CPU 参照と**バイト単位で 0 差**。`is_available()` は compute ∧ render の二重セルフチェック。五段の wavefront パストレーサ（`render_wavefront_frame`、generate / extend / connect / shade / accumulate の各カーネル）はメガカーネルとピクセル単位 0 差、4 対 8 バウンスで PSNR 47.23 dB |
| **Metal** | 実際に動作 | macOS 26 Apple Paravirtual 上で compute とレンダリングが実際に dispatch し、CPU 参照とビット単位で照合 |
| **WebGPU** | 実際に動作 | SwiftShader + 有頭 Chromium 上で実際に動作し、CPU 参照と交叉照合；出片チェーンも使用可能 |

三つのバックエンドはいずれも実機で実際の compute と代表カーネルを走らせ、SKIP は禁止、反偽グリーン自己試験は維持されます。

<a id="engineering"></a>
## エンジニアリング上の判断

開発を貫くいくつかの判断：

- **サードパーティコード依存なし**：実行時もテストも依存はすべてリポジトリ内の `path` 依存。`build.rs` なし、ネイティブリンクなし、ビルド時にネットワークへアクセスしない。代わりに、形式・アルゴリズム・フォント・コーデックはすべてここで書く。
- **ビット単位で決定的な出力**：固定小数点 IDCT、固定サンプリング列、四次元の設定ハッシュ。同じ入力ならどのプラットフォームでも同じビット。
- **単一ファイル配布**：全ソースを一つの UTF-8 テキストにまとめ、`node unpack.cjs` で復元する。アップロードとダウンロードを一ファイルで済ませるため。
- **不正入力は明示的に拒否**：物理ステップ（XPBD / SPH / 毛髪 / カメラ軌道）は非有限または非正の値に対して構造化エラーを返す。場の結合の構築（`CoupledState::new`）は非有限の環境温度・照度／応力場を拒否（TW2008 / TW2009）。発散は `DivergenceDetector` が捕捉する。境界入力が黙って NaN を生むことはない。

決定性の検証：署名の閉包（パラメータを変えればキャッシュキーが必ず変わる）、バイトの不動点（USD / WAV の往復、EXR を公式 OpenEXR とビットストリーム比較）、パッケージの往復（二回パッケージして同じ SHA-256、展開時に全バイト比較）、テストの黄金値（許容差 1e-6、実測残差 4.53e-7）。CPU 側 SIMD は x86_64 AVX2 と aarch64 NEON をカバーし、スカラーフォールバックもあります。経路間のビット一致は必須条件です。GPU 側の wavefront 物理カーネルベンチマークは三つのバックエンドすべてで実際に動作します。v4.0.0 ソースパッケージの SHA-256 は `def1cd5324504065232f6da36ed9ece8006e12f191ab7467d02ec944ad8d8e95` です。

<a id="architecture"></a>
## アーキテクチャ

```mermaid
flowchart LR
    IN["入力<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["編成<br/>prism-dsl<br/>ノードグラフ · チャンネル · タイムライン"]
    DSL --> RT["評価<br/>2D ラスタ · 3D パストレーシング<br/>物理 · パーティクル · ジェネラティブ"]
    DSL --> AU["音声<br/>prism-audio<br/>合成 · 編曲 · ミックス"]
    RT --> FX["ポスト<br/>グレーディング · bloom · デノイズ · NPR"]
    FX --> OUT["出力<br/>PRMV · ffmpeg · EXR シーケンス"]
    AU --> OUT
```

37 個の crate を責務ごとに：

| 分類 | crate |
| --- | --- |
| コア | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| メディア I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| レンダリング | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` · `prism-v4render` |
| アニメーション / 生成 | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| テキスト / UI | `prism-text` · `prism-code` · `prism-app` |
| 応用 | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| 分野横断 / 出片 | `prism-twin` · `prism-synth` · `prism-game` · `prism-terminal` · `prism-webview-wasm` · `prism-film` |
| サイドカー（feature gate） | `prism-ffi-hwenc` |

展開後のディレクトリ構成：

| パス | 内容 |
| --- | --- |
| `src/` | 37 個の crate のソース（リポジトリ内では `crates/`、配布時に再構成） |
| パッケージ内 `Compliance/` | 依存ゼロ検証、第三者声明、アセット登録 |
| `开发者指南.md` | 開発者ガイド：導入 / アーキテクチャ / 数学カーネル / ゲート / 拡張 |
| `tools/` | ゲートとパッケージのスクリプト |
| `examples/` | `.prism` の例とノードパッケージ（`include_str!` で読むため、欠けるとビルドが通らない） |
| `.github/workflows/` | CI 設定 |

> 設計の正典（`docs/设计/`）は配布元の完全なリポジトリにのみ存在し、配布には含まれません。デモ crate `prism-anim-demo` も同様です。

<a id="build-test"></a>
## ビルドとゲート

```bash
cargo test --workspace --release      # 5319 passed / 0 failed / 0 ignored
cargo xtest                           # 同等のエイリアス
cargo test -p prism-core --release    # 単一 crate のスモークテスト

node tools/ghost_guard.mjs --check    # 幽霊書き込み防御：G1 重複定義 / G2 厳密な上位集合 / G3 最上位ドキュメント / G4 ビルド
node tools/hygiene_scan.mjs           # 衛生：残存する内部用語を file:line で列挙、ヒットで exit 1
node tools/compliance_check.mjs       # コンプライアンス自己点検：9/9 通過すること
node tools/compliance_check.mjs --self-test  # 反証：落ちることを確認し、判定基準の識別力を示す
node tools/pack_source_txt.mjs --verify      # パッケージと展開の往復をバイト単位で検証
```

- 全量：5319 passed / 0 failed / 0 ignored、292 のテスト区間、全コア並列（release）。
- CI は七つのジョブすべて緑：幽霊書き込み防御、ビルド + 全テスト、wasm32 ビルド、Node ホストテスト、DWA 相互運用チェック、WGSL 静的検査、macOS Metal 計算パイプライン。
- 衛生スキャンには依然ヒットが残ります。配布物のドキュメント層はクリア済みで、残りはソースコメントと配布対象外のリポジトリ内ファイルです。スクリプトは残存を見える形で一件ずつ片付けられるようにするもので、きれいなふりをするためではありません。

依存ゼロのゲートスクリプト四本（Node のみ）：幽霊書き込み防御（逆自己試験つき）、オープンソース衛生スキャン、コンプライアンス自己点検（9/9 通過と 8/8 の反証で落ちることを確認）、パッケージ往復検証。ゲートの結果は「通過」か「失敗」の二つだけです。

<a id="boundaries"></a>
## 正直な境界

現時点で明確に対応していない、または一部のみ対応している事項は次のとおりです：

- **DNG 圧縮**：`Compression=1/7/8`（32946 Deflate 含む）に対応しますが、実機カメラモデルはサンプルで未検証です。値 6/34892/34712/52546 は構造的に拒否されます。
- **mp3 / AAC**：デコードは外部 ffmpeg の探査経由、エンコードは自前実装しません。FLAC は自前実装済み（サードパーティ crate ゼロ、再生可能な実ビットストリーム）。ffmpeg を入れるか、WAV だけを使ってください。
- **2D ベクターパスの GPU ラスタライズ**：点灯済み。Vulkan SPIR-V と WebGPU/WGSL compute は同式で、CPU スキャンラインとバイト一致します。デバイスがなければ自動的に CPU へフォールバックします。3D 曲線プリミティブは既存の GPU スタック走査のまま、この項目の対象外です。
- **Metal**：macOS 26 Apple Paravirtual 上で compute とレンダリングが実際に動作し、CPU 参照とビット単位で照合しています。このバックエンドは Apple プラットフォームでのみ提供されます。
- **WebGPU**：SwiftShader + 有頭 Chromium 上で実際に動作し、CPU 参照と交叉照合、出片チェーンも使用可能です。WebGPU 対応のブラウザ環境が必要です。
- **ハードウェアエンコード**：三プラットフォームの探査骨格です。Metal VideoToolbox は実ビットストリームを出します。
- **GPU 高速化率**：正しさは lavapipe のみで検証しました。実 GPU の高速化率は測定せず、数値も書きません。lavapipe の数値は擬似値です。
- **衛生スキャン**：ソースコメントに既存のヒットがあり、一件ずつ整理します。スクリプトで追跡できます。

<a id="compliance"></a>
## コンプライアンス

サードパーティコード依存はゼロで、自己点検で検証しています：

- **C1 サードパーティコード依存ゼロ**：実行時とテストの依存はすべてリポジトリ内の `path` 依存。`build.rs` なし、ネイティブリンク指令なし。`Cargo.lock` はリポジトリ内パッケージのみ。
- **C2 アセット登録の完備**：5 件のアセットの主表項目が揃っています。フォントは SIL OFL 1.1 で配布し、ライセンス全文を `src/prism-text/font_data/LICENSE` に同梱。
- **C3 第三者帰属表示**：`Compliance/THIRD-PARTY-NOTICES.md` がデータ資産とコード依存を明確に区別します。

Apache License 2.0。[`LICENSE`](../LICENSE) を参照してください。再配布時は `Compliance/` 以下の帰属表示とアセット登録を保持してください。

<p align="center">
  <sub>ヒーローイメージと DSL のスクリーンショットはどちらもエンジン自身がレンダリングしたものです。パラメータは図注と <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a> にあります。</sub>
</p>
