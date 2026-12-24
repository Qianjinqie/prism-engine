<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Motor de mídia procedural</h3>

<p align="center">
  <sub>Decodificar · Compor · Path tracing · Simular · Sintetizar · Codificar &nbsp;|&nbsp; Imagem · Sequência · Corte final</sub>
</p>

<p align="center">
  <a href="../README.md">中文</a>
  · <a href="README.en.md">English</a>
  · <a href="README.de.md">Deutsch</a>
  · <a href="README.es.md">Español</a>
  · <a href="README.fr.md">Français</a>
  · <a href="README.ja.md">日本語</a>
  · <a href="README.ko.md">한국어</a>
  · <b><a href="README.pt-BR.md">Português</a></b>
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
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Natureza-morta renderizada pelo Prism Engine">
</p>

<p align="center">
  <sub>Não é mock-up, é saída do motor: 1200×675 · 256 spp · path tracing + BSDF físico + tonemapping ACES. Código da cena: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>1017</b> arquivos · <b>37</b> crates · <b>411 mil</b> linhas de Rust · <b>5319</b> testes · <b>25,09 MiB</b> em arquivo único</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Índice</summary>

- [O que o motor faz](#capabilities)
- [Rodando em três minutos](#quickstart)
- [Escrever uma cena](#one-scene)
- [Ou apenas a API Rust](#rust-api)
- [Algumas decisões que valem explicar](#internals)
- [Escolhas de engenharia](#engineering)
- [Arquitetura](#architecture)
- [Build e portões](#build-test)
- [Limites honestos](#boundaries)
- [Conformidade](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## O que o motor faz

O Prism Engine costura decodificação, composição, path tracing, simulação física, síntese de áudio e codificação do corte final em um único pipeline. Você entra com uma cena `.prism` ou chama a API Rust; a saída é uma imagem, uma sequência de quadros ou um corte final.

A imagem e o vídeo vêm da mesma descrição de cena. Congelar um instante dá uma imagem; avançar ao longo da linha do tempo e gravar dá vídeo. Os dois passam pela mesma via de avaliação.

Abaixo, o percurso por etapa; a lista completa está no código-fonte.

### Ler

Bitmaps: PNG (8/16 bits, inversão de filtros), JPEG baseline (IDCT de ponto fixo, idêntico bit a bit entre plataformas), EXR (leitura/escrita, famílias de compressão, DWA), RAW de câmera e GIF/APNG quadro a quadro. O som é lido de WAV.

Os formatos de cena cobrem glTF, OBJ e USDA, e os formatos binários USD `.usdc` e `.usdz` também podem ser decodificados; o lado de escrita da exportação cobre igualmente glTF / OBJ / USD, com ida e volta sem perda. Grafos de nós MaterialX leem 21 tipos de nó, 45 aliases e 17 slots BSDF. Fontes são carregadas como TTF/OTF com fallback de quatro níveis: embutida → usuário → subconjuntos-semente multiescrita → símbolos matemáticos.

### Compor e desenhar

A composição cobre análise OpenType, shaping GSUB/GPOS, bidirecional UAX #9, quatro formas árabes e composição vertical. A composição de fórmulas lida com sub/sobrescritos, frações, radicais, matrizes e operadores grandes. O DSL compila v1/v2 em um grafo de triplas. Acima estão cinco combinadores de alto nível (cartela de título / faixa inferior / tela dividida / Ken Burns / morph entre cenas), além de quatro transições e morph, todos amostráveis a qualquer instante.

A renderização usa path tracing com BSDF físicos: difuso, especular, vidro, metal e subsuperfície. Vidro e metal passam por inversão estocástica (série de Neumann, Monte Carlo). Volumes usam o modelo heterogêneo de Woodcock. O lado de renderização oferece ainda renderização espectral, denoising SVGF-OIDN, amostragem adaptativa por pixel, câmeras físicas com distorção / flare, ACEScg e perfis de estilo NPR; os critérios de cauda longa são alcançáveis pela cadeia de entrega.

A interseção segue dois caminhos. Esferas, cilindros, cones, toros e superfícies de revolução usam soluções analíticas, com quárticas resolvidas pela forma fechada de Ferrari; na GPU isso vira tesselação controlada por tolerância de corda mais um SAH-BVH, com diferença zero nas quatro primitivas. Malhas triangulares usam um SAH-BVH com ordenação estável para construção determinística. Malhas também podem ser assadas em SDF para booleanos, deformação de domínio e colisão exata.

O pipeline de texturas cobre UV, filtragem bilinear e trilinear, 7 níveis mip, mapas de normal e rugosidade e decodificação sRGB. A iluminação é ambiente HDR mais amostragem por importância IBL com MIS. O resto inclui instanciação de geometria (112 B de slots de instância mais BLAS local compartilhada), subdivisão Catmull-Clark e deslocamento, amostragem adaptativa por pixel, meios participantes multirregião (regiões disjuntas mais uma ordem total de prioridade), geometria de fios de cabelo e amostragem Marschner.

A camada de expressão usa 10 primitivos cegos ao pixel (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, opcionalmente `func_φ`) para descrever qualquer filme integrável; os primitivos são totais, não truncam e podem ser aninhados arbitrariamente, com `Track::Field` como saída geral, completos sob L¹. Acima há 19 blocos prontos para uso (explicação matemática, curtas emocionais, 3D, visualização de dados, motion graphics) cobrindo cerca de 99% das necessidades cotidianas. Estender uma família Track usa a tabela de declaração `register_track!`, que concentra em um só lugar os cinco pontos a alterar e verifica a exaustividade em tempo de compilação; `Viewport` / `GroupTrack` suportam composição recursiva aninhada, e o contexto de avaliação de campo agora carrega tempo contínuo e resolução. No lado da aproximação há aproximação racional (divisão de função total), métodos espectrais (sin / cos / exp), wavelets (Haar) e otimização polinomial (troca de base Cheb): famílias de polos Padé são reconstruídas exatamente, famílias analíticas convergem exponencialmente e a troca de base Cheb reduz o erro de forma mensurável, com documento de prova matemática. No lado da geometria há contornos marching squares, icospheres procedurais, uma câmera 3D, scale_ruler / gauge / board3d, além de um conjunto de verbos de modelagem 3D (extrude / bevel / inset / loopcut / knife / bridge, decimate / remesh, skinning de esqueleto, Bezier / NURBS / loft) e um registro de 35+ blocos; a completude 3D é uma afirmação de capacidade construtiva, não um argumento de aproximação.

### Mover

Corpos rígidos, macios, tecido, juntas, fluidos e fratura compartilham um único solver XPBD — essencialmente seis conjuntos de parâmetros do mesmo laço de projeção de restrições. Além disso: fumaça FLIP, sistemas de partículas (com AudioReactive), restrições e sombreamento de cabelo, campos de fluxo, sistemas L, autômatos celulares, reação-difusão, fractais, Voronoi, além de molas em forma fechada e keyframes.

### Colorir e soar

A gradação secundária usa seleções HSL mais curvas RGB. Há presets cinematic, film e anime, com parâmetros para cada um dos três níveis rascunho / padrão / cinema. Além de blur, bloom, vinheta, aberração cromática, sharpen, glitch e dissolve, há halation, grão de filme em duas escalas derivado no domínio do pixel e um denoiser três-em-um. NPR oferece quatro perfis de estilo: toon, watercolor, halftone, oil. O gerenciamento de cor cobre funções de transferência PQ / HLG, conversão entre sRGB linear e ACEScg, a transformação de saída ACES e converter config.ocio em uma LUT 1D/3D de ponto fixo Q24.

O som é um núcleo DAW embutido: osciladores PolyBLEP anti-aliasing, envelopes ADSR em forma fechada, 4 presets de humor, biblioteca de escalas e 12-TET, uma máquina de estados de gramática funcional para progressões de acordes com condução de vozes, arpejador, caixa de ritmos por passos e uma grade de compassos e tempos. Também: parser SMF escrito à mão, sampler SFZ, síntese granular, modelagem física, panning espacial, cadeias de efeitos, mixagem multipista e limitação de picos. Beat / onset / FFT, assamento AudioReactive e normalização de loudness são suportados. WAV 16/24/32 bits com ida e volta byte a byte exata. O lado de áudio conta ainda com um sistema de expressão E* unidimensional (`AudioExpr`) para síntese, mixagem, espacialização e cadeias de efeitos — qualquer áudio pode ser produzido.

### Entregar e integrar

Um contêiner PRMV próprio (v2/v3, v3 lê v1/v2) com codificação temporal de quadros I/P, controle de taxa water-filling mais estimação de movimento qpel subpixel, medido em PSNR +2,577 dB e −21,6% de tamanho. Contêineres e codecs são escritos internamente para FLAC, MKV e MP4 (sem crates de terceiros, fluxos de bits realmente reproduzíveis), e no lado Metal o VideoToolbox produz fluxos reais; o MJPEG saiu do padrão e há suporte a multicontêineres AVI / MP4 / MKV. Há também sequências EXR, uma fazenda de quadros multiprocesso (retomável, MD5 paralelo == MD5 serial) e mapeamento temporal NLE com keyframes.

Os pontos de entrada incluem três ferramentas MCP stdio (`scene_check` / `render_submit` / `diagnose`), um SDK de nós com negociação de versão semântica mais um pacote de nós de exemplo, uma CLI (`render` / `preview` / `film` e outros subcomandos), um editor interativo com dois níveis de pré-visualização (Draft padrões geométricos, Real baixo spp, mesma fonte do corte final, idêntico bit a bit, com incrementos por assinatura de subgrafo), um viewport de código Web (código à esquerda, imagem à direita, dois níveis alternáveis, IA via MCP externo), manifestos batch como produto cartesiano e um esqueleto de sonda de codificador de hardware para três plataformas (VideoToolbox / NVENC / VAAPI). Uma descrição unificada de filme torna imagem, áudio, campo, sonda, AOV e estado de interação trilhas de primeira classe, com três modos compartilhando uma única árvore de estado; capacidades antes desconectados são todas acessíveis pela cadeia de entrega, e a trilha de áudio é verificada por ffprobe como PCM real não silencioso.

À parte estão a arte generativa (campos de fluxo, sistemas L, autômatos celulares, reação-difusão, Mandelbrot, Voronoi, draw-on vetorial e gráficos) e uma camada determinística de inferência IA simulada (storyboard / legendas / sugestões de cor): os pesos do modelo são lidos como dados, a multiplicação-soma é escrita à mão e nenhum framework de ML é importado. Além disso há gêmeos digitais (importação CSV / campo de voxels, acoplamento óptico-térmico e deformação por força, sondas, RIR acústica de sala arbitrária), dados sintéticos (AOV / G-Buffer de 15 canais, randomização de domínio, pipeline de datasets, 4K HEVC), jogos (entrada / máquina de estados / replay, destruição, primitivas de gameplay, mixagem dinâmica, demo jogável) e um terminal de arquivo único (HTML offline de 1,49 MiB, ferramenta de anotação, persistência).

Os limites de cada capacidade estão em [Limites honestos](#boundaries).

<a id="quickstart"></a>
## Rodando em três minutos

```bash
# 1. Baixar o pacote de código em arquivo único e verificar o SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/prism-engine-v4.0.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/SHA256SUMS.txt
grep 'v4.0.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Extrair o script de desempacotamento embutido (só Node 18+, sem npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v4.0.0-source.txt > unpack.cjs
node unpack.cjs                    # restaura 1017 arquivos

# 3. Compilar e rodar a suíte completa de testes
cargo test --workspace --release     # 5319 passed / 0 failed

# 4. Sem escrever nada, ver renderizar
cargo run -p prism-app --release     # cena de demonstração embutida
```

Após desempacotar, você tem um workspace Cargo comum (37 crates sob `src/`); a partir daí, funciona como qualquer projeto Rust. A primeira compilação leva alguns minutos.

> Caminho mais curto: pule as etapas 1 e 2 e simplesmente rode `cargo run -p prism-app --release` no repositório completo do publicador.

<a id="one-scene"></a>
## Escrever uma cena

`.prism` é a linguagem de descrição de cenas do motor. Abaixo está uma tomada de três segundos completa e diretamente renderizável — esfera, material, câmera orbital, luz direcional, duração, gradação e especificação de saída, tudo em um mesmo arquivo de texto.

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # sequência de quadros
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # filme pronto em uma chamada
```

Uma primeira linha `// prism-dsl 2` muda para o front-end V3.0: forma de arquivo único (ativos travados por hash de conteúdo), `seed` e `finish` como campos de primeira classe e qualquer parâmetro controlável no tempo por canais nomeados. Sem cabeçalho de versão, ou com `// prism-dsl 1`, mantém o caminho v2 com saída idêntica bit a bit. `render` compila, avalia quadro a quadro e codifica direto em um contêiner, sem quadros intermediários em disco. Nós não suportados geram um erro explícito `R5xxx`, nunca uma omissão silenciosa.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Quadro de título renderizado a partir do DSL">
  <sub>Quadro 10 de `examples/w2d_showcase.prism`: uma esfera 3D, uma camada de texto, uma gradação e uma faixa de fade compartilham a mesma linha de tempo.</sub>
</p>

<a id="rust-api"></a>
## Ou apenas a API Rust

Se preferir não escrever DSL, chame a biblioteca direto. Este é o esqueleto da imagem principal; a cena completa tem 190 linhas, veja [`docs/gallery/gallery.rs`](gallery/gallery.rs).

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
    Vec3::new(0.0, 1.2, 4.8),   // olho
    Vec3::new(0.0, 0.72, 0.0),  // alvo
    Vec3::new(0.0, 1.0, 0.0),   // cima
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 256 amostras por pixel, até 10 rebotes

// Um pixel: cena, câmera, contexto de amostragem, coordenada do pixel, resolução, parâmetros
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` é uma função pura: entram cena, câmera, contexto de amostragem e coordenada do pixel; sai RGB linear. Com os mesmos parâmetros, devolve bits idênticos não importa a thread nem a ordem de chamada, então a renderização paralela não precisa de sincronização.

<a id="internals"></a>
## Algumas decisões que valem explicar

O que segue é infraestrutura interna do motor, sem relação com suporte a formatos.

### Por que o áudio pode pendurar na mesma linha do tempo

O que o som pode fazer está na seção anterior; aqui, como ele funciona:

- **Cada função é uma função pura de seus parâmetros**: a mesma partitura recalculada em qualquer posição de seek dá amostras idênticas bit a bit, sem depender do histórico de reprodução
- **AudioReactive é assado em função pura por quadro**: o quadro N lê uma janela fixa, então pular quadros, tocar ao contrário ou fatiar em paralelo não muda o resultado
- **A mixagem é álgebra linear paralela offline**: soma multipista mais fades e limitação de picos, sem máquina de estados escondida

> Limite: codificação AAC / mp3 não é implementada aqui (histórico de patentes mais esforço); passa por ffmpeg externo.

### Um registro de kernels definíveis

Cada tipo de nó do motor é uma solução particular de uma tripla "kernel + reticulado + dual". Terceiros podem registrar novas soluções estaticamente com `registry!`, sem tocar no núcleo do motor:

- Inclusão estática: a macro expande dentro do crate que define; `inventory` e proc-macros são proibidos para manter zero dependências
- O registro faz uma verificação de três perguntas (forma do kernel / reticulado / dual); respostas incompletas são recusadas com um erro em três partes
- Soluções oficiais e personalizadas compartilham o mesmo registro e são indistinguíveis em tempo de execução
- Matematicamente corresponde às seis estratégias de inversão da equação de operadores `f = g + Kf` (exata / estocástica / local / regularizada / iterativa / espectral). Adicionar uma capacidade é declarar uma tripla, não remendar o laço de renderização

### GPU: três backends, todos funcionam de verdade

| Backend | Estado | Evidência |
| --- | --- | --- |
| **Vulkan** | Funciona de verdade | Pipelines compute + render; funciona no lavapipe, saída **idêntica byte a byte (0 diferença)** à referência em CPU; `is_available()` é uma autoverificação compute ∧ render. Um ray tracer wavefront de cinco estágios (`render_wavefront_frame`, kernels generate / extend / connect / shade / accumulate) tem diferença 0 pixel a pixel do megakernel, 4 contra 8 rebotes a PSNR 47,23 dB |
| **Metal** | Funciona de verdade | Compute + render reais no macOS 26 Apple Paravirtual, comparado bit a bit com a referência em CPU |
| **WebGPU** | Funciona de verdade | Execução real no SwiftShader + Chromium com interface, cruzada com a referência em CPU; cadeia de entrega utilizável |

Os três backends executam compute real + kernels representativos em hardware real, SKIP é proibido e o autoteste anti-falso-verde é mantido.

<a id="engineering"></a>
## Escolhas de engenharia

Algumas escolhas que atravessam o desenvolvimento:

- **Sem dependências de código de terceiros**: as dependências de execução e teste são todas `path` dentro do repositório; sem `build.rs`, sem link nativo, e a compilação não acessa a rede. O custo: cada formato, algoritmo, fonte e codec é escrito aqui.
- **Saída determinística bit a bit**: IDCT de ponto fixo, sequências de amostragem fixas e um hash de configuração de quatro dimensões; a mesma entrada dá os mesmos bits em qualquer plataforma.
- **Distribuição em arquivo único**: todo o código é fundido em um texto UTF-8 e restaurado com `node unpack.cjs`, para que enviar e baixar um arquivo só seja prático.
- **Rejeição explícita de entradas inválidas**: passos de física (XPBD / SPH / cabelo / trajetória de câmera) retornam erros estruturados para valores não finitos ou não positivos; a construção do acoplamento de campos (`CoupledState::new`) rejeita temperatura ambiente e campos de iluminação/tensão não finitos (TW2008 / TW2009); a divergência é capturada por `DivergenceDetector`. Entradas de fronteira nunca produzem NaN silenciosamente.

Como o determinismo é verificado: fechamento de assinaturas (mudar um parâmetro deve mudar a chave de cache), pontos fixos de bytes (ida e volta USD / WAV, bitstream EXR contra o OpenEXR oficial), ida e volta do empacotamento (empacotar duas vezes dá o mesmo SHA-256; descompactar compara cada byte), valores de ouro nos testes (tolerância 1e-6, resíduo medido 4,53e-7). No lado da CPU, SIMD cobre x86_64 AVX2 e aarch64 NEON com um fallback escalar, e a identidade de bits entre caminhos é uma linha dura; no lado da GPU, o benchmark do kernel físico wavefront funciona de verdade nos três backends. O SHA-256 do pacote de código v4.0.0 é `def1cd5324504065232f6da36ed9ece8006e12f191ab7467d02ec944ad8d8e95`.

<a id="architecture"></a>
## Arquitetura

```mermaid
flowchart LR
    IN["Entrada<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Composição<br/>prism-dsl<br/>grafo de nós · canais · linha do tempo"]
    DSL --> RT["Avaliação<br/>raster 2D · path tracing 3D<br/>física · partículas · arte generativa"]
    DSL --> AU["Áudio<br/>prism-audio<br/>síntese · arranjo · mixagem"]
    RT --> FX["Pós<br/>gradação · bloom · denoise · NPR"]
    FX --> OUT["Entrega<br/>PRMV · ffmpeg · sequências EXR"]
    AU --> OUT
```

37 crates agrupados por responsabilidade:

| Grupo | Crates |
| --- | --- |
| Núcleo | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| E/S de mídia | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Renderização | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` · `prism-v4render` |
| Animação / generativo | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Texto / UI | `prism-text` · `prism-code` · `prism-app` |
| Avançado | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Multidomínio / entrega | `prism-twin` · `prism-synth` · `prism-game` · `prism-terminal` · `prism-webview-wasm` · `prism-film` |
| Sidecar (feature gate) | `prism-ffi-hwenc` |

Estrutura após desempacotar:

| Caminho | Conteúdo |
| --- | --- |
| `src/` | Código dos 37 crates (no repositório `crates/`, reorganizado para a distribuição) |
| no pacote `Compliance/` | Verificação de zero dependências, avisos de terceiros, registro de ativos |
| `开发者指南.md` | Guia do desenvolvedor: início / arquitetura / núcleo matemático / portões / extensão |
| `tools/` | Scripts de portões e empacotamento |
| `examples/` | Exemplos `.prism` e pacotes de nós (lidos com `include_str!`; se faltar, não compila) |
| `.github/workflows/` | Configuração de CI |

> Os documentos de design (`docs/设计/`) ficam apenas no repositório completo do publicador e não são distribuídos; o crate de demonstração `prism-anim-demo` também não vai no pacote.

<a id="build-test"></a>
## Build e portões

```bash
cargo test --workspace --release      # 5319 passed / 0 failed / 0 ignored
cargo xtest                           # alias equivalente
cargo test -p prism-core --release    # teste rápido de um crate

node tools/ghost_guard.mjs --check    # defesa de escrita fantasma: G1 redefinição / G2 superconjunto estrito / G3 documentação de topo / G4 compilação
node tools/hygiene_scan.mjs           # higiene: lista cada termo interno restante (arquivo:linha), exit 1 se houver
node tools/compliance_check.mjs       # autoverificação de conformidade: deve passar 9/9
node tools/compliance_check.mjs --self-test  # prova reversa: deve falhar, mostrando que o critério discrimina
node tools/pack_source_txt.mjs --verify      # ida e volta de empacotamento, byte a byte
```

- Suíte completa: 5319 passed / 0 failed / 0 ignored, 292 seções de teste, todos os núcleos (release).
- A CI tem sete jobs no verde: defesa de escrita fantasma, compilação + testes completos, build wasm32, testes em host Node, checagem de interoperabilidade DWA, checagem estática WGSL, pipeline de cálculo macOS Metal.
- A varredura de higiene ainda tem ocorrências: a camada de documentação distribuída está limpa, o resto está em comentários de código e arquivos só do repositório. O script mantém os restos visíveis e corrigíveis um a um, não fingindo que está tudo limpo.

Quatro scripts de portão sem dependências (só Node): defesa contra escrita fantasma (com autoteste reverso), varredura de higiene open source, autoverificação de conformidade (9/9 aprovadas mais 8/8 provas de que o critério falha quando deve) e verificação de ida e volta do empacotamento. Um portão tem exatamente dois resultados: passar ou falhar.

<a id="boundaries"></a>
## Limites honestos

Eis o que hoje não é suportado explicitamente, ou é suportado apenas em parte:

- **Compressão DNG**: suporta `Compression=1/7/8` (incluindo 32946 Deflate), mas modelos de câmeras reais não foram validados por amostra; os valores 6/34892/34712/52546 são rejeitados estruturalmente.
- **mp3 / AAC**: a decodificação passa por sonda ffmpeg externa; a codificação não é implementada aqui; FLAC é escrito internamente (sem crates de terceiros, fluxos de bits realmente reproduzíveis). Instale ffmpeg, ou use apenas WAV.
- **Rasterização de caminhos vetoriais 2D na GPU**: ativada; Vulkan SPIR-V e WebGPU/WGSL compute seguem a mesma fórmula, idênticos bit a bit ao scanline de CPU; cai automaticamente para a CPU na ausência de dispositivo. Primitivas curvas 3D mantêm o percurso GPU por pilha existente e ficam fora deste item.
- **Metal**: compute + render reais no macOS 26 Apple Paravirtual, comparado bit a bit com a referência em CPU; este backend só está disponível em plataformas Apple.
- **WebGPU**: execução real no SwiftShader + Chromium com interface, cruzada com a referência em CPU, cadeia de entrega utilizável; requer um ambiente de navegador com WebGPU.
- **Codificação em hardware**: esqueleto de sonda para três plataformas; o Metal VideoToolbox produz fluxos de bits reais.
- **Aceleração GPU**: a correção foi verificada apenas no lavapipe; a aceleração GPU real não é medida e nenhum número é escrito. Os números do lavapipe são pseudovalores.
- **Varredura de higiene**: ocorrências existentes em comentários de código, a limpar uma a uma; o script as rastreia.

<a id="compliance"></a>
## Conformidade

As dependências de código de terceiros são zero, verificadas por autoverificação:

- **C1 Zero código de terceiros**: as dependências de execução e teste são todas `path` dentro do repositório; sem `build.rs`, sem diretivas de link nativo; `Cargo.lock` contém apenas pacotes do repositório.
- **C2 Registro de ativos completo**: as cinco entradas de ativos têm todos os campos da tabela principal; as fontes são distribuídas sob SIL OFL 1.1 com o texto completo da licença junto à fonte em `src/prism-text/font_data/LICENSE`.
- **C3 Avisos de terceiros**: `Compliance/THIRD-PARTY-NOTICES.md` separa explicitamente ativos de dados de dependências de código.

Apache License 2.0, veja [`LICENSE`](../LICENSE). Ao redistribuir, mantenha os avisos e o registro de ativos em `Compliance/`.

<p align="center">
  <sub>A imagem principal e a captura do DSL foram renderizadas pelo próprio motor; os parâmetros estão nas legendas e em <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
