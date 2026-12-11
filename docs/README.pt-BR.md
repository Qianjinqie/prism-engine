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
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v3.5.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Natureza morta renderizada pelo Prism Engine">
</p>

<p align="center">
  <sub>Não é uma maquete, é saída do motor: 1200×675, 256 spp, path tracing + BSDF físico + mapeamento de tons ACES. Cena: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>875</b> arquivos &nbsp;·&nbsp; <b>30</b> crates &nbsp;·&nbsp; <b>376 mil</b> linhas de Rust &nbsp;·&nbsp; <b>5016</b> testes &nbsp;·&nbsp; <b>23,74 MiB</b> em arquivo único</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Conteúdo</summary>

- [O que o motor faz](#capabilities)
- [Funcionando em três minutos](#quickstart)
- [Escrever uma cena](#one-scene)
- [Ou apenas a API Rust](#rust-api)
- [Alguns pontos que vale explicar](#internals)
- [Escolhas de engenharia](#engineering)
- [Arquitetura](#architecture)
- [Compilar e verificar](#build-test)
- [Limites honestos](#boundaries)
- [Conformidade e licença](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## O que o motor faz

O Prism Engine reúne decodificação, composição tipográfica, path tracing, simulação física, síntese de áudio e codificação final numa única pipeline. Você entrega um arquivo de cena `.prism` ou uma chamada a partir do Rust, e ele devolve um quadro, uma sequência de quadros ou um corte finalizado.

A imagem fixa e o vídeo vêm da mesma descrição de cena. Congele um instante e tem uma imagem fixa; avance ao longo da linha do tempo e grave e tem vídeo. Ambos passam pelo mesmo caminho de avaliação.

Abaixo, por etapa. A lista completa está no código-fonte.

### Ler

Imagens bitmap: PNG (8/16 bits, inversão de filtros), JPEG baseline (IDCT em ponto fixo, idêntico bit a bit em todas as plataformas), EXR (leitura e escrita, famílias de compressão, DWA), RAW de câmera e GIF/APNG quadro a quadro. O áudio lê WAV.

Formatos de cena: importação de glTF, OBJ e USDA, além das formas binárias do USD, .usdc e .usdz. Grafos de nós MaterialX cobrem 21 tipos de nó, 45 aliases e 17 slots BSDF. Fontes TTF e OTF são carregadas por uma cadeia de substituição de quatro níveis: embutida, do usuário, subconjuntos multilíngues e, por fim, símbolos matemáticos.

### Compor e renderizar

A composição cobre análise OpenType, shaping GSUB/GPOS, texto bidirecional UAX #9, as quatro formas árabes e disposição vertical. Fórmulas tratam sobrescrito e subscrito, frações, radicais, matrizes e operadores grandes. DSL v1 e v2 compilam num grafo de triplas. Acima ficam cinco combinadores: cartão de título, faixa de nome, tela dividida, Ken Burns e morph entre cenas, mais quatro transições e morph, todos amostráveis a qualquer instante.

A renderização usa path tracing com BSDFs físicos: difuso, especular, vidro, metal e subsurface. Vidro e metal usam inversão estocástica (Monte Carlo de série de Neumann). Volumes usam o modelo heterogêneo de Woodcock.

A interseção segue dois caminhos. Esferas, cilindros, cones, toros e superfícies de revolução usam soluções analíticas, com as quarticas resolvidas pela forma fechada de Ferrari. Na GPU elas viram tesselação com tolerância de corda mais SAH-BVH, com os quatro primitivos a diferença zero. Malhas triangulares usam SAH-BVH com ordenação estável para construções determinísticas. As malhas também podem ser assadas em SDF para operações booleanas, deformação de domínio e colisão exata.

O pipeline de texturas cobre UV, filtragem bilinear e trilinear, 7 níveis de mip, mapas normal e de rugosidade, e decodificação sRGB. A iluminação é ambiente HDR com amostragem de importância IBL e MIS. Entre os demais recursos estão instanciagem geométrica (slots de instância de 112 B mais BLAS local compartilhado), subdivisão Catmull-Clark com deslocamento, amostragem adaptativa por pixel, meios participantes multirregião (regiões disjuntas com ordem de prioridade), geometria de fios de cabelo e amostragem de Marschner.

A camada de expressão descreve qualquer filme integrável com 10 primitivas cegas ao pixel (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, com `func_φ` opcional). Todas são funções totais, não truncam, podem ser aninhadas livremente, são expostas por `Track::Field` e são completas para filmes integráveis sob L¹. Acima há 19 blocos prontos em cinco categorias de filme: divulgação matemática, peças emocionais, 3D, visualização de dados e motion graphics. Eles cobrem cerca de 99% das necessidades do dia a dia. Adicionar um tipo de Track usa a tabela de declaração `register_track!`, que reduz cinco pontos de edição a um e verifica a exaustividade em tempo de compilação. `Viewport` e `GroupTrack` permitem composição aninhada recursiva, e o contexto de avaliação do campo carrega tempo contínuo e resolução. Na geometria há linhas de nível marching squares, icospheres procedurais, uma câmera 3D e scale_ruler / gauge / board3d.

### Mover

Corpos rígidos, corpos moles, tecido, juntas, fluidos e fratura compartilham um único solver XPBD: seis conjuntos de parâmetros do mesmo ciclo de projeção de restrições. Além deles há fumaça FLIP, sistemas de partículas (com AudioReactive), restrições e sombreamento de cabelo, campos de fluxo, L-systems, autômatos celulares, reação-difusão, fractais, Voronoi, soluções fechadas de molas e keyframes.

### Cor e som

A correção secundária usa seleções HSL mais curvas RGB. Há presets cinematic, film e anime, com configurações separadas para os níveis rascunho, padrão e filme. Além de blur, bloom, vinheta, aberração cromática, sharpen, glitch e dissolve, há halation, grão de filme de dupla escala derivado no espaço de pixel e redução de ruído três em um. NPR tem quatro estilos: toon, watercolor, halftone e oil. O gerenciamento de cor cobre funções de transferência PQ e HLG, conversão entre sRGB linear e ACEScg nos dois sentidos, a transformação de saída ACES e a conversão de configurações OCIO em LUT 1D/3D de ponto fixo Q24.

O som é um kernel DAW embutido: oscilador PolyBLEP anti-aliasing, envelope ADSR de forma fechada, 4 presets de humor, biblioteca de escalas com 12-TET, uma máquina de estados com gramática funcional para progressões de acordes com condução de vozes, arpejador, caixa de ritmos por passo e grade de compassos e tempos. Também há parsing SMF escrito à mão, sampler SFZ, síntese granular, modelagem física, panorâmica espacial, cadeias de efeitos, mixagem multitrilha e limitação segura de picos. Análise de beat, onset e FFT, baking AudioReactive e normalização de loudness estão incluídos. WAV 16/24/32 bits faz ida e volta byte a byte.

### Saída e integração

Um contêiner PRMV privado (v2 e v3, com v3 lendo v1 e v2) carrega codificação temporal de quadros I/P, controle de taxa water-filling e estimativa de movimento subpixel qpel; o PSNR medido é +2,577 dB e o tamanho cai 21,6%. O ffmpeg é detectado em tempo de execução: se instalado, envia via stdin para H.264 ou HEVC; se não, recai para MJPEG. Também há contêineres MP4 e MJPEG, sequências EXR, uma fazenda de quadros multiprocesso com tarefas retomáveis (MD5 paralelo igual a MD5 serial) e mapeamento temporal NLE com keyframes.

Os pontos de integração são três ferramentas MCP stdio (`scene_check` / `render_submit` / `diagnose`), um SDK de nós com negociação de versão semântica e pacote de nós de exemplo, uma CLI (`render` / `preview` e outras), um editor interativo com dois níveis de prévia (Draft para padrões geométricos, Real com spp baixo, idêntico byte a byte ao quadro final) mais incrementos por assinatura de subgrafo, produtos cartesianos de manifestos em lote e um esqueleto de sondagem de codificadores de hardware em três plataformas (VideoToolbox / NVENC / VAAPI, sem backend conectado).

Ao lado há arte generativa: campos de fluxo, L-systems, autômatos celulares, reação-difusão, Mandelbrot, Voronoi, draw-on vetorial e gráficos. Há também uma camada determinista de inferência simulada para storyboard, legendas e dicas de cor: os pesos do modelo são lidos como dados, a aritmética de multiplicar e somar é escrita à mão e nenhum framework de ML é incorporado.

Os limites de cada recurso estão em [Limites honestos](#boundaries).

<a id="quickstart"></a>
## Funcionando em três minutos

```bash
# 1. Baixe o pacote de código em arquivo único e verifique o SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/prism-engine-v3.5.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/SHA256SUMS.txt
grep 'v3.5.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Extraia o script de descompactação embutido (apenas Node 18+, sem npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-source.txt > unpack.cjs
node unpack.cjs                    # restaura 875 arquivos

# 3. Compile e rode todos os testes
cargo test --workspace --release     # 5016 passaram / 0 falharam

# 4. Não escreva nada, apenas veja renderizar
cargo run -p prism-app --release     # cena de demonstração embutida
```

O que você obtém é um workspace Cargo comum (30 crates em `src/`); a partir daí se comporta como qualquer projeto Rust. A primeira compilação leva alguns minutos.

> Caminho mais curto: pule as etapas 1 e 2 e apenas rode `cargo run -p prism-app --release` no repositório completo do publicador.

<a id="one-scene"></a>
## Escrever uma cena

`.prism` é a linguagem de descrição de cenas do motor. Abaixo está um plano de três segundos, completo e pronto para renderizar: esfera, material, câmera orbital, luz direcional, duração, correção e especificação de saída, tudo num arquivo de texto.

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
    --out out/demo.mp4                                                     # filme pronto numa chamada
```

Uma primeira linha `// prism-dsl 2` ativa o frontend V3.0: forma de arquivo único (assets travados por hash de conteúdo), `seed` e `finish` como campos de primeira classe, qualquer parâmetro dirigível ao longo do tempo por canais nomeados. Sem cabeçalho de versão, ou com `// prism-dsl 1`, o caminho v2 é mantido com saída idêntica byte a byte. `render` compila, avalia quadro a quadro e codifica direto num contêiner, sem quadros intermediários em disco. Nós não suportados produzem um erro `R5xxx` explícito e nunca são ignorados silenciosamente.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Quadro de título renderizado a partir de DSL">
  <sub>Quadro 10 de <code>examples/w2d_showcase.prism</code>: uma esfera 3D, uma camada de texto, uma correção e uma faixa de fade compartilham uma única linha do tempo.</sub>
</p>

<a id="rust-api"></a>
## Ou apenas a API Rust

Se preferir pular a DSL, chame a biblioteca diretamente. Este é o esqueleto da imagem principal; a cena completa tem 190 linhas, veja [`docs/gallery/gallery.rs`](gallery/gallery.rs).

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
    Vec3::new(0.0, 1.0, 0.0),   // acima
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 256 amostras por pixel, até 10 reflexões

// Um pixel: cena, câmera, contexto de amostragem, coordenada do pixel, resolução, parâmetros
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` é uma função pura: cena, câmera, contexto de amostragem e coordenada do pixel entram, RGB linear sai. Com os mesmos parâmetros ela devolve bits idênticos em qualquer thread e em qualquer ordem de chamada, então renderização paralela não precisa de sincronização.

<a id="internals"></a>
## Alguns pontos que vale explicar

Estes pontos são infraestrutura interna do motor, fora do suporte a formatos.

### Por que o áudio pode pendurar na mesma linha do tempo

O que o áudio faz está na seção acima; aqui é como ele roda:

- **Cada função é uma função pura de seus parâmetros**: a mesma partitura recalculada em qualquer posição de busca produz amostras idênticas bit a bit, sem depender do histórico de reprodução
- **AudioReactive é assado numa função pura por quadro**: o quadro N lê uma janela fixa, então pular quadros, tocar de trás para frente ou dividir em paralelo não muda o resultado
- **A mixagem é álgebra linear paralela offline**: soma de trilhas, fades e limitação segura de picos, sem máquina de estados oculta

> Limite: codificação AAC e mp3 não é implementada internamente (histórico de patentes mais esforço) e passa pelo ffmpeg externo.

### Um registro de kernels definível

Cada tipo de nó no motor é uma solução particular de uma tripla kernel / rede / dual. Terceiros podem registrar novas soluções estaticamente com `registry!` sem tocar no núcleo do motor:

- Inclusão estática: a macro se expande dentro da crate que a define; `inventory` e proc-macros são proibidas, mantendo as dependências em zero
- O registro roda uma verificação de três perguntas (forma do kernel / rede / dual); respostas incompletas são rejeitadas com um erro de três partes
- Soluções oficiais e personalizadas compartilham um registro e são indistinguíveis em tempo de execução
- Matematicamente isso corresponde às seis estratégias de inversão da equação de operador `f = g + Kf` (exata, estocástica, local, regularizada, iterativa, espectral). Adicionar um recurso significa declarar uma tripla, não remendar o loop de renderização

### GPU: três caminhos, três estados

| Backend | Estado | Evidência |
| --- | --- | --- |
| **Vulkan** | Realmente roda | Pipelines compute e ray tracing; verificável sem GPU no ICD de software lavapipe do Mesa; a saída de `render_scene` é idêntica bit a bit (diferença 0) à referência CPU; `is_available()` é uma dupla autoverificação compute e render. Há também um path tracer wavefront de cinco estágios (`render_wavefront_frame`, com kernels generate / extend / connect / shade / accumulate): 0 diferença por pixel em relação ao megakernel no ICD de software, 47,23 dB de PSNR entre 4 e 8 reflexões. O caminho de produção não muda; a perna WebGPU não foi amostrada em execução |
| **Metal** | Código pronto (sem backend Metal próprio, não ativado), não verificado em hardware | Porta isomorfa concluída (ativo histórico), `is_available()` sempre false |
| **WebGPU** | Código pronto (T1/T2/T3 verdes), superfície suportada ainda só Chrome e Edge; T3 em 19/19 em dois dispositivos com o mesmo wasm (nenhum é marca Chrome ou Edge, então o item de marca segue pendente) | Avaliação de viabilidade concluída (4 a 6 dias-homem de porta), caminho de renderização chegou no T03; 19/19 em dispositivos reais em 4 ambientes de navegador e 2 dispositivos |

<a id="engineering"></a>
## Escolhas de engenharia

Algumas escolhas que atravessam o projeto:

- **Sem dependências de código de terceiros**: dependências de execução e teste são todas `path` internas ao repositório, sem `build.rs`, sem linkagem nativa e sem acesso à rede na compilação. O custo é que todo formato, algoritmo, fonte e codec é escrito aqui.
- **Saída determinística bit a bit**: IDCT de ponto fixo, sequências de amostragem fixas e um hash de configuração de quatro dimensões dão bits idênticos em toda plataforma para a mesma entrada.
- **Distribuição em arquivo único**: todo o código-fonte é fundido num texto UTF-8 e restaurado com `node unpack.cjs`, para que um único arquivo seja fácil de enviar e baixar.

Como o determinismo é verificado: fechamento de assinatura (mudar um parâmetro deve mudar a chave de cache), pontos fixos de byte (ida e volta de USD e WAV, EXR comparado byte a byte com o OpenEXR oficial), ida e volta de empacotamento (empacotar duas vezes dá a mesma SHA-256 e desempacotar compara cada arquivo byte a byte) e valores dourados de teste (tolerância 1e-6, resíduo medido 4,53e-7). A SHA-256 do pacote de fonte v3.5.0 é `cb3ce4d8617ad21e0e3d74c464b025bdf3ef92ca4632573526bfc094d3ba52b0`.

<a id="architecture"></a>
## Arquitetura

```mermaid
flowchart LR
    IN["Entrada<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Compor<br/>prism-dsl<br/>grafo de nós · canais · linha do tempo"]
    DSL --> RT["Avaliar<br/>raster 2D · path tracing 3D<br/>física · partículas · arte generativa"]
    DSL --> AU["Áudio<br/>prism-audio<br/>síntese · arranjo · mixagem"]
    RT --> FX["Pós<br/>correção · bloom · redução de ruído · NPR"]
    FX --> OUT["Entrega<br/>PRMV · ffmpeg · sequências EXR"]
    AU --> OUT
```

Os 30 crates, agrupados por responsabilidade:

| Grupo | Crates |
| --- | --- |
| Núcleo | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| E/S de mídia | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Renderização | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` |
| Animação / generativa | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Texto / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| Avançado | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Anexo (feature gate) | `prism-ffi-hwenc` |

Estrutura de diretórios após descompactar:

| Caminho | Conteúdo |
| --- | --- |
| `src/` | Código dos 30 crates (chamado `crates/` no repositório, reorganizado para distribuição) |
| `Compliance/` no pacote | Verificação de zero dependência, avisos de terceiros, registro de ativos |
| `开发者指南.md` | Guia de desenvolvimento: início / arquitetura / kernel matemático / gates / extensão |
| `tools/` | Scripts de gate e empacotamento |
| `examples/` | Exemplos `.prism` e pacotes de nós (lidos via `include_str!`; um arquivo faltando quebra o build) |
| `.github/workflows/` | Configuração de CI |

> Os documentos de projeto (`docs/设计/`) vivem apenas no repositório completo do publicador e não são distribuídos; a crate de demonstração `prism-anim-demo` também não entra no pacote.

<a id="build-test"></a>
## Compilar e verificar

```bash
cargo test --workspace --release      # 5016 passaram / 0 falharam / 0 ignorados
cargo xtest                           # alias equivalente
cargo test -p prism-core --release    # teste de fumaça de uma crate

node tools/ghost_guard.mjs --check    # defesa contra escrita fantasma: G1 redefinição / G2 superset estrito / G3 doc de topo / G4 build
node tools/hygiene_scan.mjs           # higiene: lista termos internos restantes e sai com 1 se houver match
node tools/compliance_check.mjs       # autoverificação de conformidade: deve passar 9/9
node tools/compliance_check.mjs --self-test  # contraprova: deve ficar vermelho, provando que os critérios discriminam
node tools/pack_source_txt.mjs --verify      # empacotar e desempacotar em ida e volta, byte a byte
```

- Total: 5016 passaram / 0 falharam / 0 ignorados, 262 binários de teste, todos os núcleos em modo release.
- A CI tem sete jobs: defesa contra escrita fantasma, build mais testes completos, build wasm32, checagem estática WGSL, interoperabilidade de bitstream com o OpenEXR oficial, contrachecagem com host Node e tendência de tamanho de pacote e primeiro quadro.
- A varredura de higiene ainda tem ocorrências: a camada de documentação distribuída está limpa, o resto fica em comentários de código e em arquivos só do repositório. O script mantém os restos visíveis e limpáveis um a um.

Quatro scripts de verificação sem dependências (só Node): defesa contra escrita fantasma com autoteste reverso, varredura de higiene open source, autoverificação de conformidade (9/9 passam mais 8/8 contraprovas) e checagem de ida e volta de empacotamento. Um gate tem dois resultados: passar ou falhar.

<a id="boundaries"></a>
## Limites honestos

O seguinte não é suportado explicitamente hoje:

- **Compressão DNG**: `Compression=1/7/8` é suportado (incluindo 32946 Deflate), mas modelos reais de câmera não foram validados com amostras. Os valores 6, 34892, 34712 e 52546 são rejeitados de forma estruturada.
- **mp3 / AAC / FLAC**: a decodificação passa por sondagem externa do ffmpeg; a codificação não é implementada internamente. Instale o ffmpeg, ou fique com WAV.
- **Rasterização de caminho vetorial 2D na GPU**: ativada, com kernels compute Vulkan SPIR-V e WebGPU/WGSL correspondentes, idêntica byte a byte à scanline CPU; sem dispositivo, recai para CPU. Primitivos curvos 3D mantêm o caminho existente de travessia de pilha da GPU e ficam fora deste escopo.
- **Metal**: código pronto, mas sem backend próprio e não ativado; `is_available()` é sempre false e não foi verificado em hardware. Pode ser conectado quando existirem hardware Apple e uma tarefa de backend próprio.
- **WebGPU**: código pronto, mas a superfície suportada continua Chrome e Edge; 4 ambientes de navegador / 2 dispositivos / 2 versões de artefato passam 19/19 cada, o adaptador de hardware está confirmado (`isFallbackAdapter=false`) e a faixa desktop não foi testada.
- **Codificação por hardware**: um esqueleto de sondagem para três plataformas, sem implementação.
- **Aceleração GPU**: correção verificada apenas no lavapipe; a aceleração real em GPU não é medida nem recebe número, pois os números do lavapipe são pseudovalores.
- **Varredura de higiene**: ocorrências existentes em comentários de código estão sendo limpas uma a uma, e o script as acompanha.

<a id="compliance"></a>
## Conformidade e licença

As dependências de código de terceiros são zero, confirmado por autoverificação:

- **C1 Nenhum código de terceiros**: dependências de execução e teste são todas `path` internas ao repositório; sem `build.rs`, sem diretivas de linkagem nativa; `Cargo.lock` contém apenas pacotes deste repositório.
- **C2 Registro de ativos completo**: as cinco entradas de ativos têm seus campos de tabela principal; fontes são distribuídas sob SIL OFL 1.1, com o texto completo da licença ao lado da fonte em `src/prism-text/font_data/LICENSE`.
- **C3 Avisos de terceiros**: `Compliance/THIRD-PARTY-NOTICES.md` distingue explicitamente ativos de dados de dependências de código.

Apache License 2.0, veja [`LICENSE`](../LICENSE). Ao redistribuir, mantenha os avisos e o registro de ativos em `Compliance/`.

<p align="center">
  <sub>A imagem principal e a captura de DSL são renderizadas pelo próprio motor; os parâmetros estão nas legendas e em <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
