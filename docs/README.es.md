<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Motor multimedia procedural</h3>

<p align="center">
  <sub>Decodificar · Componer · Trazar rayos · Simular · Sintetizar · Codificar &nbsp;|&nbsp; Fotograma · Secuencia · Cort final</sub>
</p>

<p align="center">
  <a href="../README.md">中文</a>
  · <a href="README.en.md">English</a>
  · <a href="README.de.md">Deutsch</a>
  · <b><a href="README.es.md">Español</a></b>
  · <a href="README.fr.md">Français</a>
  · <a href="README.ja.md">日本語</a>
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
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Bodegón renderizado por Prism Engine">
</p>

<p align="center">
  <sub>No es una maqueta: salida del motor, 1200×675 · 256 spp · trazado de rayos + BSDF físico + mapeo de tonos ACES. Fuente de la escena: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>1017</b> archivos · <b>37</b> crates · <b>411 mil</b> líneas de Rust · <b>5319</b> pruebas · <b>25,09 MiB</b> en un solo archivo</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Contenido</summary>

- [Qué puede hacer el motor](#capabilities)
- [En marcha en tres minutos](#quickstart)
- [Escribir una escena](#one-scene)
- [O simplemente la API de Rust](#rust-api)
- [Algunos diseños que merece la pena explicar](#internals)
- [Compromisos de ingeniería](#engineering)
- [Arquitectura](#architecture)
- [Compilación y puertas](#build-test)
- [Límites honestos](#boundaries)
- [Cumplimiento](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## Qué puede hacer el motor

Prism Engine ensambla en una sola canalización la decodificación, la composición, el trazado de rayos, la simulación física, la síntesis de audio y la codificación del cort final. Se le alimenta un archivo de escena `.prism` o se llama desde Rust; la salida es un fotograma, una secuencia de fotogramas o un cort final.

El fotograma y el vídeo parten de la misma descripción de escena. Congelar un instante da un fotograma; avanzar por la línea de tiempo y grabar da un vídeo. Ambos recorren la misma vía de evaluación.

Abajo se recorre por etapas; la lista completa está en el código fuente.

### Lectura

Mapas de bits: PNG (8/16 bits, inversión de filtro), JPEG baseline (IDCT de coma fija, bit a bit idéntico entre plataformas), EXR (lectura/escritura, familias de compresión, DWA), RAW de cámara y GIF/APNG fotograma a fotograma. El sonido se lee de WAV.

Los formatos de escena cubren glTF, OBJ y USDA, y también se pueden decodificar los formatos binarios USD `.usdc` y `.usdz`; la escritura de exportación cubre igualmente glTF / OBJ / USD, con ida y vuelta sin pérdida. Los grafos de nodos MaterialX leen 21 tipos de nodo, 45 alias y 17 ranuras BSDF. Las fuentes se cargan como TTF/OTF con una reserva de cuatro niveles: integrada → usuario → subconjuntos semilla multiescritura → símbolos matemáticos.

### Composición y dibujo

La composición cubre análisis OpenType, modelado GSUB/GPOS, bidireccionalidad UAX #9, cuatro formas árabes y disposición vertical. El formato de fórmulas admite superíndices/subíndices, fracciones, raíces, matrices y operadores grandes. El DSL compila v1/v2 en un grafo de tripletas. Encima se sitúan cinco combinadores de alto nivel (cabecera / rótulo inferior / pantalla dividida / Ken Burns / morph entre escenas), además de cuatro transiciones y morph, todos muestreables en cualquier instante.

El renderizado usa trazado de rayos con BSDF físicos: difuso, especular, vidrio, metal y subsuperficie. El vidrio y el metal pasan por inversión estocástica (serie de Neumann, Monte Carlo). Los volúmenes usan el modelo heterogéneo de Woodcock. El lado de renderizado ofrece además renderizado espectral, denoising SVGF-OIDN, muestreo adaptativo por píxel, cámaras físicas con distorsión / flare, ACEScg y perfiles de estilo NPR; los criterios de cola larga son alcanzables desde la cadena de entrega.

La intersección sigue dos vías. Esferas, cilindros, conos, toros y superficies de revolución usan soluciones analíticas, con ecuaciones cuárticas resueltas por la forma cerrada de Ferrari; en la GPU esto se convierte en triangulación controlada por tolerancia de cuerda más un SAH-BVH, con diferencia cero en los cuatro primitivos. Las mallas triangulares usan un SAH-BVH con ordenación estable para una construcción determinista. Las mallas también se pueden hornear a SDF para booleanas, deformación de dominio y colisión exacta.

La canalización de texturas cubre UV, filtrado bilineal y trilineal, 7 niveles mip, mapas de normales y rugosidad y decodificación sRGB. La iluminación es entorno HDR más muestreo de importancia IBL con MIS. El resto incluye instanciación geométrica (ranuras de instancia de 112 B más BLAS local compartido), subdivisión Catmull-Clark y desplazamiento, muestreo adaptativo por píxel, medios participantes multirregión (regiones disjuntas más un orden total de prioridad), geometría de hebras de cabello y muestreo de Marschner.

La capa de expresión usa 10 primitivos ciegos al píxel (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, opcionalmente `func_φ`) para describir cualquier película integrable; los primitivos son totales, no truncan y se pueden anidar arbitrariamente, con `Track::Field` como salida general, completo bajo L¹. Encima hay 19 bloques listos para usar (divulgación matemática, cortes emocionales, 3D, visualización de datos, gráficos en movimiento) que cubren aproximadamente el 99 % de las necesidades cotidianas. Ampliar una familia Track usa la tabla de declaración `register_track!`, que concentra en un solo lugar los cinco puntos a cambiar y comprueba la exhaustividad en tiempo de compilación; `Viewport` / `GroupTrack` admiten composición recursiva anidada, y el contexto de evaluación de campo incorpora ahora tiempo continuo y resolución. En el lado de aproximación ofrece aproximación racional (división de función total), métodos espectrales (sin / cos / exp), wavelets (Haar) y optimización polinómica (cambio de base Cheb): las familias de polos Padé se reconstruyen exactamente, las familias analíticas convergen exponencialmente y el cambio de base Cheb reduce el error de forma medible, con documento de demostración matemática. En el lado geométrico están los contornos marching squares, las icospheres procedurales, una cámara 3D, scale_ruler / gauge / board3d y un conjunto de verbos de modelado 3D (extrude / bevel / inset / loopcut / knife / bridge, decimate / remesh, skinning de esqueleto, Bezier / NURBS / loft) y un registro de 35+ bloques; la completitud 3D es una afirmación de capacidad constructiva, no un argumento de aproximación.

### Movimiento

Los sólidos rígidos, blandos, tejidos, articulaciones, fluidos y fracturas comparten un único solucionador XPBD: esencialmente seis conjuntos de parámetros del mismo bucle de proyección de restricciones. Además: humo FLIP, sistemas de partículas (con AudioReactive), restricciones y sombreado de cabello, campos de flujo, L-systems, autómatas celulares, reacción-difusión, fractales, Voronoi y muelles en forma cerrada con keyframes.

### Corrección de color y sonido

La corrección secundaria usa selecciones HSL más curvas RGB. Hay presets cinematic, film y anime, con parámetros para cada una de las tres calidades borrador / estándar / película. Además de blur, bloom, vignette, aberración cromática, sharpen, glitch y dissolve, están la halación, el grano de película a dos escalas derivado en el espacio de píxel y un reductor de ruido tres en uno. NPR ofrece cuatro perfiles de estilo: toon, watercolor, halftone, oil. La gestión de color cubre las funciones de transferencia PQ/HLG, la conversión entre sRGB lineal y ACEScg, la transformación de salida ACES y convertir config.ocio en una LUT 1D/3D de coma fija Q24.

El sonido es un núcleo DAW integrado: osciladores PolyBLEP antialiasing, envolventes ADSR en forma cerrada, 4 presets de ánimo, biblioteca de escalas y 12-TET, una máquina de estados de gramática funcional para progresiones de acordes con conducción de voces, arpegiador, caja de ritmos por pasos y una rejilla de compás y tiempo. También análisis SMF escrito a mano, sampler SFZ, síntesis granular, modelado físico, panorámica espacial, cadenas de efectos, mezcla multipista y limitación contra picos. Se admiten beat / onset / FFT, horneado AudioReactive y normalización de sonoridad. WAV de 16/24/32 bits con ida y vuelta bit a bit exacta. El lado de audio cuenta además con un sistema de expresión E* unidimensional (`AudioExpr`) para síntesis, mezcla, espacialización y cadenas de efectos: cualquier audio puede producirse.

### Salida e integración

Un contenedor PRMV privado (v2/v3, v3 lee v1/v2) con codificación temporal de fotogramas I/P, control de tasa water-filling más estimación de movimiento subpíxel qpel, medido en PSNR +2,577 dB y −21,6 % de tamaño. Los contenedores y códecs están escritos en casa para FLAC, MKV y MP4 (sin crates de terceros, flujos de bits reales reproducibles), y en Metal se usa VideoToolbox con flujos reales; MJPEG ha dejado de ser el valor por defecto y se admiten multicontenedores AVI / MP4 / MKV. También hay secuencias EXR, una granja de fotogramas multiproceso (reanudable, MD5 paralelo == MD5 serie) y mapeo temporal NLE con keyframes.

Los puntos de entrada incluyen tres herramientas MCP stdio (`scene_check` / `render_submit` / `diagnose`), un SDK de nodos con negociación de versión semántica más un paquete de nodos de ejemplo, una CLI (`render` / `preview` / `film` y otros subcomandos), un editor interactivo con dos niveles de vista previa (Draft patrones geométricos, Real spp bajo, misma fuente que el cort final, bit a bit idéntico, con incrementos por firma de subgrafo), un visor de código Web (código a la izquierda, imagen a la derecha, dos niveles conmutables, IA por MCP externo), manifiestos batch como producto cartesiano y un esqueleto de sonda de codificador por hardware para tres plataformas (VideoToolbox / NVENC / VAAPI). Una descripción unificada de película hace de imagen, audio, campo, sonda, AOV y estado de interacción pistas de primera clase, con tres modos compartiendo un único árbol de estado; las capacidades antes desconectadas son ahora todas invocables desde la cadena de entrega, y la pista de audio se verifica con ffprobe como PCM real no silencioso.

Al margen están el arte generativo (campos de flujo, L-systems, autómatas celulares, reacción-difusión, Mandelbrot, Voronoi, dibujo vectorial y gráficos) y una capa determinista de inferencia IA simulada (storyboard / subtítulos / indicaciones de color): los pesos del modelo se leen como datos, la multiplicación y suma se escriben a mano y no se importa ningún framework de ML. Además hay gemelos digitales (importación CSV / campo de vóxeles, acoplamiento optotérmico y de deformación por fuerza, sondas, RIR acústica de sala arbitraria), datos sintéticos (AOV / G-Buffer de 15 canales, aleatorización de dominio, pipeline de datasets, 4K HEVC), juegos (entrada / máquina de estados / repetición, destrucción, primitivas de juego, mix dinámico, demo jugable) y un terminal de archivo único (HTML sin conexión de 1,49 MiB, herramienta de anotación, persistencia).

Los límites de cada capacidad están en [Límites honestos](#boundaries).

<a id="quickstart"></a>
## En marcha en tres minutos

```bash
# 1. Obtener el paquete de código de un solo archivo y verificar su SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/prism-engine-v4.0.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/SHA256SUMS.txt
grep 'v4.0.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Extraer el script de desempaquetado incrustado (solo Node 18+, sin npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v4.0.0-source.txt > unpack.cjs
node unpack.cjs                    # restaura 1017 archivos

# 3. Compilar y ejecutar la suite completa de pruebas
cargo test --workspace --release     # 5319 passed / 0 failed

# 4. No escribir nada, solo verlo renderizar
cargo run -p prism-app --release     # escena de demostración integrada
```

Tras desempaquetar se obtiene un workspace Cargo estándar (37 crates bajo `src/`); a partir de ahí se comporta como cualquier proyecto Rust. La primera compilación tarda unos minutos.

> Ruta más corta: omitir los pasos 1 y 2 y simplemente ejecutar `cargo run -p prism-app --release` en el repositorio completo del publicador.

<a id="one-scene"></a>
## Escribir una escena

`.prism` es el lenguaje de descripción de escenas del motor. Abajo hay una toma de tres segundos completa y directamente renderizable: esfera, material, cámara orbital, luz direccional, duración, corrección y especificación de salida, todo en el mismo archivo de texto.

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # secuencia de fotogramas
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # película completa en una llamada
```

Una primera línea `// prism-dsl 2` activa el frontend V3.0: forma de un solo archivo (recursos fijados por hash de contenido), `seed` y `finish` como campos de primera clase y cualquier parámetro gobernable en el tiempo mediante canales con nombre. Sin cabecera de versión, o con `// prism-dsl 1`, se mantiene la vía v2 con salida bit a bit idéntica. `render` compila, evalúa fotograma a fotograma y codifica directamente en un contenedor, sin fotogramas intermedios en disco. Los nodos no admitidos producen un error explícito `R5xxx`, nunca un salto silencioso.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Fotograma de título renderizado desde DSL">
  <sub>Fotograma 10 de `examples/w2d_showcase.prism`: una esfera 3D, una capa de texto, una corrección y una pista de fundido comparten una sola línea de tiempo.</sub>
</p>

<a id="rust-api"></a>
## O simplemente la API de Rust

Si prefieres no escribir DSL, llama directamente a la biblioteca. Este es el esqueleto de la imagen principal; la escena completa tiene 190 líneas, véase [`docs/gallery/gallery.rs`](gallery/gallery.rs).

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
    Vec3::new(0.0, 1.2, 4.8),   // ojo
    Vec3::new(0.0, 0.72, 0.0),  // objetivo
    Vec3::new(0.0, 1.0, 0.0),   // arriba
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 256 muestras por píxel, hasta 10 rebotes

// Un píxel: escena, cámara, contexto de muestreo, coordenada de píxel, resolución, parámetros
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` es una función pura: entran escena, cámara, contexto de muestreo y coordenada de píxel; sale RGB lineal. Con los mismos parámetros devuelve bits idénticos sea cual sea el hilo o el orden de llamada, así que el renderizado paralelo no necesita sincronización.

<a id="internals"></a>
## Algunos diseños que merece la pena explicar

Lo siguiente es infraestructura interna del motor y no tiene que ver con la compatibilidad de formatos.

### Por qué el sonido puede colgarse de la misma línea de tiempo

Lo que puede hacer el sonido está en la sección anterior; aquí se explica cómo funciona:

- **Cada función es una función pura de sus parámetros**: la misma partitura recalculada en cualquier posición de búsqueda produce muestras bit a bit idénticas, sin depender del historial de reproducción
- **AudioReactive se hornea en una función pura por fotograma**: el fotograma N lee una ventana fija, de modo que saltar, reproducir hacia atrás o dividir en bloques paralelos no cambia el resultado
- **La mezcla es álgebra lineal paralela sin conexión**: suma multipista más fundidos y limitación contra picos, sin máquina de estados oculta

> Límite: la codificación AAC/mp3 no se implementa en casa (historial de patentes más esfuerzo); pasa por ffmpeg externo.

### Un registro de kernels definibles

Cada tipo de nodo del motor es una solución particular de una tripleta «kernel + retícula + dual». Terceros pueden registrar nuevas soluciones estáticamente con `registry!`, sin tocar el núcleo del motor:

- Inclusión estática: la macro se expande dentro del crate que la define; se prohíben `inventory` y las macros de procedimiento, para mantener cero dependencias
- El registro aplica una comprobación de tres preguntas (forma del kernel / retícula / dual); las respuestas incompletas se rechazan con un error de tres partes
- Las soluciones oficiales y las personalizadas comparten un único registro y son indistinguibles en tiempo de ejecución
- Matemáticamente corresponde a las seis estrategias de inversión de la ecuación de operador `f = g + Kf` (exacta / estocástica / local / regularizada / iterativa / espectral). Añadir una capacidad es declarar una tripleta, no parchear el bucle de renderizado

### GPU: tres backends, todos funcionan de verdad

| Backend | Estado | Evidencia |
| --- | --- | --- |
| **Vulkan** | Funciona de verdad | Canalizaciones compute + render; funciona en lavapipe, salida **bit a bit idéntica (diferencia 0)** a la referencia CPU; `is_available()` es una doble autocomprobación compute ∧ render. Un trazador wavefront de cinco etapas (`render_wavefront_frame`, kernels generate / extend / connect / shade / accumulate) tiene diferencia 0 píxel a píxel frente al megakernel, 4 frente a 8 rebotes a PSNR 47,23 dB |
| **Metal** | Funciona de verdad | Compute + render reales en macOS 26 Apple Paravirtual, comparación bit a bit con la referencia CPU |
| **WebGPU** | Funciona de verdad | Ejecución real en SwiftShader + Chromium con interfaz, contrastada con la referencia CPU; cadena de entrega disponible |

Los tres backends ejecutan compute real + kernels representativos en hardware real, se prohíbe SKIP y se conserva la autocomprobación anti-falso-verde.

<a id="engineering"></a>
## Compromisos de ingeniería

Algunos compromisos que atraviesan el desarrollo:

- **Sin dependencias de código de terceros**: las dependencias de ejecución y prueba son todas `path` internas al repositorio; sin `build.rs`, sin enlazado nativo y la compilación no accede a la red. El coste es que cada formato, algoritmo, fuente y códec se escribe aquí.
- **Salida bit a bit determinista**: IDCT de coma fija, secuencias de muestreo fijas y un hash de configuración de cuatro dimensiones; la misma entrada da los mismos bits en cualquier plataforma.
- **Distribución de un solo archivo**: todo el código se fusiona en un texto UTF-8 y se restaura con `node unpack.cjs`, para que subir y descargar un solo archivo sea cómodo.
- **Rechazo explícito de entradas inválidas**: los pasos de física (XPBD / SPH / pelo / movimiento de cámara) devuelven errores estructurados ante valores no finitos o no positivos; la construcción del acoplamiento de campos (`CoupledState::new`) rechaza temperatura ambiente y campos de iluminación/tensión no finitos (TW2008 / TW2009); la divergencia la captura `DivergenceDetector`. Las entradas límite nunca producen NaN en silencio.

Cómo se comprueba el determinismo: cierre de firma (cambiar un parámetro debe cambiar la clave de caché), puntos fijos de bytes (idas y vueltas de USD/WAV, bitstream EXR comparado con el OpenEXR oficial), ciclo de empaquetado (empaquetar dos veces da la misma SHA-256; desempaquetar compara byte a byte) y valores dorados de prueba (tolerancia 1e-6, residuo medido 4,53e-7). En CPU, SIMD cubre x86_64 AVX2 y aarch64 NEON con un fallback escalar, y la identidad de bits entre rutas es una línea roja; en GPU, el benchmark del kernel físico wavefront funciona de verdad en los tres backends. La SHA-256 del paquete de código v4.0.0 es `def1cd5324504065232f6da36ed9ece8006e12f191ab7467d02ec944ad8d8e95`.

<a id="architecture"></a>
## Arquitectura

```mermaid
flowchart LR
    IN["Entrada<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Composición<br/>prism-dsl<br/>grafo de nodos · canales · línea de tiempo"]
    DSL --> RT["Evaluación<br/>raster 2D · trazado 3D<br/>física · partículas · arte generativo"]
    DSL --> AU["Audio<br/>prism-audio<br/>síntesis · arreglo · mezcla"]
    RT --> FX["Post<br/>corrección · bloom · denoise · NPR"]
    FX --> OUT["Salida<br/>PRMV · ffmpeg · secuencias EXR"]
    AU --> OUT
```

37 crates agrupados por responsabilidad:

| Grupo | Crates |
| --- | --- |
| Núcleo | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| E/S de multimedia | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Renderizado | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` · `prism-v4render` |
| Animación / generativo | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Texto / UI | `prism-text` · `prism-code` · `prism-app` |
| Avanzado | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Multidominio / entrega | `prism-twin` · `prism-synth` · `prism-game` · `prism-terminal` · `prism-webview-wasm` · `prism-film` |
| Sidecar (feature gate) | `prism-ffi-hwenc` |

Estructura de directorios tras desempaquetar:

| Ruta | Contenido |
| --- | --- |
| `src/` | Código de los 37 crates (llamado `crates/` en el repositorio, reorganizado para la distribución) |
| `Compliance/` incluido | Verificación de cero dependencias, avisos de terceros, registro de recursos |
| `开发者指南.md` | Guía del desarrollador: inicio / arquitectura / núcleo matemático / puertas / extensión |
| `tools/` | Scripts de puertas y empaquetado |
| `examples/` | Ejemplos `.prism` y paquetes de nodos (leídos con `include_str!`; si falta un archivo, la compilación falla) |
| `.github/workflows/` | Configuración de CI |

> Los documentos de diseño (`docs/设计/`) solo están en el repositorio completo del publicador y no se distribuyen; el crate de demostración `prism-anim-demo` tampoco se empaqueta.

<a id="build-test"></a>
## Compilación y puertas

```bash
cargo test --workspace --release      # 5319 passed / 0 failed / 0 ignored
cargo xtest                           # alias equivalente
cargo test -p prism-core --release    # prueba de humo de un solo crate

node tools/ghost_guard.mjs --check    # defensa contra escritura fantasma: G1 redefinición / G2 superconjunto estricto / G3 docs de nivel superior / G4 compilación
node tools/hygiene_scan.mjs           # higiene: lista cada término interno restante (archivo:línea), exit 1 si hay coincidencia
node tools/compliance_check.mjs       # autocomprobación de cumplimiento: debe pasar 9/9
node tools/compliance_check.mjs --self-test  # contraprueba: debe fallar, demostrando que los criterios discriminan
node tools/pack_source_txt.mjs --verify      # ciclo de empaquetado y desempaquetado, byte a byte
```

- Suite completa: 5319 passed / 0 failed / 0 ignored, 292 bloques de prueba, todos los núcleos (release).
- CI con siete trabajos en verde: defensa contra escritura fantasma, compilación + pruebas completas, compilación wasm32, pruebas de host Node, comprobación de interoperabilidad DWA, comprobación estática WGSL, pipeline de cálculo macOS Metal.
- El escaneo de higiene aún tiene coincidencias: la capa de documentación distribuida está limpia, el resto está en comentarios de código y archivos solo del repositorio. El script mantiene los restos visibles y corregibles uno a uno, sin fingir que todo está limpio.

Cuatro scripts de puertas sin dependencias (solo Node): defensa contra escritura fantasma (incluida contraprueba inversa), escaneo de higiene de código abierto, autocomprobación de cumplimiento (9/9 superados más 8/8 pruebas de que los criterios se activan) y ciclo de empaquetado. Una puerta tiene exactamente dos resultados: pasar o fallar.

<a id="boundaries"></a>
## Límites honestos

Esto es lo que hoy no se admite explícitamente o se admite solo en parte:

- **Compresión DNG**: admite `Compression=1/7/8` (incluido 32946 Deflate), pero los modelos de cámara reales no se han validado con muestras; los valores 6/34892/34712/52546 se rechazan estructuralmente.
- **mp3 / AAC**: la decodificación pasa por sonda ffmpeg externa; la codificación no se implementa en casa; FLAC está escrito en casa (sin crates de terceros, flujos de bits reales reproducibles). Instala ffmpeg o quédate con WAV.
- **Rasterizado de rutas vectoriales 2D en GPU**: activado; Vulkan SPIR-V y WebGPU/WGSL compute siguen la misma fórmula, bit a bit idénticos a la línea de escaneo CPU; conmuta automáticamente a CPU si no hay dispositivo. Los primitivos curvos 3D usan el recorrido de pila GPU existente y quedan fuera de este punto.
- **Metal**: compute + render reales en macOS 26 Apple Paravirtual, comparación bit a bit con la referencia CPU; este backend solo está disponible en plataformas Apple.
- **WebGPU**: ejecución real en SwiftShader + Chromium con interfaz, contrastada con la referencia CPU, cadena de entrega disponible; requiere un entorno de navegador con WebGPU.
- **Codificación por hardware**: esqueleto de sonda para tres plataformas; Metal VideoToolbox produce flujos de bits reales.
- **Aceleración GPU**: la corrección solo se verificó en lavapipe; la aceleración GPU real no se mide y no se escribe ningún número. Los números de lavapipe son pseudovalores.
- **Escaneo de higiene**: coincidencias existentes en comentarios de código, a corregir una a una; el script las sigue.

<a id="compliance"></a>
## Cumplimiento

Las dependencias de código de terceros son cero, verificado por autocomprobación:

- **C1 Cero código de terceros**: las dependencias de ejecución y prueba son todas `path` internas al repositorio; sin `build.rs`, sin directivas de enlazado nativo; `Cargo.lock` solo contiene paquetes del repositorio.
- **C2 Registro de recursos completo**: las cinco entradas de recursos tienen todos los campos de la tabla principal; las fuentes se distribuyen bajo SIL OFL 1.1 con el texto de licencia completo junto a la fuente en `src/prism-text/font_data/LICENSE`.
- **C3 Avisos de terceros**: `Compliance/THIRD-PARTY-NOTICES.md` distingue explícitamente entre recursos de datos y dependencias de código.

Apache License 2.0, véase [`LICENSE`](../LICENSE). Al redistribuir, conserva los avisos y el registro de recursos bajo `Compliance/`.

<p align="center">
  <sub>La imagen principal y la captura DSL están renderizadas por el propio motor; los parámetros están en las leyendas y en <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
