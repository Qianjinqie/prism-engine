<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">프로시저럴 미디어 엔진</h3>

<p align="center">
  <sub>디코드 · 조판 · 패스트레이싱 · 물리 시뮬레이션 · 오디오 합성 · 인코딩 | 스틸 · 시퀀스 · 완성 컷 | CPU + Vulkan</sub>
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
  <img src="https://img.shields.io/badge/crates-30-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v3.5.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Prism Engine 이 렌더링한 정물">
</p>

<p align="center">
  <sub>모의 이미지가 아니라 엔진 출력입니다: 1200×675 · 256 spp · 패스트레이싱 + 물리 BSDF + ACES 톤 매핑. 장면 소스: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a></sub>
</p>

<p align="center">
  <sub><b>875</b>개 파일 &nbsp;·&nbsp; <b>30</b>개 crate &nbsp;·&nbsp; <b>37.6만</b> 줄 Rust &nbsp;·&nbsp; <b>5016</b>개 테스트 &nbsp;·&nbsp; <b>23.74 MiB</b> 단일 파일</sub>
</p>

<!-- TOC-START -->
<details>
<summary>목차</summary>

- [엔진이 하는 일](#capabilities)
- [3분 안에 실행하기](#quickstart)
- [장면 작성하기](#one-scene)
- [또는 Rust API만 사용하기](#rust-api)
- [설명이 필요한 설계](#internals)
- [엔지니어링 선택](#engineering)
- [아키텍처](#architecture)
- [빌드와 게이트](#build-test)
- [정직한 한계](#boundaries)
- [컴플라이언스와 라이선스](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## 엔진이 하는 일

Prism Engine은 디코딩, 조판, 패스트레이싱, 물리 시뮬레이션, 오디오 합성, 최종 인코딩을 하나의 파이프라인에 담았다. `.prism` 장면 파일이나 Rust 호출을 넣으면 스틸, 프레임 시퀀스, 완성 컷 중 하나를 출력한다.

스틸과 비디오는 같은 장면 설명에서 나온다. 한 순간을 멈추면 스틸이 되고, 타임라인을 따라 진행하며 기록하면 비디오가 된다. 둘은 같은 평가 경로를 거친다.

아래는 단계별로 나열한 것이다. 전체 목록은 소스 코드에 있다.

### 읽기

비트맵은 PNG(8/16비트, 필터 역연산), 베이스라인 JPEG(고정소수점 IDCT, 플랫폼 간 비트 단위 일치), EXR(읽기와 쓰기, 압축 계열, DWA), 카메라 RAW, 그리고 GIF/APNG를 프레임 단위로 다룬다. 오디오는 WAV를 읽는다.

장면 형식은 glTF, OBJ, USDA 가져오기와 USD 바이너리 형태인 .usdc, .usdz를 지원한다. MaterialX 노드 그래프는 21종의 노드, 45개의 별칭, 17개의 BSDF 슬롯을 다룬다. 폰트는 TTF/OTF를 "내장 → 사용자 → 다국어 서브셋 → 수학 기호"의 4단계 대체 체인으로 불러온다.

### 조판과 렌더링

조판은 OpenType 파싱, GSUB/GPOS 셰이핑, UAX #9 양방향 텍스트, 아라비아어 네 가지 형태, 세로쓰기를 다룬다. 수식은 위/아래첨자, 분수, 근호, 행렬, 대형 연산자를 지원한다. DSL v1과 v2는 삼중항 그래프로 컴파일된다. 그 위에 다섯 개의 combinator가 있다. 타이틀 카드, 로어 써드, 분할 화면, 켄 번즈, 장면 간 모프이다. 여기에 네 가지 전환과 morph가 더해져 어느 시점에서든 샘플링할 수 있다.

렌더링은 패스트레이싱과 물리 BSDF를 쓴다. 확산, 경면, 유리, 금속, subsurface를 지원하며 유리와 금속은 확률적 역산(노이만 급수 몬테카를로)으로 다룬다. 볼륨은 Woodcock 불균질 모델을 쓴다.

교차 판정은 두 갈래다. 구, 원통, 원뿔, 토러스, 회전 곡면은 해석해를 쓰고 4차 방정식은 Ferrari의 폐쇄형으로 푼다. GPU에서는 현 길이 허용오차 테셀레이션과 SAH-BVH로 바뀌며 네 기본 도형 모두 차이가 0이다. 삼각 메시는 SAH-BVH와 안정 정렬로 결정적인 구성을 보장한다. 메시는 SDF로 구워 불리언, 영역 변형, 정확한 충돌에 쓸 수도 있다.

텍스처 파이프라인은 UV, 쌍선형·삼선형 필터링, 7단계 mip, 법선·거칠기 맵, sRGB 디코딩을 다룬다. 조명은 HDR 환경에 IBL 중요도 샘플링과 MIS를 더한 것이다. 그 밖에 기하 인스턴싱(112B 인스턴스 슬롯과 공유 로컬 BLAS), Catmull-Clark 세분과 변위, 픽셀 단위 적응 샘플링, 영역을 나눈 참여 매질(배타 영역과 우선순위), 모발 곡선 기하와 Marschner 샘플링이 있다.

표현 계층은 10개의 픽셀 맹시 원시함수(`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, 선택적으로 `func_φ`)로 적분 가능한 모든 영화를 기술한다. 모두 전함수이며 잘리지 않고 자유롭게 중첩할 수 있고 `Track::Field`를 출구로 하며 L¹ 하에서 적분 가능한 영화에 대해 완전하다. 그 위에 다섯 영화 범주, 즉 수학 해설, 감정 단편, 3D, 데이터 시각화, 모션 그래픽스의 19개 조립 블록이 있다. 일상 수요의 약 99%를 이 블록으로 조립할 수 있다. Track 종류를 추가하려면 `register_track!` 선언 테이블을 쓰면 되는데, 수정 지점 5곳이 1곳으로 줄고 컴파일 시점에 빠짐없는지 검사한다. `Viewport`와 `GroupTrack`은 재귀적 중첩 합성을 허용하고, 필드 평가 문맥은 연속 시간과 해상도를 유지한다. 기하에는 marching squares 등고선, 절차적 icosphere, 3D 카메라, scale_ruler / gauge / board3d가 더해진다.

### 움직이기

강체, 연체, 천, 관절, 유체, 파괴는 하나의 XPBD 솔버를 공유한다. 같은 제약 투영 루프의 여섯 가지 매개변수 설정이다. 그 밖에 FLIP 연기, 입자 시스템(AudioReactive 포함), 모발 제약과 셰이딩, 흐름장, L-system, 셀룰러 오토마타, 반응-확산, 프랙털, Voronoi, 스프링 폐쇄해, 키프레임이 있다.

### 색과 소리

2차 그레이딩은 HSL 선택과 RGB 커브를 쓴다. cinematic, film, anime 프리셋이 있고 초안·표준·필름 세 단계마다 설정이 따로 있다. blur, bloom, 비네트, 색수차, sharpen, glitch, dissolve 밖에도 헤일레이션, 픽셀 영역에서 유도한 이중 배율 필름 그레인, 3-in-1 노이즈 제거가 있다. NPR은 toon, watercolor, halftone, oil 네 가지 스타일이다. 색 관리에는 PQ/HLG 전달 함수, 리니어 sRGB와 ACEScg의 양방향 변환, ACES 출력 변환, config.ocio를 Q24 고정소수점 1D/3D LUT로 만드는 것이 포함된다.

소리는 내장 DAW 커널이다. PolyBLEP 안티에일리어싱 발진기, 폐쇄형 ADSR 엔벨로프, 4개 무드 프리셋, 12-TET 음계 라이브러리, 기능 문법 상태 기계와 성부 진행으로 코드 진행을 다루는 부분, 아르페지에이터, 스텝 드럼 머신, 마디·박자 그리드. 여기에 손으로 작성한 SMF 파싱, SFZ 샘플러, 그래뉼라 합성, 물리 모델링, 공간 음상, 이펙트 체인, 멀트트랙 믹싱, 피크 안전 리미터가 있다. 비트·온셋·FFT 분석, AudioReactive 베이킹, 음량 정규화도 지원한다. WAV 16/24/32비트는 바이트 단위로 왕복한다.

### 출력과 연결

전용 PRMV 컨테이너(v2와 v3, v3은 v1/v2를 읽음)가 I/P 프레임 시간 코딩, water-filling 레이트 제어, qpel 서브픽셀 움직임 추정을 담는다. 실측 PSNR은 +2.577dB, 크기는 21.6% 줄었다. ffmpeg은 실행 시점에 탐지해서 있으면 stdin으로 H.264/HEVC에 넘기고 없으면 MJPEG로 대체한다. 그 밖에 MP4와 MJPEG 컨테이너, EXR 시퀀스, 재개 가능한 멀티프로세스 프레임 팜(병렬 MD5가 직렬 MD5와 같음), NLE 시간 매핑과 키프레임이 있다.

연결 지점은 MCP stdio 세 도구(`scene_check` / `render_submit` / `diagnose`), 시맨틱 버전 협상과 예제 노드 패킷이 있는 노드 SDK, CLI(`render` / `preview` 등), 두 단계 미리보기를 갖춘 대화형 편집기(Draft는 기하 패턴, Real은 낮은 spp이며 최종 프레임과 바이트 단위로 동일)와 부분 그래프 시그니처 증분, 배치 매니페스트 데카르트 곱, 3개 플랫폼의 하드웨어 인코더 탐지 뼈대(VideoToolbox / NVENC / VAAPI, 백엔드 미연결)이다.

곁가지에는 제네러티브 아트가 있다. 흐름장, L-system, 셀룰러 오토마타, 반응-확산, Mandelbrot, Voronoi, 벡터 draw-on, 차트. 그리고 결정론적 mock 추론 계층이 있어 스토리보드, 자막, 색 힌트를 다룬다. 모델 가중치는 데이터로 읽고 곱셈-덧셈 코드는 직접 작성했으며 ML 프레임워크는 넣지 않는다.

각 기능의 한계는 [정직한 한계](#boundaries)에 적어 두었다.

<a id="quickstart"></a>
## 3분 안에 실행하기

```bash
# 1. 단일 파일 소스 패키지를 받고 SHA-256 검증
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/prism-engine-v3.5.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/SHA256SUMS.txt
grep 'v3.5.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. 패키지에 내장된 압축 해제 스크립트 추출(Node 18+만 필요, npm install 불필요)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-source.txt > unpack.cjs
node unpack.cjs                    # 875개 파일 복원

# 3. 빌드하고 전체 테스트 실행
cargo test --workspace --release     # 5016 통과 / 0 실패

# 4. 아무것도 쓰지 말고 그저 렌더링 보기
cargo run -p prism-app --release     # 내장 데모 장면
```

결과물은 일반적인 Cargo 워크스페이스(`src/` 아래 30개 crate)이며 이후에는 보통의 Rust 프로젝트와 같다. 첫 빌드는 몇 분 걸린다.

> 가장 짧은 경로: 1, 2단계를 건너뛰고 배포자의 전체 저장소에서 `cargo run -p prism-app --release`를 실행한다.

<a id="one-scene"></a>
## 장면 작성하기

`.prism`은 엔진의 장면 기술 언어다. 아래는 완전해서 바로 렌더링할 수 있는 3초짜리 숏이다. 구, 재질, 궤도 카메라, 방향광, 길이, 그레이딩, 출력 사양이 한 텍스트에 들어 있다.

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

첫 줄에 `// prism-dsl 2`를 쓰면 V3.0 프런트엔드로 전환된다. 단일 파일 형태(자산은 내용 해시로 고정), `seed`와 `finish`가 일급 필드, 모든 매개변수를 이름 붙은 채널로 시간에 따라 구동할 수 있다. 버전 헤더가 없거나 `// prism-dsl 1`이면 v2 경로를 유지하며 결과는 바이트 단위로 동일하다. `render`는 컴파일한 뒤 프레임마다 평가하고 곧바로 컨테이너에 인코딩하므로 중간 프레임이 디스크에 남지 않는다. 지원하지 않는 노드는 명확한 `R5xxx` 오류를 내며 조용히 건너뛰지 않는다.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="DSL로 렌더링한 타이틀 프레임">
  <sub><code>examples/w2d_showcase.prism</code>의 10번째 프레임. 3D 구, 텍스트 레이어, 그레이딩, 페이드 트랙이 한 타임라인을 공유한다.</sub>
</p>

<a id="rust-api"></a>
## 또는 Rust API만 사용하기

DSL을 건너뛰고 라이브러리를 직접 호출해도 된다. 아래는 메인 이미지의 뼈대이며 전체 장면은 190줄이다. [`docs/gallery/gallery.rs`](gallery/gallery.rs)를 보라.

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
    Vec3::new(0.0, 0.72, 0.0),  // 주시점
    Vec3::new(0.0, 1.0, 0.0),   // 위쪽
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 픽셀당 256 샘플, 최대 10회 반사

// 한 픽셀: 장면, 카메라, 샘플링 문맥, 픽셀 좌표, 해상도, 매개변수
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel`은 순수 함수다. 장면, 카메라, 샘플링 문맥, 픽셀 좌표를 넣으면 리니어 RGB가 나온다. 같은 매개변수라면 어느 스레드에서 어떤 순서로 호출해도 비트가 같으므로 병렬 렌더링에 동기화가 필요 없다.

<a id="internals"></a>
## 설명이 필요한 설계

이 항목들은 형식 지원이 아니라 엔진 내부 기반이다.

### 오디오가 같은 타임라인에 붙을 수 있는 이유

오디오 기능은 위 절에 있다. 여기서는 그것이 어떻게 돌아가는지 말한다.

- **모든 함수는 매개변수의 순수 함수**: 같은 악보를 어느 탐색 위치에서 다시 계산해도 재생 이력에 의존하지 않고 비트 단위로 같은 샘플이 나온다
- **AudioReactive는 프레임 단위 순수 함수로 구워진다**: N번째 프레임은 고정 창을 읽으므로 프레임 건너뛰기, 역재생, 병렬 분할 모두 결과를 바꾸지 않는다
- **믹싱은 오프라인 병렬 선형대수**: 멀티트랙 합산, 페이드, 피크 안전 리미터이며 숨은 상태 기계가 없다

> 한계: AAC/mp3 인코딩은 자체 구현하지 않는다(특허 이력과 공수 때문). 외부 ffmpeg를 거친다.

### 정의 가능한 커널 레지스트리

엔진의 모든 노드 유형은 "커널 + 격자 + 쌍대" 삼중항의 특수해다. 서드파티는 `registry!`로 새 해를 정적으로 등록할 수 있으며 엔진 코어를 건드릴 필요가 없다.

- 정적 포함: 매크로를 정의한 crate 안에서 전개되고 `inventory`와 proc-macro는 금지되어 의존성이 0으로 유지된다
- 등록 시 세 가지 질문(커널 형식 / 격자 / 쌍대)을 검사하고 답이 부족하면 세 부분으로 된 오류로 거부한다
- 공식 해와 사용자 정의 해는 하나의 레지스트리를 공유하고 실행 시 구분되지 않는다
- 수학적으로 연산자 방정식 `f = g + Kf`의 여섯 가지 역산 전략(정확, 확률, 국소, 정규화, 반복, 스펙트럼)에 대응한다. 기능을 추가한다는 것은 삼중항을 선언하는 것이지 렌더 루프에 패치를 다는 것이 아니다

### GPU: 세 경로, 세 상태

| 백엔드 | 상태 | 근거 |
| --- | --- | --- |
| **Vulkan** | 실제로 동작 | compute와 레이트레이싱 파이프라인. Mesa의 lavapipe 소프트웨어 ICD에서는 GPU 없이 검증 가능. `render_scene` 출력은 CPU 참조와 비트 단위 동일(차이 0). `is_available()`은 compute와 render 이중 자체 검사. 또한 5단계 wavefront 패스트레이서(`render_wavefront_frame`, generate / extend / connect / shade / accumulate 다섯 커널)가 있어 소프트웨어 ICD에서 megakernel과 픽셀 단위 차이 0, 4회와 8회 반사 사이 PSNR 47.23dB. 출시 경로는 그대로이고 WebGPU 다리는 실행 중 샘플링하지 않았다 |
| **Metal** | 코드 준비됨(독립 Metal 백엔드 제공 없음, 점등 안 함), 실장비 미검증 | 동형 이식 완료(과거 자산), `is_available()`은 항상 false |
| **WebGPU** | 코드 준비됨(T1/T2/T3 녹색), 지원 범위는 여전히 Chrome과 Edge뿐. T3는 같은 wasm으로 두 장비에서 각각 19/19(둘 다 Chrome/Edge 브랜드가 아니므로 브랜드 항목은 보류) | 타당성 평가 완료(이식 4~6 인일), 렌더 경로는 T03에 반영. 실장비 19/19(4개 브라우저 환경 / 2대 장비) |

<a id="engineering"></a>
## 엔지니어링 선택

프로젝트 전반에 걸친 몇 가지 선택이 있다.

- **서드파티 코드 의존성 없음**: 실행 및 테스트 의존성은 모두 저장소 안의 `path` 의존성이며 `build.rs`도, 네이티브 링크도, 빌드 시 네트워크 접근도 없다. 대가로 모든 형식, 알고리즘, 폰트, 코덱을 여기서 직접 쓴다.
- **비트 단위 결정적 출력**: 고정소수점 IDCT, 고정 샘플링 시퀀스, 4차원 설정 해시로 같은 입력이면 모든 플랫폼에서 같은 비트가 나온다.
- **단일 파일 배포**: 전체 소스를 하나의 UTF-8 텍스트로 합치고 `node unpack.cjs`로 복원한다. 파일 하나를 올리고 내리기 편해서이다.

결정성은 어떻게 확인하는가: 시그니처 폐쇄(매개변수 하나를 바꾸면 캐시 키가 바뀌어야 함), 바이트 고정점(USD/WAV 왕복, EXR을 공식 OpenEXR과 바이트 단위 비교), 패키징 왕복(두 번 패키징하면 같은 SHA-256이 나오고 풀 때 각 파일을 바이트 단위 비교), 테스트 골든 값(허용오차 1e-6, 실측 잔차 4.53e-7). v3.5.0 소스 패키지의 SHA-256은 `cb3ce4d8617ad21e0e3d74c464b025bdf3ef92ca4632573526bfc094d3ba52b0`이다.

<a id="architecture"></a>
## 아키텍처

```mermaid
flowchart LR
    IN["입력<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["조판<br/>prism-dsl<br/>노드 그래프 · 채널 · 타임라인"]
    DSL --> RT["평가<br/>2D 래스터 · 3D 패스트레이싱<br/>물리 · 입자 · 제네러티브"]
    DSL --> AU["오디오<br/>prism-audio<br/>합성 · 편곡 · 믹싱"]
    RT --> FX["후처리<br/>그레이딩 · bloom · 노이즈 제거 · NPR"]
    FX --> OUT["출력<br/>PRMV · ffmpeg · EXR 시퀀스"]
    AU --> OUT
```

30개 crate를 역할별로 묶으면 다음과 같다.

| 구분 | crate |
| --- | --- |
| 코어 | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| 미디어 I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| 렌더링 | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` |
| 애니메이션 / 제네러티브 | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| 텍스트 / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| 고급 | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| 곁가지(feature gate) | `prism-ffi-hwenc` |

압축 해제 후 디렉터리 구조:

| 경로 | 내용 |
| --- | --- |
| `src/` | 30개 crate의 소스(저장소에서는 `crates/`, 배포 시 재구성) |
| 패키지 내 `Compliance/` | 무의존성 검증, 서드파티 고지, 자산 등록 |
| `开发者指南.md` | 개발자 문서: 시작 / 아키텍처 / 수학 커널 / 게이트 / 확장 |
| `tools/` | 게이트 및 패키징 스크립트 |
| `examples/` | `.prism` 예제와 노드 패킷(`include_str!`로 읽으며 파일이 없으면 빌드 실패) |
| `.github/workflows/` | CI 설정 |

> 설계 권위 문서(`docs/设计/`)는 배포자의 전체 저장소에만 있고 배포되지 않는다. 데모 crate `prism-anim-demo`도 패키지에 들어가지 않는다.

<a id="build-test"></a>
## 빌드와 게이트

```bash
cargo test --workspace --release      # 5016 통과 / 0 실패 / 0 무시
cargo xtest                           # 동일 별칭
cargo test -p prism-core --release    # 단일 crate 스모크 테스트

node tools/ghost_guard.mjs --check    # 고스트 기록 방어: G1 재정의 / G2 엄격 상위집합 / G3 최상위 문서 / G4 빌드
node tools/hygiene_scan.mjs           # 위생: 남은 내부 용어를 나열하고 hit 시 exit 1
node tools/compliance_check.mjs       # 컴플라이언스 자체 검사: 9/9 통과여야 함
node tools/compliance_check.mjs --self-test  # 역증명: 적색이 되어야 하며 판별력이 있음을 뜻함
node tools/pack_source_txt.mjs --verify      # 패키징과 압축 해제 왕복을 바이트 단위로 검증
```

- 전체: 5016 통과 / 0 실패 / 0 무시, 262개 테스트 바이너리, release에서 모든 코어 병렬 사용.
- CI는 일곱 job: 고스트 기록 방어, 빌드 및 전체 테스트, wasm32 빌드, WGSL 정적 검사, 공식 OpenEXR과 비트스트림 상호검증, Node 호스트 교차검증, 패키지 크기와 첫 프레임 트렌드.
- 위생 스캔에는 아직 hit가 있다. 배포되는 문서 계층은 비웠고 나머지는 소스 주석과 배포되지 않는 저장소 파일에 있다. 스크립트는 잔여물을 보이게 하고 하나씩 지울 수 있게 하려는 것이다.

의존성 없는 게이트 스크립트는 네 개(Node만 사용): 역 자체검사가 포함된 고스트 기록 방어, 오픈소스 위생 스캔, 컴플라이언스 자체검사(9/9 통과와 8/8 적색 증명), 패키징 왕복 검증. 게이트 결과는 통과 또는 적색 두 가지뿐이다.

<a id="boundaries"></a>
## 정직한 한계

다음은 현재 명확히 지원하지 않는 부분이다.

- **DNG 압축**: `Compression=1/7/8`(32946 Deflate 포함)을 지원하지만 실제 카메라 모델은 샘플로 검증하지 않았다. 6, 34892, 34712, 52546 값은 구조적으로 거부한다.
- **mp3 / AAC / FLAC**: 디코딩은 외부 ffmpeg 탐지를 거치고 인코딩은 자체 구현하지 않는다. ffmpeg를 설치하거나 WAV만 쓴다.
- **2D 벡터 경로 GPU 래스터라이즈**: 점등되었고 Vulkan SPIR-V와 WebGPU/WGSL compute 커널이 같은 식이며 CPU 스캔라인과 바이트 단위로 일치한다. 장비가 없으면 CPU로 되돌아간다. 3D 곡선 도형은 기존 GPU 스택 순회 경로를 유지하며 이 범위에 들지 않는다.
- **Metal**: 코드는 준비됐지만 독립 백엔드가 없고 점등하지 않았다. `is_available()`은 항상 false이며 실장비 검증도 안 했다. Apple 하드웨어와 독립 백엔드 과제가 생기면 연결한다.
- **WebGPU**: 코드는 준비됐지만 지원 범위는 여전히 Chrome과 Edge다. 4개 브라우저 환경 / 2대 장비 / 2개 산출물 버전이 각각 19/19이고 하드웨어 어댑터가 확인됐으며(`isFallbackAdapter=false`) 데스크톱 단계는 미검증이다.
- **하드웨어 인코딩**: 3개 플랫폼 탐지 뼈대만 있고 구현은 없다.
- **GPU 가속**: lavapipe에서만 정확성을 검증했다. 실제 GPU 가속은 측정하지 않고 숫자도 쓰지 않는다. lavapipe 숫자는 가짜 값이기 때문이다.
- **위생 스캔**: 소스 주석에 잔여 hit가 있어 하나씩 지우고 있으며 스크립트가 추적한다.

<a id="compliance"></a>
## 컴플라이언스와 라이선스

서드파티 코드 의존성은 0이며 자체 검사로 확인했다.

- **C1 서드파티 코드 없음**: 실행 및 테스트 의존성은 모두 저장소 내 `path` 의존성. `build.rs`도, 네이티브 링크 지시도 없고 `Cargo.lock`에는 이 저장소의 패키지만 있다.
- **C2 자산 등록 완전**: 다섯 자산 항목 모두 주 표의 필드가 채워져 있다. 폰트는 SIL OFL 1.1로 배포되며 라이선스 전문이 `src/prism-text/font_data/LICENSE`에 폰트와 함께 있다.
- **C3 서드파티 고지**: `Compliance/THIRD-PARTY-NOTICES.md`가 데이터 자산과 코드 의존성을 명확히 구분한다.

Apache License 2.0. [`LICENSE`](../LICENSE)를 보라. 재배포 시 `Compliance/`의 고지와 자산 등록을 유지할 것.

<p align="center">
  <sub>메인 이미지와 DSL 스크린샷은 모두 엔진 자체가 렌더링한 것이다. 매개변수는 각 그림의 캡션과 <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>에 있다.</sub>
</p>
