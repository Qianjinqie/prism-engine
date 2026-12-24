<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">프로시저럴 미디어 엔진</h3>

<p align="center">
  <sub>디코드 · 조판 · 패스트레이싱 · 물리 시뮬레이션 · 오디오 합성 · 인코딩 &nbsp;|&nbsp; 스틸 · 시퀀스 · 완성 컷</sub>
</p>

<p align="center">
  <a href="../README.md">中文</a>
  · <a href="README.en.md">English</a>
  · <a href="README.de.md">Deutsch</a>
  · <a href="README.es.md">Español</a>
  · <a href="README.fr.md">Français</a>
  · <a href="README.ja.md">日本語</a>
  · <b><a href="README.ko.md">한국어</a></b>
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
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Prism Engine이 렌더링한 정물">
</p>

<p align="center">
  <sub>목업이 아니라 엔진 출력입니다: 1200×675 · 256 spp · 패스 트레이싱 + 물리 기반 BSDF + ACES 톤 매핑. 장면 소스는 <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>1017</b> 파일 · <b>37</b> crate · <b>41.1만</b> 줄의 Rust · <b>5319</b> 테스트 · <b>25.09 MiB</b> 단일 파일</sub>
</p>

<!-- TOC-START -->
<details>
<summary>목차</summary>

- [엔진이 할 수 있는 일](#capabilities)
- [3분 만에 실행하기](#quickstart)
- [장면 쓰기](#one-scene)
- [또는 Rust API만](#rust-api)
- [설명할 만한 몇 가지 설계](#internals)
- [엔지니어링 선택](#engineering)
- [아키텍처](#architecture)
- [빌드와 게이트](#build-test)
- [정직한 경계](#boundaries)
- [컴플라이언스](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## 엔진이 할 수 있는 일

Prism Engine은 디코드, 조판, 패스트레이싱, 물리 시뮬레이션, 오디오 합성, 완성 컷 인코딩을 하나의 파이프라인으로 엮습니다. `.prism` 장면 기술을 넣거나 Rust에서 호출하면, 출력은 스틸·프레임 시퀀스·완성 컷입니다.

스틸과 영상은 같은 장면 기술에서 나옵니다. 한 순간을 멈추면 스틸이고, 타임라인을 따라 진행하며 기록하면 영상입니다. 둘은 같은 평가 경로를 씁니다.

아래는 공정별 안내입니다. 전체 목록은 소스에 있습니다.

### 읽기

비트맵: PNG(8/16 bit, 필터 역연산), 베이스라인 JPEG(고정소수점 IDCT, 플랫폼 간 비트 일치), EXR(읽기/쓰기, 압축 패밀리, DWA), 카메라 RAW, 프레임 단위 GIF와 APNG. 소리는 WAV를 읽습니다.

장면 형식은 glTF, OBJ, USDA를 다루고, USD 바이너리 `.usdc`와 `.usdz`도 디코드할 수 있습니다. 내보내기 쓰기 측도 glTF / OBJ / USD를 다루며 왕복 무손실입니다. MaterialX 노드 그래프는 21종 노드, 45개 별칭, 17개 BSDF 슬롯을 읽습니다. 폰트는 TTF/OTF로 읽고 "내장 → 사용자 → 다국어 시드 서브셋 → 수학 기호"의 4단계로 폴백합니다.

### 조판과 그리기

조판은 OpenType 파싱, GSUB/GPOS 셰이핑, UAX #9 양방향, 아랍어 네 형태, 세로쓰기를 다룹니다. 수식 조판은 위/아래 첨자, 분수, 근호, 행렬, 대형 연산자를 지원합니다. DSL은 v1/v2를 트리플 그래프로 컴파일합니다. 그 위에 다섯 가지 고수준 컴비네이터(타이틀 / 로어서드 / 분할 화면 / 켄 번스 / 장면 간 모프)가 있고, 네 가지 전환과 모프가 더 있어 모두 임의 시점에서 샘플링할 수 있습니다.

렌더링은 물리 BSDF를 쓰는 패스트레이싱입니다: 확산, 거울, 유리, 금속, 표면하 산란. 유리와 금속은 확률적 역변환(노이만 급수 몬테카를로)을 씁니다. 볼륨은 Woodcock 이질 모델을 씁니다. 렌더링 측에는 스펙트럼 렌더링, SVGF-OIDN 디노이즈, 픽셀 단위 적응 샘플링, 물리 카메라와 왜곡 / flare, ACEScg, NPR 스타일 프리셋이 있어 롱테일 판정도 출편 체인에서 도달할 수 있습니다.

교차는 두 경로로 이루어집니다. 구, 원기둥, 원뿔, 토러스, 회전체는 해석해를 쓰고 4차 방정식은 Ferrari의 폐형식으로 풉니다. GPU에서는 현 높이 허용 오차 삼각화와 SAH-BVH로 바뀌며 네 프리미티브 모두 차이가 0입니다. 삼각 메시는 SAH-BVH와 안정 정렬로 결정적으로 구축됩니다. 메시는 SDF로 베이크해 불리언, 영역 변형, 정확한 충돌에도 쓸 수 있습니다.

텍스처 파이프라인은 UV, 바이리니어·트라이리니어 필터, 7단계 mip, 노멀·러프니스 맵, sRGB 디코드를 다룹니다. 조명은 HDR 환경광과 IBL 중요도 샘플링, MIS입니다. 그 밖에 지오메트리 인스턴싱(112 B 인스턴스 슬롯과 공유 로컬 BLAS), Catmull-Clark 서브디비전과 디스플레이스먼트, 픽셀 단위 적응 샘플링, 다중 영역 참여 매질(서로소 영역과 우선순위 전순서), 모발 가닥 지오메트리와 Marschner 샘플링이 있습니다.

표현 계층은 10개의 픽셀 블라인드 프리미티브(`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, 선택적으로 `func_φ`)로 임의의 적분 가능한 필름을 서술합니다. 프리미티브는 전함수이며 잘라내지 않고 임의로 중첩할 수 있고, `Track::Field`를 일반 출구로 L¹ 아래에서 완전합니다. 그 위에 19개의 바로 쓰는 고수준 블록(수학 해설, 감정 단편, 3D, 데이터 시각화, 모션 그래픽)이 있어 일상 수요의 약 99%를 덮습니다. Track 종류를 늘리려면 `register_track!` 선언표를 쓰는데, 바꿀 곳 다섯 곳을 한 곳으로 모으고 컴파일 시점에 빠짐없는지 검사합니다. `Viewport` / `GroupTrack`은 중첩 재귀 합성을 지원하고, 필드 평가 컨텍스트에는 이제 연속 시간과 해상도가 들어 있습니다. 근사 측에는 유리 근사(전함수 나눗셈), 스펙트럼 기법(sin / cos / exp), 웨이블릿(Haar), 다항식 최적화(Cheb 기저 변환)가 있어 Padé 극점족은 정확히 재구성되고 해석족은 지수 수렴하며 Cheb 기저 변환은 오차를 실측으로 크게 줄입니다. 수학 증명 문서도 있습니다. 지오메트리 쪽에는 marching squares 등고선, 절차적 icosphere, 3D 카메라, scale_ruler / gauge / board3d에 더해 3D 모델링 동사 세트(extrude / bevel / inset / loopcut / knife / bridge, decimate / remesh, 골격 스키닝, Bezier / NURBS / loft)와 35+ 블록 레지스트리가 있습니다. 3D 완전성은 구성 능력 명제이며 근사론이 아닙니다.

### 움직임

강체, 연체, 천, 관절, 유체, 파괴는 하나의 XPBD 솔버를 공유합니다. 본질적으로 같은 제약 투영 루프의 여섯 파라미터 세트입니다. 그 밖에 FLIP 연기, 파티클(AudioReactive 포함), 머리카락 제약과 셰이딩, 유동장, L 시스템, 세포 오토마타, 반응-확산, 프랙털, Voronoi, 그리고 스프링 해석해와 키프레임이 있습니다.

### 그레이딩과 소리

세컨더리 그레이딩은 HSL 선택과 RGB 커브를 씁니다. cinematic, film, anime 프리셋이 있고 초안 / 표준 / 영화 세 단계 각각에 파라미터가 있습니다. blur, bloom, 비네트, 색수차, sharpen, glitch, dissolve 외에 할레이션, 픽셀 영역에서 유도한 두 스케일 필름 그레인, 삼중 디노이저가 있습니다. NPR은 toon, watercolor, halftone, oil 네 가지 스타일 프리셋을 제공합니다. 컬러 매니지먼트는 PQ / HLG 전달 함수, 리니어 sRGB ↔ ACEScg, ACES 출력 변환, config.ocio를 Q24 고정소수점 1D/3D LUT로 만드는 것을 다룹니다.

소리는 내장 DAW 커널입니다: PolyBLEP 안티에일리어싱 오실레이터, ADSR 폐형 엔벨로프, 4가지 무드 프리셋, 음계 라이브러리와 12-TET, 화성 진행을 위한 기능문법 상태기계와 성부 진행, 아르페지에이터, 스텝 드럼 머신, 마디·박 그리드. 또한 직접 작성한 SMF 파서, SFZ 샘플러, 그래뉼러 합성, 물리 모델링, 공간 패닝, 이펙트 체인, 멀티트랙 믹싱, 피크 제한이 있습니다. 비트 / 온셋 / FFT, AudioReactive 베이크, 라우드니스 정규화를 지원합니다. WAV 16/24/32 bit 바이트 단위 왕복이 가능합니다. 오디오 측에는 1차원 E\* 표현 체계(`AudioExpr`)가 있어 합성, 믹싱, 공간화, 이펙트 체인을 다룹니다. 어떤 오디오든 낼 수 있습니다.

### 출력과 연결

자체 PRMV 컨테이너(v2/v3, v3는 v1/v2를 읽음)와 I/P 프레임 시간 부호화, water-filling 레이트 제어와 qpel 서브픽셀 움직임 추정을 갖췄고, 실측 PSNR +2.577 dB, 크기 −21.6%입니다. 컨테이너와 코덱은 FLAC / MKV / MP4를 자체 구현했고(제3자 crate 0, 재생 가능한 실제 비트스트림), Metal 측은 VideoToolbox로 실제 비트스트림을 냅니다. MJPEG는 기본에서 물러났고 AVI / MP4 / MKV 다중 컨테이너를 지원합니다. EXR 시퀀스, 멀티프로세스 프레임 팜(중단 재개 가능, 병렬 MD5 == 직렬 MD5), NLE 시간 매핑과 키프레임도 있습니다.

연결 지점에는 MCP stdio 세 도구(`scene_check` / `render_submit` / `diagnose`), 노드 SDK(시맨틱 버전 협상과 예제 노드 패키지), CLI(`render` / `preview` / `film` 등 하위 명령), 두 단계 미리보기 대화형 에디터(Draft 기하 패턴, Real 저 spp, 최종 출력과 같은 소스·바이트 일치, 서브그래프 서명 증분 포함), Web 코드 뷰포트(왼쪽 코드, 오른쪽 영상, 두 단계 전환, AI는 외부 MCP 경유), batch manifest 카티션 곱, 세 플랫폼 하드웨어 인코더 탐지 골격(VideoToolbox / NVENC / VAAPI)이 있습니다. 통합 필름 서술은 화면, 오디오, 장, 프로브, AOV, 상호작용 상태를 1급 트랙으로 두고 세 모드가 한 상태 트리를 공유합니다. 이전에 끊겨 있던 능력은 모두 출편 체인에서 호출할 수 있고, 필름의 오디오 트랙은 ffprobe로 실제 비무음 PCM임을 검증했습니다.

곁에는 생성 예술(유동장, L 시스템, 세포 오토마타, 반응-확산, Mandelbrot, Voronoi, 벡터 draw-on과 차트)과 결정론적 mock AI 추론 계층(스토리보드, 자막, 색상 힌트)이 있습니다. 모델 가중치는 데이터로 읽고 곱셈-덧셈은 직접 작성하며 ML 프레임워크는 쓰지 않습니다. 또한 디지털 트윈(CSV / 복셀장 가져오기, 광열·력 변형 결합, 프로브, 임의 방 음향 RIR), 합성 데이터(15채널 AOV / G-Buffer, 도메인 무작위화, 데이터셋 파이프라인, 4K HEVC), 게임(입력 / 상태기계 / 리플레이, 파괴, 게임플레이 원어, 동적 믹싱, 플레이 가능한 Demo), 단일 파일 터미널(1.49 MiB 오프라인 HTML, 주석 도구, 영속화)이 있습니다.

각 능력의 한계는 [정직한 경계](#boundaries)에 있습니다.

<a id="quickstart"></a>
## 3분 만에 실행하기

```bash
# 1. 단일 파일 소스 패키지를 받고 SHA-256 검증
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/prism-engine-v4.0.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/SHA256SUMS.txt
grep 'v4.0.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. 패키지에 들어 있는 언팩 스크립트 추출 (Node 18+ 만 필요, npm install 불필요)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v4.0.0-source.txt > unpack.cjs
node unpack.cjs                    # 1017개 파일 복원

# 3. 빌드하고 전체 테스트 실행
cargo test --workspace --release     # 5319 passed / 0 failed

# 4. 아무것도 쓰지 말고, 먼저 영상을 봅니다
cargo run -p prism-app --release     # 내장 데모 장면
```

복원 결과는 평범한 Cargo workspace(`src/` 아래 37개 crate)이며, 이후에는 일반 Rust 프로젝트와 같습니다. 첫 빌드에는 몇 분이 걸립니다.

> 가장 짧은 길: 1, 2단계를 건너뛰고 배포자의 전체 저장소에서 `cargo run -p prism-app --release`만 실행하면 됩니다.

<a id="one-scene"></a>
## 장면 쓰기

`.prism`은 엔진의 장면 서술 언어입니다. 아래는 완전히 렌더링 가능한 3초 장면으로, 구체, 재질, 궤도 카메라, 방향광, 길이, 그레이딩, 출력 사양이 모두 한 텍스트에 들어 있습니다.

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # 프레임 시퀀스
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # 한 번에 완성 영상
```

첫 줄에 `// prism-dsl 2`를 쓰면 V3.0 프런트엔드로 전환됩니다. 단일 파일 형태(에셋은 내용 해시로 고정), `seed`와 `finish`는 1급 필드, 모든 파라미터를 이름 있는 채널로 시간에 따라 구동할 수 있습니다. 버전 헤더가 없거나 `// prism-dsl 1`이면 v2 경로를 그대로 쓰며 출력은 바이트 단위로 동일합니다. `render`는 컴파일 후 프레임별로 평가해 컨테이너에 바로 인코딩하며, 중간 프레임을 디스크에 남기지 않습니다. 지원하지 않는 노드는 조용히 건너뛰지 않고 명시적인 `R5xxx` 오류를 냅니다.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="DSL로 렌더링한 타이틀 프레임">
  <sub>`examples/w2d_showcase.prism`의 10번째 프레임: 3D 구체, 텍스트 레이어, 그레이딩, 페이드 트랙이 하나의 타임라인을 공유합니다.</sub>
</p>

<a id="rust-api"></a>
## 또는 Rust API만

DSL을 쓰지 않고 라이브러리를 직접 호출할 수 있습니다. 아래는 히어로 이미지의 골격입니다. 전체 장면은 190줄이며 [`docs/gallery/gallery.rs`](gallery/gallery.rs)를 참고하세요.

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
    Vec3::new(0.0, 1.2, 4.8),   // 시점
    Vec3::new(0.0, 0.72, 0.0),  // 바라보는 점
    Vec3::new(0.0, 1.0, 0.0),   // 위쪽
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 픽셀당 256 샘플, 최대 10회 바운스

// 단일 픽셀: 장면, 카메라, 샘플링 컨텍스트, 픽셀 좌표, 해상도, 파라미터
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel`은 순수 함수입니다. 장면, 카메라, 샘플링 컨텍스트, 픽셀 좌표를 받아 선형 RGB를 돌려줍니다. 같은 파라미터라면 어느 스레드에서, 어떤 순서로 호출해도 결과 비트가 같으므로 병렬 렌더링에 동기화가 필요 없습니다.

<a id="internals"></a>
## 설명할 만한 몇 가지 설계

다음은 엔진 내부의 기반이며 포맷 지원과는 무관합니다.

### 오디오가 같은 타임라인에 올라갈 수 있는 이유

오디오로 할 수 있는 일은 앞 절에 있습니다. 여기서는 그 동작 방식을 설명합니다:

- **각 함수는 파라미터의 순수 함수**: 같은 악보를 임의의 시크 위치에서 다시 계산해도 샘플 값은 비트 단위로 일치하며 재생 이력에 의존하지 않는다
- **AudioReactive는 프레임 단위 순수 함수로 베이크된다**: 프레임 N은 고정 창을 읽으므로 프레임 건너뛰기, 역재생, 병렬 분할이 결과를 바꾸지 않는다
- **믹싱은 오프라인 병렬 선형대수**: 멀티트랙 합산과 페이드와 피크 제한, 숨은 상태기계가 없다

> 경계: AAC / mp3 인코딩은 직접 구현하지 않는다(특허 이력 + 공수). 외부 ffmpeg와 연동한다.

### 정의 가능한 커널 레지스트리

엔진의 각 노드 타입은 "커널 + 격자 + 쌍대" 삼중항의 특수해입니다. 서드파티는 `registry!`로 새 특수해를 정적으로 등록할 수 있고 엔진 코어를 건드리지 않습니다:

- 정적 포함: 매크로가 정의 crate 안에서 전개되며, `inventory`와 proc-macro를 금지해 의존성 제로를 유지
- 등록 시 세 가지 질문(커널 형식 / 격자 / 쌍대)을 검증하고, 답이 빠지면 세 단락 오류로 거부
- 공식 특수해와 사용자 특수해가 같은 레지스트리를 지나며 런타임에 구분되지 않음
- 수학적으로는 작용소 방정식 `f = g + Kf`의 여섯 가지 역해법(정확 / 확률 / 국소 / 정규화 / 반복 / 스펙트럼)에 대응한다. 새 기능 추가는 삼중항 선언이지 렌더 루프에 대한 패치가 아니다

### GPU: 세 백엔드, 모두 실제 동작

| 백엔드 | 상태 | 근거 |
| --- | --- | --- |
| **Vulkan** | 실제 동작 | compute + 렌더 이중 파이프라인. lavapipe 위에서 동작하며 출력이 CPU 참조와 **바이트 단위 0 차이**. `is_available()`은 compute ∧ render 이중 자체 점검. 5단계 wavefront 패스트레이서(`render_wavefront_frame`, generate / extend / connect / shade / accumulate 커널)는 메가커널과 픽셀 단위 0 차이, 4 대 8 바운스에서 PSNR 47.23 dB |
| **Metal** | 실제 동작 | macOS 26 Apple Paravirtual에서 compute + 렌더가 실제 dispatch되고 CPU 참조와 비트 단위로 판정 |
| **WebGPU** | 실제 동작 | SwiftShader + 유헤드 Chromium에서 실제 동작하며 CPU 참조와 교차 판정, 출편 체인 사용 가능 |

세 백엔드 모두 실기에서 실제 compute와 대표 커널을 돌리며 SKIP는 금지되고 반가짜초록 자체 점검은 유지됩니다.

<a id="engineering"></a>
## 엔지니어링 선택

개발을 관통하는 몇 가지 선택:

- **서드파티 코드 의존성 없음**: 런타임과 테스트 의존성은 모두 저장소 내 `path` 의존성입니다. `build.rs` 없음, 네이티브 링크 없음, 빌드 시 네트워크에 접근하지 않습니다. 대가는 모든 형식·알고리즘·폰트·코덱을 여기서 직접 쓰는 것.
- **비트 단위 결정적 출력**: 고정소수점 IDCT, 고정 샘플링 시퀀스, 4차원 설정 해시. 같은 입력이면 어느 플랫폼에서든 같은 비트.
- **단일 파일 배포**: 전체 소스를 하나의 UTF-8 텍스트로 합치고 `node unpack.cjs`로 복원합니다. 업로드와 다운로드를 파일 하나로 끝내기 위함입니다.
- **잘못된 입력은 명시적으로 거부**: 물리 스텝(XPBD / SPH / 모발 / 카메라 궤적)은 비유한 또는 비양수 값에 구조화된 오류를 반환합니다. 장 결합 생성(`CoupledState::new`)은 비유한 환경 온도 및 조도/응력 장을 거부합니다(TW2008 / TW2009). 발산은 `DivergenceDetector`가 포착합니다. 경계 입력이 조용히 NaN을 만들지 않습니다.

결정성 검증: 서명 폐포(파라미터를 바꾸면 캐시 키가 반드시 바뀜), 바이트 고정점(USD / WAV 왕복, EXR을 공식 OpenEXR과 비트스트림 대조), 패키징 왕복(두 번 패키징해 같은 SHA-256, 압축 해제 시 모든 바이트 비교), 테스트 황금값(허용 오차 1e-6, 실측 잔차 4.53e-7). CPU 측 SIMD는 x86_64 AVX2와 aarch64 NEON을 다루고 스칼라 폴백도 있으며 경로 간 비트 일치가 필수입니다. GPU 측 wavefront 물리 커널 벤치마크는 세 백엔드 모두에서 실제로 동작합니다. v4.0.0 소스 패키지의 SHA-256은 `def1cd5324504065232f6da36ed9ece8006e12f191ab7467d02ec944ad8d8e95`입니다.

<a id="architecture"></a>
## 아키텍처

```mermaid
flowchart LR
    IN["입력<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["편성<br/>prism-dsl<br/>노드 그래프 · 채널 · 타임라인"]
    DSL --> RT["평가<br/>2D 래스터 · 3D 패스 트레이싱<br/>물리 · 파티클 · 제너러티브"]
    DSL --> AU["오디오<br/>prism-audio<br/>합성 · 편곡 · 믹싱"]
    RT --> FX["후처리<br/>그레이딩 · bloom · 디노이즈 · NPR"]
    FX --> OUT["출력<br/>PRMV · ffmpeg · EXR 시퀀스"]
    AU --> OUT
```

37개 crate를 책임별로:

| 분류 | crate |
| --- | --- |
| 코어 | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| 미디어 I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| 렌더링 | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` · `prism-v4render` |
| 애니메이션 / 생성 | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| 텍스트 / UI | `prism-text` · `prism-code` · `prism-app` |
| 고급 | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| 분야 간 / 출편 | `prism-twin` · `prism-synth` · `prism-game` · `prism-terminal` · `prism-webview-wasm` · `prism-film` |
| 사이드카(feature gate) | `prism-ffi-hwenc` |

언팩 후 디렉터리 구조:

| 경로 | 내용 |
| --- | --- |
| `src/` | 37개 crate 소스(저장소에서는 `crates/`, 배포 시 재구성) |
| 패키지 내 `Compliance/` | 의존성 제로 검증, 서드파티 고지, 에셋 등록 |
| `开发者指南.md` | 개발자 가이드: 시작 / 아키텍처 / 수학 커널 / 게이트 / 확장 |
| `tools/` | 게이트와 패키징 스크립트 |
| `examples/` | `.prism` 예제와 노드 패키지(`include_str!`로 읽으므로 없으면 빌드 실패) |
| `.github/workflows/` | CI 설정 |

> 설계 정본(`docs/设计/`)은 배포자의 전체 저장소에만 있으며 배포에는 포함되지 않습니다. 데모 crate `prism-anim-demo`도 마찬가지입니다.

<a id="build-test"></a>
## 빌드와 게이트

```bash
cargo test --workspace --release      # 5319 passed / 0 failed / 0 ignored
cargo xtest                           # 동등한 별칭
cargo test -p prism-core --release    # 단일 crate 스모크 테스트

node tools/ghost_guard.mjs --check    # 유령 쓰기 방어: G1 중복 정의 / G2 엄격한 상위 집합 / G3 최상위 문서 / G4 빌드
node tools/hygiene_scan.mjs           # 위생: 남은 내부 용어를 file:line으로 나열, 적중 시 exit 1
node tools/compliance_check.mjs       # 컴플라이언스 자체 점검: 9/9 통과해야 함
node tools/compliance_check.mjs --self-test  # 반증: 실패해야 하며, 판정 기준의 판별력을 보여줌
node tools/pack_source_txt.mjs --verify      # 패키징과 언팩 왕복을 바이트 단위로 검증
```

- 전체: 5319 passed / 0 failed / 0 ignored, 292개 테스트 구간, 전 코어 병렬(release).
- CI는 일곱 job 모두 녹색: 유령 쓰기 방어, 빌드 + 전체 테스트, wasm32 빌드, Node 호스트 테스트, DWA 상호 운용 검사, WGSL 정적 검사, macOS Metal 계산 파이프라인.
- 위생 스캔에는 여전히 적중이 남아 있습니다. 배포 문서 층은 정리되었고, 나머지는 소스 주석과 배포 대상이 아닌 저장소 파일에 있습니다. 스크립트는 잔여물을 보이게 두고 하나씩 정리하기 위함이며, 깨끗한 척하기 위함이 아닙니다.

의존성 제로 게이트 스크립트 네 개(Node만 사용): 유령 쓰기 방어(역 자체 시험 포함), 오픈소스 위생 스캔, 컴플라이언스 자체 점검(9/9 통과 + 8/8 반증 판정), 패키지 왕복 검증. 게이트 결과는 "통과"와 "실패" 둘뿐입니다.

<a id="boundaries"></a>
## 정직한 경계

현재 명확히 지원하지 않거나 일부만 지원하는 항목은 다음과 같습니다:

- **DNG 압축**: `Compression=1/7/8`(32946 Deflate 포함)을 지원하지만 실제 카메라 모델은 샘플로 검증되지 않았습니다. 값 6/34892/34712/52546은 구조적으로 거부됩니다.
- **mp3 / AAC**: 디코딩은 외부 ffmpeg 탐색을 거치고, 인코딩은 직접 구현하지 않습니다. FLAC는 자체 구현했습니다(제3자 crate 0, 재생 가능한 실제 비트스트림). ffmpeg를 설치하거나 WAV만 쓰세요.
- **2D 벡터 패스 GPU 래스터화**: 점등됨. Vulkan SPIR-V와 WebGPU/WGSL compute가 같은 식이며 CPU 스캔라인과 바이트 일치합니다. 장치가 없으면 자동으로 CPU에 폴백합니다. 3D 곡선 프리미티브는 기존 GPU 스택 순회를 유지하며 이 항목의 범위 밖입니다.
- **Metal**: macOS 26 Apple Paravirtual에서 compute + 렌더가 실제 동작하며 CPU 참조와 비트 단위로 판정합니다. 이 백엔드는 Apple 플랫폼에서만 제공됩니다.
- **WebGPU**: SwiftShader + 유헤드 Chromium에서 실제 동작하며 CPU 참조와 교차 판정, 출편 체인 사용 가능입니다. WebGPU 지원 브라우저 환경이 필요합니다.
- **하드웨어 인코딩**: 세 플랫폼 탐색 골격입니다. Metal VideoToolbox는 실제 비트스트림을 냅니다.
- **GPU 가속비**: 정확성은 lavapipe에서만 검증했습니다. 실 GPU 가속비는 측정하지 않으며 수치도 쓰지 않습니다. lavapipe 수치는 의사값입니다.
- **위생 스캔**: 소스 주석에 기존 적중이 있어 하나씩 정리하며, 스크립트가 추적합니다.

<a id="compliance"></a>
## 컴플라이언스

서드파티 코드 의존성은 제로이며, 자체 점검으로 검증합니다:

- **C1 서드파티 코드 의존성 제로**: 런타임과 테스트 의존성은 모두 저장소 내 `path` 의존성. `build.rs` 없음, 네이티브 링크 지시 없음. `Cargo.lock`은 저장소 내 패키지만 포함.
- **C2 에셋 등록 완비**: 5개 에셋의 주표 항목이 모두 채워져 있습니다. 폰트는 SIL OFL 1.1로 배포하며 라이선스 전문을 `src/prism-text/font_data/LICENSE`에 동봉.
- **C3 서드파티 귀속 고지**: `Compliance/THIRD-PARTY-NOTICES.md`가 데이터 자산과 코드 의존성을 명확히 구분.

Apache License 2.0, [`LICENSE`](../LICENSE)를 참고하세요. 재배포 시 `Compliance/` 아래의 귀속 고지와 에셋 등록을 유지해 주세요.

<p align="center">
  <sub>히어로 이미지와 DSL 스크린샷은 모두 엔진 자체가 렌더링한 것입니다. 파라미터는 그림 설명과 <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>에 있습니다.</sub>
</p>
