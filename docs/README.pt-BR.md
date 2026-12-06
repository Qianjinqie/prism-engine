
<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Motor de mídia procedural</h3>

<p align="center">
  <sub>Decodificar · Compor · Path tracing · Simular · Sintetizar · Codificar &nbsp;|&nbsp; Imagem · Sequência · Corte final &nbsp;|&nbsp; CPU + Vulkan</sub>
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
  <img src="https://img.shields.io/badge/crates-30-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v3.5.0-rc1-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Natureza-morta renderizada pelo Prism Engine">
</p>

<p align="center">
  <sub>Não é mock-up, é saída do motor: 1200×675 · 256 spp · path tracing + BSDF físico + tonemapping ACES. Código da cena: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>870</b> arquivos · <b>30</b> crates · <b>376 mil</b> linhas de Rust · <b>5016</b> testes · <b>22,9 MB</b> em arquivo único</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Índice</summary>

- [Mapa de capacidades](#capabilities)
- [Rodando em três minutos](#quickstart)
- [Um plano, um texto](#one-scene)
- [Ou apenas a API Rust](#rust-api)
- [Capacidades que não cabem na lista](#internals)
- [Fatos de engenharia](#engineering)
- [Arquitetura](#architecture)
- [Compilar, testar e portões](#build-test)
- [Limites honestos](#boundaries)
- [Conformidade](#compliance)
- [Licença](#license)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## Mapa de capacidades

Um motor de mídia procedural em Rust. A entrada é uma cena `.prism` ou uma chamada à API Rust; a saída é uma imagem, uma sequência de quadros ou um corte final. As camadas seguem uma cadeia de mídia; congelar um instante dá uma imagem, avançar e gravar dá vídeo — todas as camadas tratam os dois do mesmo jeito.

| Camada | O que faz |
| --- | --- |
| **Ler** | PNG (8/16 bits, inversão de filtros), JPEG baseline (IDCT de ponto fixo, idêntico bit a bit entre plataformas), EXR (leitura/escrita, família de compressão, DWA), RAW de câmera, GIF / APNG quadro a quadro, WAV; importação glTF / OBJ / USDA, USD binário .usdc (Crate) e desempacotamento .usdz, grafos de nós MaterialX (21 tipos de nó / 45 aliases / 17 slots BSDF); carga TTF/OTF com cadeia de fallback de quatro níveis (embutida → usuário → subconjuntos multi-escrita → símbolos matemáticos) |
| **Compor** | Análise OpenType, shaping GSUB/GPOS, bidirecional UAX #9, quatro formas árabes, composição vertical; composição de fórmulas (sub/sobrescritos, frações, radicais, matrizes, operadores grandes); DSL v1/v2 compilado em grafo de triplas; cinco combinadores de alto nível (cartela de título / faixa inferior / tela dividida / Ken Burns / morph entre cenas); quatro transições + morph, amostráveis em qualquer instante |
| **Renderizar** | Path tracing + BSDF físico (difuso / especular / vidro / metal / subsuperfície), vidro e metal por inversão estocástica (série de Neumann, Monte Carlo); volumes heterogêneos Woodcock; interseções analíticas para cilindros / cones / toros / superfícies de revolução (quártica por Ferrari; na GPU, tesselação por tolerância de corda + SAH-BVH, as quatro primitivas com 0 diferença); malhas triangulares + SAH-BVH (ordenação estável, construção determinística); malhas assadas em SDF para booleanos / deformação de domínio / colisão exata; pipeline de texturas bitmap (UV / bilinear·trilinear / mip de 7 níveis / mapas de normal·rugosidade / decodificação sRGB); ambiente HDR e IBL com amostragem por importância + MIS; instanciação de geometria (112 B de slots de instância + BLAS locais compartilhadas); subdivisão Catmull-Clark + deslocamento; amostragem adaptativa por pixel; meios participantes multirregião (regiões disjuntas + ordem de prioridade); geometria de fios + amostragem Marschner; CpuRef como backend de primeira classe + pipelines Vulkan de computação e ray tracing; rasterização de caminhos vetoriais 2D com cobertura analítica (scanline de CPU e compute Vulkan/WebGPU equivalentes, idêntico bit a bit) |
| **Simular** | Solver XPBD unificado — rígidos / macios / tecido / juntas / fluidos / fratura são seis conjuntos de parâmetros de um mesmo laço de projeção de restrições; fumaça FLIP; partículas + AudioReactive; restrições e sombreamento de pelos; campos de fluxo / sistemas L / autômatos celulares / reação-difusão / fractais / Voronoi; solução analítica de molas e keyframes |
| **Colorir** | Graduação secundária (seleções HSL + curvas RGB); presets cinematic / film / anime, com três níveis (rascunho / padrão / cinema) precificados explicitamente; blur / bloom / vinheta / aberração cromática / sharpen / glitch / dissolve; halation + grão de filme em duas escalas (derivado no domínio do pixel); denoising triplo; quatro estilos NPR (toon / watercolor / halftone / oil); funções de transferência PQ / HLG, sRGB linear ↔ ACEScg, transformação de saída ACES, configuração OCIO (config.ocio → LUT 1D/3D de ponto fixo Q24) |
| **Som** | Oscilador PolyBLEP anti-aliasing + envelope ADSR fechado + 4 presets de humor; biblioteca de escalas + 12-TET + máquina de estados de progressões por gramática funcional + condução de vozes; arpejador / caixa de ritmos por passos / grade de compassos; parser SMF escrito à mão, sampler SFZ, síntese granular; modelagem física / panning espacial / cadeias de efeitos; mixagem multipista + limitação de picos; beat / onset / FFT, assamento AudioReactive, normalização de loudness; WAV 16/24/32 bits round-trip byte a byte |
| **Entregar** | Contêiner PRMV próprio (v2/v3, v3 lê v1/v2) + codificação temporal I/P; controle de taxa water-filling + estimação de movimento qpel subpixel (PSNR medido +2,577 dB, tamanho −21,6 %); ffmpeg detectado em tempo de execução — pipe stdin para H.264/HEVC se existir, fallback automático para MJPEG se não, sempre sai um arquivo; contêineres MP4 + MJPEG, sequências EXR; fazenda de quadros multiprocesso (retomável, MD5 paralelo == MD5 serial); mapeamento temporal NLE / keyframes / transições |
| **Integrar** | Três ferramentas MCP stdio (`scene_check` / `render_submit` / `diagnose`); SDK de nós com negociação de versão semântica + pacote de nó de exemplo; CLI (`render` / `preview` / `demo`); editor interativo com dois níveis de pré-visualização (Draft geométrico / Real baixo spp, mesmo renderizador do quadro final, idêntico bit a bit) + incrementos por assinatura de subgrafo; manifesto batch como produto cartesiano; esqueleto de sonda de codificador de hardware para três plataformas (VideoToolbox / NVENC / VAAPI, sem backend conectado) |
| **Via auxiliar** | Arte generativa: campos de fluxo / sistemas L / autômatos celulares / reação-difusão / Mandelbrot / Voronoi, draw-on vetorial e gráficos. Assistência de IA: camada de inferência mock determinística (storyboard / legendas / sugestões de cor), pesos do modelo lidos como dados com multiplicação-soma própria, sem framework de ML |

A tabela lista apenas capacidades. O que cada uma não faz está em [Limites honestos](#limites-honestos), não escondido na tabela.

<a id="quickstart"></a>
## Rodando em três minutos

```bash
# 1. Baixar o pacote de código e verificar o SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0-rc1/prism-engine-v3.5.0-rc1-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0-rc1/SHA256SUMS.txt
grep 'v3.5.0-rc1' SHA256SUMS.txt | sha256sum -c -

# 2. Extrair o script de desempacotamento embutido (só Node 18+, sem npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-rc1-source.txt > unpack.cjs
node unpack.cjs                    # restaura a árvore de fontes

# 3. Compilar e rodar a suíte completa
cargo test --workspace --release     # 5016 passed / 0 failed

# 4. Sem escrever nada, ver renderizar
cargo run -p prism-app --release     # cena de demonstração embutida
```

O resultado é um workspace Cargo comum (`src/` contém os crates); os demais comandos `cargo` funcionam como em qualquer projeto Rust. A primeira compilação leva alguns minutos.

<a id="one-scene"></a>
## Um plano, um texto

`.prism` é a linguagem de descrição de cenas do motor. Abaixo está um plano completo e renderizável de três segundos — esfera, material, câmera orbital, luz direcional, duração, grade e especificação de saída:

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

Uma primeira linha `// prism-dsl 2` muda para o front-end V3.0: forma de arquivo único (ativos travados por hash de conteúdo), `seed` e `finish` como campos de primeira classe, qualquer parâmetro controlável no tempo por canais nomeados; sem cabeçalho de versão, ou com `// prism-dsl 1`, mantém o caminho v2 com saída idêntica bit a bit. `render` compila, avalia quadro a quadro e codifica direto em um contêiner, sem quadros intermediários em disco. Nós não suportados geram um erro explícito `R5xxx` em vez de serem ignorados em silêncio.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Quadro de título renderizado a partir do DSL">
  <br>
  <sub>Quadro 10 de `examples/w2d_showcase.prism`: uma esfera 3D, uma camada de texto, um grade e uma faixa de fade compartilham a mesma linha de tempo.</sub>
</p>

<a id="rust-api"></a>
## Ou apenas a API Rust

Se preferir não escrever DSL, chame a biblioteca direto. Este é o esqueleto da imagem principal (a cena completa tem 190 linhas, veja [`docs/gallery/gallery.rs`](gallery/gallery.rs)):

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

// Um pixel: cena, câmera, contexto de amostragem, coordenada, resolução, parâmetros
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` é uma função pura: entram cena, câmera, contexto de amostragem e coordenada do pixel; sai RGB linear. Com os mesmos parâmetros devolve bits idênticos, não importa a thread nem a ordem de chamada — por isso a renderização paralela não precisa de sincronização alguma.

<a id="internals"></a>
## Capacidades que não cabem na lista

Estas coisas não são suporte a formatos, mas infraestrutura dentro do motor.

### Áudio: um núcleo de DAW embutido

A lista de capacidades está na linha **Som**. Aqui vai como ele funciona, e por que pode pendurar na mesma linha de tempo de render:

- **Cada função é uma função pura de seus parâmetros**: a mesma partitura recalculada em qualquer posição de seek dá amostras idênticas bit a bit, sem depender do histórico de reprodução
- **AudioReactive é assado em função pura por quadro**: o quadro N lê uma janela fixa, então pular quadros, tocar ao contrário ou fatiar em paralelo não muda o resultado
- **A mixagem é álgebra linear paralela offline**: soma multipista + fades + limitação de picos, sem máquina de estados escondida

> Limite: codificação AAC / mp3 não é implementada aqui (histórico de patentes mais esforço); passa por ffmpeg externo.

### Um registro de kernels definíveis

Cada tipo de nó do motor é uma **solução particular** de uma tripla “kernel + reticulado + dual”. Terceiros (ou você) podem registrar novas soluções estaticamente com `registry!`, **sem tocar no núcleo do motor**:

- Inclusão estática: a macro expande dentro do crate que define; `inventory` e proc-macros são proibidos para manter zero dependências;
- O registro faz uma **verificação de três perguntas** (forma do kernel / reticulado / dual); respostas incompletas são recusadas com um erro em três partes;
- Soluções oficiais e próprias compartilham o mesmo registro e são indistinguíveis em tempo de execução;
- Matematicamente corresponde às seis estratégias de inversão da equação de operadores `f = g + Kf` (exata / estocástica / local / regularizada / iterativa / espectral): adicionar uma capacidade é declarar uma tripla, não remendar o laço de renderização.

### GPU: três caminhos, três estados

| Backend | Estado | Evidência |
| --- | --- | --- |
| **Vulkan** | Funciona de verdade | Pipelines compute + ray tracing; verificável sem GPU no ICD de software lavapipe do Mesa; a saída de `render_scene` é **idêntica byte a byte (0 diferença)** à referência em CPU; `is_available()` é uma autoverificação compute ∧ render |
| **Metal** | Código pronto (sem backend Metal independente, não ativado), não verificado em hardware | Port isomórfico concluído (ativo histórico), `is_available()` sempre false |
| **WebGPU** | Código pronto (T1/T2/T3 verdes), a superfície suportada continua apenas Chrome/Edge; T3 passa 19/19 em dois dispositivos (mesmos bytes de wasm) (nenhum é de marca Chrome/Edge, então o item de marca segue pendente) | Avaliação de viabilidade feita (4–6 pessoas-dia de port), caminho de render em T03; 19/19 em dispositivos reais (4 ambientes de navegador / 2 dispositivos) |

<a id="engineering"></a>
## Fatos de engenharia

Alguns hábitos de engenharia, adquiridos no caminho — não um manifesto:

- **Sem código de terceiros**: as dependências de execução e de teste são todas `path` dentro do repositório; sem `build.rs`, sem link nativo, sem rede na compilação. O motivo é simples: não queríamos. O custo: cada formato, algoritmo, fonte e codec é escrito aqui.
- **Saída determinística bit a bit**: IDCT de ponto fixo, sequências de amostragem fixas, um hash de configuração de quatro dimensões; a mesma entrada dá os mesmos bits em qualquer plataforma. Veio junto com a renderização, não era um objetivo extra.
- **Distribuição em arquivo único**: todo o código é fundido em um texto UTF-8 e restaurado com `node unpack.cjs`. Só porque enviar e baixar um arquivo é mais prático — nada além disso.

Como o determinismo é verificado: fechamento de assinaturas (mudar um parâmetro deve mudar a chave de cache), pontos fixos de bytes (ida e volta USD / WAV, bitstream EXR contra o OpenEXR oficial), ida e volta do empacotamento (empacotar duas vezes dá o mesmo SHA-256; descompactar compara cada byte), valores de ouro nos testes (tolerância 1e-6, resíduo medido 4,53e-7).

<a id="architecture"></a>
## Arquitetura

```mermaid
flowchart LR
    IN["Entrada<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Composição<br/>prism-dsl<br/>grafo de nós · canais · linha do tempo"]
    DSL --> RT["Avaliação<br/>raster 2D · path tracing 3D<br/>física · partículas · arte generativa"]
    DSL --> AU["Áudio<br/>prism-audio<br/>síntese · arranjo · mixagem"]
    RT --> FX["Pós<br/>grade · bloom · denoise · NPR"]
    FX --> OUT["Entrega<br/>PRMV · ffmpeg · sequências EXR"]
    AU --> OUT
```

30 crates, agrupados por responsabilidade:

| Grupo | Crates |
| --- | --- |
| Núcleo | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| E/S de mídia | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Renderização | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` |
| Animação / generativo | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Texto / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| Avançado | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Sidecar (feature gate) | `prism-ffi-hwenc` |

Estrutura após desempacotar:

| Caminho | Conteúdo |
| --- | --- |
| `src/` | Código dos 30 crates (no repositório `crates/`, reorganizado para a distribuição) |
| no pacote `Compliance/` | Verificação de zero dependências, avisos de terceiros, registro de ativos |
| `开发者指南.md` | Guia do desenvolvedor autônomo: início / arquitetura / núcleo matemático / portões / extensão |
| `tools/` | Scripts de portões e empacotamento |
| `examples/` | Exemplos `.prism` e pacotes de nós (lidos com `include_str!`; se faltar, não compila) |
| `.github/workflows/` | Configuração de CI |

> Os documentos de design (`docs/设计/`) ficam apenas no repositório completo do publicador e não são distribuídos; o crate de demonstração `prism-anim-demo` também não vai no pacote.

<a id="build-test"></a>
## Compilar, testar e portões

```bash
cargo test --workspace --release      # 5016 passed / 0 failed / 0 ignored
cargo xtest                           # alias equivalente
cargo test -p prism-core --release    # teste rápido de um crate

node tools/ghost_guard.mjs --check    # defesa de escrita fantasma: G1 redefinição / G2 superconjunto estrito / G3 documentação de topo / G4 compilação
node tools/hygiene_scan.mjs           # higiene: lista cada termo interno restante (arquivo:linha), exit 1 se houver
node tools/compliance_check.mjs       # autoverificação de conformidade: deve passar 9/9
node tools/compliance_check.mjs --self-test  # prova reversa: deve falhar, mostrando que o critério discrimina
node tools/pack_source_txt.mjs --verify      # ida e volta de empacotamento, byte a byte
```

- Suíte completa: **5016 passed / 0 failed / 0 ignored**, 262 seções de teste, todos os núcleos (release).
- A CI tem sete jobs: defesa de escrita fantasma, compilação + testes completos, build wasm32, checagem estática WGSL, interoperabilidade de bitstream com o OpenEXR oficial, verificação cruzada em host Node, tamanho do pacote + tendência do primeiro frame.
- A varredura de higiene ainda tem ocorrências: a camada de documentação distribuída está limpa, o resto está em comentários de código e arquivos só do repositório. O script existe para que o restante fique **visível e corrigível peça por peça**, não para fingir que está tudo limpo.

### Portões anti-falso-verde

Quatro scripts de portão sem dependências (só Node): defesa contra escrita fantasma (com autoteste reverso), varredura de higiene open source, autoverificação de conformidade (9/9 aprovadas mais 8/8 provas de que o critério falha quando deve) e verificação de ida e volta do empacotamento. Um portão tem exatamente dois resultados — passa ou falha — e “parece bom” não é um deles. **Um verde falso é mais perigoso que uma falha.**

<a id="boundaries"></a>
## Limites honestos

| Limite | Estado | Saída | Prova / ponto de rejeição |
| --- | --- | --- | --- |
| DNG `Compression=1/7/8` (incl. 32946 Deflate) | 1/7/8 suportado (incl. 32946 Deflate) ; modelos de câmeras reais não validados por amostra | Nenhuma conversão necessária ; amostras de câmeras reais podem adicionar golden (valores não suportados 6/34892/34712/52546 rejeitados estruturalmente) | `raw.rs:3282,3287` (leitor reparte 1/7/8/32946) + `raw_dng_synth.rs:260` (synth suporta 1/7/8/32946) + 设计 §7.3 / Q10 (registro de dispositivos reais) |
| mp3 / AAC / FLAC | Decodificação via sonda de ffmpeg externo; codificação não implementada internamente | Instalar ffmpeg, ou ficar em WAV | `README.md:213` (codificação AAC/mp3 não interna, via ffmpeg) |
| Rasterização de caminhos vetoriais 2D na GPU | Acesa: kernels compute Vulkan SPIR-V e WebGPU/WGSL equivalentes, idênticos bit a bit ao scanline de CPU | Não é preciso assar bitmap; a máscara em resolução completa por quadro usa a GPU por padrão e recorre à CPU na ausência de dispositivo | Dispositivo real llvmpipe, 9 casos com 0 bytes diferentes e repetições idênticas bit a bit, desvio máximo 1,79e-7 ante uma referência f64 de área exata; um controle negativo que altera um coeficiente do kernel faz o critério falhar e prova execução GPU real. Primitivas curvas 3D mantêm seu percurso GPU por pilha e ficam fora desta linha |
| Metal | Código pronto (sem backend Metal independente, não ativado) ; `is_available()` sempre false, não verificado em hardware | Ligar quando houver hardware Apple e uma tarefa de backend independente | `prism-gpu/src/metal/mod.rs:9,192` (is_available sempre false) + `metal/render.rs:1` (não aceso) + 设计 §7.2 linha Metal |
| WebGPU | Código pronto (T1/T2/T3 verdes), a superfície suportada continua apenas Chrome/Edge; **19/19 em 4 ambientes de navegador / 2 dispositivos / 2 builds** (incl. Edge for Android 153), adaptador de hardware confirmado (`isFallbackAdapter=false`); **desktop não testado** | uma execução real no Chrome/Edge de desktop encerra (cerca de 5 minutos) | (condicionalmente viável, Chrome/Edge primeiro) + 设计 §7.2 linha WebGPU (19/19 no dispositivo) |
| Codificação em hardware | Esqueleto de sondagem para três plataformas, sem implementação (pronto para vincular aguardando C-2) | Preencher por plataforma alvo | `prism-ffi-hwenc/src/lib.rs:14` (não linka biblioteca de plataforma) + 设计 §7.2 linha 硬件编码 |
| Aceleração GPU | Registrada aguardando verificação : correção verificada só no lavapipe ; aceleração GPU real não medida, nenhum número escrito (lavapipe é um pseudovalor) | Medir no hardware alvo | `README.md:228` (ICD de software lavapipe, nenhum GPU para verificar) + 设计 §7.2 linha GPU 加速比 (nenhum número permitido) |
| Varredura de higiene | Ocorrências existentes em comentários (C-3 removido desta versão ; gate mantido) | Limpar uma a uma ; o script rastreia | `README.md:299,307` (gate hygiene_scan, camada de documentação esvaziada) + C-3 removido (设计 §6.2) |

Não são itens de “depois”. Hoje não são suportados, explicitamente. Melhor aqui do que escondido em uma issue.

<a id="compliance"></a>
## Conformidade

As dependências de código de terceiros são zero, verificadas por autoverificação:

- **C1 Zero código de terceiros**: as dependências de execução e teste são todas `path` dentro do repositório; sem `build.rs`, sem diretivas de link nativo; `Cargo.lock` contém apenas pacotes do repositório.
- **C2 Registro de ativos completo**: as cinco entradas de ativos têm os campos da tabela principal; as fontes são distribuídas sob SIL OFL 1.1 com o texto completo da licença junto à fonte em `src/prism-text/font_data/LICENSE`.
- **C3 Avisos de terceiros**: `Compliance/THIRD-PARTY-NOTICES.md` separa explicitamente “ativos de dados ≠ dependências de código”.

<a id="license"></a>
## Licença

Apache License 2.0, veja [`LICENSE`](../LICENSE).

Ao redistribuir, mantenha os avisos e o registro de ativos em `Compliance/`.

<sub>A imagem principal e a captura do DSL foram renderizadas pelo próprio motor; os parâmetros estão nas legendas e em [`docs/gallery/gallery.rs`](gallery/gallery.rs).</sub>

