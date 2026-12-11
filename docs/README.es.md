<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Motor de medios procedural</h3>

<p align="center">
  <sub>Decodificar · Componer · Path tracing · Simular · Sintetizar · Codificar &nbsp;|&nbsp; Fotograma · Secuencia · Montaje final &nbsp;|&nbsp; CPU + Vulkan</sub>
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
  <img src="https://img.shields.io/badge/crates-30-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v3.5.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Bodegón renderizado por Prism Engine">
</p>

<p align="center">
  <sub>No es una maqueta, es salida del motor: 1200×675, 256 spp, path tracing + BSDF físico + mapeo de tonos ACES. Escena: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>875</b> archivos &nbsp;·&nbsp; <b>30</b> crates &nbsp;·&nbsp; <b>376 mil</b> líneas de Rust &nbsp;·&nbsp; <b>5016</b> pruebas &nbsp;·&nbsp; <b>23,74 MiB</b> en un solo archivo</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Contenido</summary>

- [Qué hace el motor](#capabilities)
- [En pie en tres minutos](#quickstart)
- [Escribir una escena](#one-scene)
- [O solo la API de Rust](#rust-api)
- [Algunas cosas que conviene aclarar](#internals)
- [Decisiones de ingeniería](#engineering)
- [Arquitectura](#architecture)
- [Compilar y verificar](#build-test)
- [Límites honestos](#boundaries)
- [Cumplimiento y licencia](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## Qué hace el motor

Prism Engine reúne decodificación, composición tipográfica, path tracing, simulación física, síntesis de audio y codificación final en una sola canalización. Se le da un archivo de escena `.prism` o una llamada desde Rust, y devuelve un fotograma, una secuencia o un montaje terminado.

La imagen fija y el vídeo salen de la misma descripción de escena. Si congelas un instante obtienes un fotograma; si avanzas por la línea de tiempo y grabas, obtienes vídeo. Ambos recorren la misma ruta de evaluación.

Abajo va por etapas. La lista completa está en el código fuente.

### Leer

Mapas de bits: PNG (8/16 bits, inversión de filtros), JPEG baseline (IDCT de punto fijo, idéntico bit a bit en todas las plataformas), EXR (lectura y escritura, familias de compresión, DWA), RAW de cámara y GIF/APNG fotograma a fotograma. El audio lee WAV.

Formatos de escena: importación de glTF, OBJ y USDA, además de las formas binarias de USD .usdc y .usdz. Los grafos de nodos MaterialX cubren 21 tipos de nodo, 45 alias y 17 ranuras BSDF. Las fuentes TTF y OTF se cargan mediante una cadena de sustitución de cuatro niveles: integrada, de usuario, subconjuntos multilingües y, por último, símbolos matemáticos.

### Componer y renderizar

La composición cubre análisis OpenType, conformado GSUB/GPOS, texto bidireccional UAX #9, las cuatro formas árabes y la disposición vertical. Las fórmulas admiten superíndices y subíndices, fracciones, radicales, matrices y operadores grandes. DSL v1 y v2 se compilan a un grafo de tripletas. Encima se sitúan cinco combinadores: tarjeta de título, rótulo inferior, pantalla dividida, Ken Burns y morph entre escenas, más cuatro transiciones y morph, todos muestreables en cualquier instante.

El renderizado usa path tracing con BSDF físicos: difuso, especular, vidrio, metal y subsuperficie. El vidrio y el metal usan inversión estocástica (Monte Carlo de serie de Neumann). Los volúmenes emplean el modelo heterogéneo de Woodcock.

La intersección sigue dos caminos. Esferas, cilindros, conos, toros y superficies de revolución usan soluciones analíticas, con las cuárticas resueltas por la forma cerrada de Ferrari. En GPU se convierten en teselado con tolerancia de cuerda más SAH-BVH, con los cuatro primitivos a diferencia cero. Las mallas triangulares usan SAH-BVH con ordenación estable para construcciones deterministas. Las mallas también pueden hornearse a SDF para operaciones booleanas, deformación de dominio y colisión exacta.

La canalización de texturas cubre UV, filtrado bilineal y trilineal, 7 niveles de mip, mapas normales y de rugosidad, y decodificación sRGB. La iluminación es entorno HDR más muestreo de importancia IBL con MIS. Entre las demás capacidades están la instanciación geométrica (ranuras de instancia de 112 B más BLAS local compartido), subdivisión Catmull-Clark con desplazamiento, muestreo adaptativo por píxel, medios participantes multirregión (regiones disjuntas con orden de prioridad), geometría de hebras de pelo y muestreo de Marschner.

La capa de expresión describe cualquier película integrable con 10 primitivas ciegas al píxel (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, con `func_φ` opcional). Todas son funciones totales, no truncan y se anidan libremente; se exponen mediante `Track::Field` y son completas para películas integrables bajo L¹. Encima hay 19 bloques listos para usar en cinco categorías de película: divulgación matemática, piezas emocionales, 3D, visualización de datos y motion graphics. Cubren cerca del 99 % de las necesidades habituales. Añadir un tipo de Track se hace con la tabla de declaración `register_track!`, que reduce cinco puntos de edición a uno y comprueba exhaustividad en tiempo de compilación. `Viewport` y `GroupTrack` permiten composición anidada recursiva, y el contexto de evaluación del campo lleva tiempo continuo y resolución. En geometría se añaden isolíneas marching squares, icospheres procedimentales, una cámara 3D y scale_ruler / gauge / board3d.

### Mover

Los cuerpos rígidos, blandos, la tela, las articulaciones, los fluidos y la fractura comparten un único solucionador XPBD: seis conjuntos de parámetros del mismo bucle de proyección de restricciones. Además están el humo FLIP, los sistemas de partículas (con AudioReactive), las restricciones y el sombreado del pelo, los campos de flujo, los L-systems, los autómatas celulares, la reacción-difusión, los fractales, Voronoi, las soluciones cerradas de resortes y los keyframes.

### Color y sonido

La corrección secundaria usa selecciones HSL más curvas RGB. Hay ajustes preestablecidos cinematic, film y anime, con configuraciones separadas para los niveles borrador, estándar y película. Además de blur, bloom, vignette, aberración cromática, sharpen, glitch y dissolve, están el halation, el grano de película de doble escala derivado en el espacio de píxel y la reducción de ruido tres en uno. NPR ofrece cuatro estilos: toon, watercolor, halftone y oil. La gestión de color cubre las funciones de transferencia PQ y HLG, la conversión entre sRGB lineal y ACEScg en ambos sentidos, la transformación de salida ACES y la conversión de configuraciones OCIO en LUT 1D/3D de punto fijo Q24.

El sonido es un núcleo DAW integrado: oscilador PolyBLEP antimuestreo, envolvente ADSR de forma cerrada, 4 presets de ánimo, biblioteca de escalas con 12-TET, un autómata de estados con gramática funcional para progresiones de acordes con guía de voces, arpegiador, caja de ritmos por pasos y rejilla de compases y tiempos. También incluye análisis SMF escrito a mano, sampler SFZ, síntesis granular, modelado físico, panorámica espacial, cadenas de efectos, mezcla multipista y limitación segura de picos. El análisis de beat, onset y FFT, el horneado AudioReactive y la normalización de sonoridad están incluidos. El WAV de 16/24/32 bits hace ida y vuelta byte a byte.

### Salida e integración

Un contenedor PRMV privado (v2 y v3, donde v3 lee v1 y v2) lleva codificación temporal de fotogramas I/P, control de tasa water-filling y estimación de movimiento subpíxel qpel; el PSNR medido es +2,577 dB y el tamaño baja un 21,6 %. ffmpeg se detecta en tiempo de ejecución: si está instalado, envía por stdin a H.264 o HEVC; si no, recurre a MJPEG. También hay contenedores MP4 y MJPEG, secuencias EXR, una granja de fotogramas multiproceso con trabajos reanudables (MD5 paralelo igual a MD5 secuencial) y mapeo temporal NLE con keyframes.

Los puntos de integración son tres herramientas MCP stdio (`scene_check` / `render_submit` / `diagnose`), un SDK de nodos con negociación de versión semántica y paquete de nodos de ejemplo, una CLI (`render` / `preview` y otras), un editor interactivo con dos niveles de vista previa (Draft para patrones geométricos, Real con spp bajo, idéntico byte a byte al fotograma final) más incrementos por firma de subgrafo, productos cartesianos de manifiestos por lotes y un esqueleto de sondeo de codificadores de hardware en tres plataformas (VideoToolbox / NVENC / VAAPI, sin backend conectado).

Al margen está el arte generativo: campos de flujo, L-systems, autómatas celulares, reacción-difusión, Mandelbrot, Voronoi, dibujo progresivo vectorial y gráficos. Además, una capa determinista de inferencia simulada para guion gráfico, subtítulos e indicaciones de color: los pesos del modelo se leen como datos, la aritmética de multiplicar y sumar está escrita a mano y no se incorpora ningún framework de ML.

Los límites de cada capacidad están en [Límites honestos](#boundaries).

<a id="quickstart"></a>
## En pie en tres minutos

```bash
# 1. Descargar el paquete de fuente de un solo archivo y verificar su SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/prism-engine-v3.5.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/SHA256SUMS.txt
grep 'v3.5.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Extraer el script de desempaquetado incluido (solo Node 18+, sin npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-source.txt > unpack.cjs
node unpack.cjs                    # restaura 875 archivos

# 3. Compilar y ejecutar todas las pruebas
cargo test --workspace --release     # 5016 pasadas / 0 fallidas

# 4. No escribir nada, solo verlo renderizar
cargo run -p prism-app --release     # escena de demostración integrada
```

Lo que se obtiene es un workspace de Cargo normal (30 crates bajo `src/`); a partir de ahí se comporta como cualquier proyecto Rust. La primera compilación tarda unos minutos.

> Ruta más corta: saltarse los pasos 1 y 2 y ejecutar `cargo run -p prism-app --release` en el repositorio completo del publicador.

<a id="one-scene"></a>
## Escribir una escena

`.prism` es el lenguaje de descripción de escenas del motor. Abajo hay una toma de tres segundos, completa y lista para renderizar: esfera, material, cámara orbital, luz direccional, duración, corrección y especificación de salida, todo en un archivo de texto.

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
    --out out/demo.mp4                                                     # película terminada en una llamada
```

Una primera línea `// prism-dsl 2` activa el frontend V3.0: formato de archivo único (recursos bloqueados por hash de contenido), `seed` y `finish` como campos de primera clase y cualquier parámetro gobernable en el tiempo mediante canales con nombre. Sin cabecera de versión, o con `// prism-dsl 1`, se mantiene la ruta v2 con salida idéntica byte a byte. `render` compila, evalúa fotograma a fotograma y codifica directamente en un contenedor, sin fotogramas intermedios en disco. Los nodos no soportados producen un error `R5xxx` explícito y nunca se omiten en silencio.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Fotograma de título renderizado desde DSL">
  <sub>Fotograma 10 de <code>examples/w2d_showcase.prism</code>: una esfera 3D, una capa de texto, una corrección y una pista de fundido comparten una sola línea de tiempo.</sub>
</p>

<a id="rust-api"></a>
## O solo la API de Rust

Si prefieres saltarte el DSL, llama directamente a la biblioteca. Este es el esqueleto de la imagen principal; la escena completa tiene 190 líneas, véase [`docs/gallery/gallery.rs`](gallery/gallery.rs).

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

`render_pixel` es una función pura: escena, cámara, contexto de muestreo y coordenada de píxel de entrada, RGB lineal de salida. Con los mismos parámetros devuelve bits idénticos en cualquier hilo y en cualquier orden de llamada, así que el renderizado paralelo no necesita sincronización.

<a id="internals"></a>
## Algunas cosas que conviene aclarar

Estos puntos son infraestructura interna del motor, ajena al soporte de formatos.

### Por qué el audio puede colgarse de la misma línea de tiempo

Lo que puede hacer el audio está arriba; aquí se explica cómo funciona:

- **Cada función es una función pura de sus parámetros**: la misma partitura recalculada en cualquier posición de búsqueda produce muestras idénticas bit a bit, sin depender del historial de reproducción
- **AudioReactive se hornea en una función pura por fotograma**: el fotograma N lee una ventana fija, así que saltar fotogramas, reproducir hacia atrás o dividir en bloques paralelos no cambia el resultado
- **La mezcla es álgebra lineal paralela sin conexión**: suma de pistas, fundidos y limitación segura de picos, sin autómata de estados oculto

> Límite: la codificación AAC y mp3 no está implementada en casa (historial de patentes más esfuerzo) y pasa por ffmpeg externo.

### Un registro de núcleos definible

Cada tipo de nodo del motor es una solución concreta de una tripleta núcleo / retícula / dual. Terceros pueden registrar nuevas soluciones estáticamente con `registry!` sin tocar el núcleo del motor:

- Inclusión estática: la macro se expande dentro de la crate que la define; `inventory` y las proc-macros están prohibidas para mantener las dependencias en cero
- El registro ejecuta una comprobación de tres preguntas (forma del núcleo / retícula / dual); las respuestas incompletas se rechazan con un error de tres partes
- Las soluciones oficiales y las propias comparten un registro y son indistinguibles en tiempo de ejecución
- Matemáticamente corresponde a las seis estrategias de inversión de la ecuación de operador `f = g + Kf` (exacta, estocástica, local, regularizada, iterativa, espectral). Añadir una característica significa declarar una tripleta, no parchear el bucle de renderizado

### GPU: tres caminos, tres estados

| Backend | Estado | Evidencia |
| --- | --- | --- |
| **Vulkan** | Funciona de verdad | Canalizaciones compute y ray tracing; verificable sin GPU en el ICD de software lavapipe de Mesa; la salida de `render_scene` es idéntica bit a bit (diferencia 0) a la referencia CPU; `is_available()` es una doble autocomprobación compute y render. Además, un path tracer wavefront de cinco etapas (`render_wavefront_frame`, con kernels generate / extend / connect / shade / accumulate): 0 diferencia por píxel frente al megakernel en el ICD de software, 47,23 dB de PSNR entre 4 y 8 rebotes. La ruta de producción no cambia; la rama WebGPU no se muestreó en ejecución |
| **Metal** | Código listo (sin backend Metal propio, sin activar), sin verificar en hardware | Portado isomorfo completado (activo histórico), `is_available()` siempre false |
| **WebGPU** | Código listo (T1/T2/T3 en verde), superficie soportada aún solo Chrome y Edge; T3 en 19/19 en dos dispositivos con el mismo wasm (ninguno es marca Chrome o Edge, así que el punto de marca sigue pendiente) | Evaluación de viabilidad completada (4–6 días-persona de portado), ruta de renderizado aterrizada en T03; 19/19 en dispositivos reales en 4 entornos de navegador y 2 dispositivos |

<a id="engineering"></a>
## Decisiones de ingeniería

Algunas decisiones que recorren el proyecto:

- **Sin dependencias de código de terceros**: las dependencias de ejecución y de prueba son todas `path` internas al repositorio, sin `build.rs`, sin enlazado nativo y sin acceso a red al compilar. El coste es que cada formato, algoritmo, fuente y códec se escribe aquí.
- **Salida determinista bit a bit**: IDCT de punto fijo, secuencias de muestreo fijas y un hash de configuración de cuatro dimensiones dan bits idénticos en toda plataforma para la misma entrada.
- **Distribución en un solo archivo**: todo el código fuente se fusiona en un texto UTF-8 y se restaura con `node unpack.cjs`, para que un único archivo sea cómodo de subir y descargar.

Cómo se comprueba el determinismo: cierre de firma (cambiar un parámetro debe cambiar la clave de caché), puntos fijos de bytes (ida y vuelta de USD y WAV, EXR comparado byte a byte con el OpenEXR oficial), ida y vuelta de empaquetado (empaquetar dos veces da la misma SHA-256 y desempaquetar compara cada archivo byte a byte) y valores dorados de prueba (tolerancia 1e-6, residuo medido 4,53e-7). La SHA-256 del paquete de fuente v3.5.0 es `cb3ce4d8617ad21e0e3d74c464b025bdf3ef92ca4632573526bfc094d3ba52b0`.

<a id="architecture"></a>
## Arquitectura

```mermaid
flowchart LR
    IN["Entrada<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Componer<br/>prism-dsl<br/>grafo de nodos · canales · línea de tiempo"]
    DSL --> RT["Evaluar<br/>raster 2D · path tracing 3D<br/>física · partículas · arte generativo"]
    DSL --> AU["Audio<br/>prism-audio<br/>síntesis · arreglo · mezcla"]
    RT --> FX["Post<br/>corrección · bloom · reducción de ruido · NPR"]
    FX --> OUT["Entrega<br/>PRMV · ffmpeg · secuencias EXR"]
    AU --> OUT
```

Los 30 crates, agrupados por responsabilidad:

| Grupo | Crates |
| --- | --- |
| Núcleo | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| E/S de medios | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Renderizado | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` |
| Animación / generativo | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Texto / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| Avanzado | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Anexo (feature gate) | `prism-ffi-hwenc` |

Estructura de directorios tras desempaquetar:

| Ruta | Contenido |
| --- | --- |
| `src/` | Código de los 30 crates (llamado `crates/` en el repositorio, reagrupado para la distribución) |
| `Compliance/` incluido | Verificación de cero dependencias, avisos de terceros, registro de activos |
| `开发者指南.md` | Guía de desarrollo: inicio / arquitectura / núcleo matemático / verificaciones / extensión |
| `tools/` | Scripts de verificación y empaquetado |
| `examples/` | Ejemplos `.prism` y paquetes de nodos (leídos con `include_str!`; un archivo ausente rompe la compilación) |
| `.github/workflows/` | Configuración de CI |

> Los documentos de diseño (`docs/设计/`) viven solo en el repositorio completo del publicador y no se distribuyen; la crate de demostración `prism-anim-demo` tampoco entra en el paquete.

<a id="build-test"></a>
## Compilar y verificar

```bash
cargo test --workspace --release      # 5016 pasadas / 0 fallidas / 0 ignoradas
cargo xtest                           # alias equivalente
cargo test -p prism-core --release    # prueba de humo de una sola crate

node tools/ghost_guard.mjs --check    # defensa contra escritura fantasma: G1 redefinición / G2/superseto estricto / G3 documento superior / G4 compilación
node tools/hygiene_scan.mjs           # higiene: lista los términos internos restantes y sale con 1 si hay coincidencia
node tools/compliance_check.mjs       # autocomprobación de cumplimiento: debe pasar 9/9
node tools/compliance_check.mjs --self-test  # contraejemplo: debe salir rojo, probando que los criterios discriminan
node tools/pack_source_txt.mjs --verify      # empaquetar y desempaquetar ida y vuelta, byte a byte
```

- Total: 5016 pasadas / 0 fallidas / 0 ignoradas, 262 binarios de prueba, todos los núcleos en modo release.
- CI tiene siete trabajos: defensa contra escritura fantasma, compilación más todas las pruebas, build wasm32, comprobación estática WGSL, interoperabilidad de flujo de bits con el OpenEXR oficial, contraste con host Node y tendencia de tamaño de paquete y primer fotograma.
- El escaneo de higiene aún tiene coincidencias: la capa de documentación distribuida está limpia; el resto está en comentarios de código y en archivos solo del repositorio. El script mantiene los restos visibles y limpiables uno a uno.

Cuatro scripts de verificación sin dependencias (solo Node): defensa contra escritura fantasma con contra-autoprueba, escaneo de higiene de código abierto, autocomprobación de cumplimiento (9/9 pasadas más 8/8 contraejemplos) y comprobación de ida y vuelta de empaquetado. Una verificación tiene dos resultados: pasar o fallar.

<a id="boundaries"></a>
## Límites honestos

Lo siguiente no se admite explícitamente hoy:

- **Compresión DNG**: se admite `Compression=1/7/8` (incluido 32946 Deflate), pero los modelos de cámara reales no se han validado con muestras. Los valores 6, 34892, 34712 y 52546 se rechazan de forma estructurada.
- **mp3 / AAC / FLAC**: la decodificación pasa por ffmpeg externo; la codificación no está implementada en casa. Instala ffmpeg o quédate con WAV.
- **Rasterizado de trayectos vectoriales 2D en GPU**: activo, con kernels compute Vulkan SPIR-V y WebGPU/WGSL coincidentes, idéntico byte a byte a la scanline CPU; sin dispositivo, recurre a CPU. Los primitivos curvos 3D mantienen su ruta existente de recorrido de pila GPU y quedan fuera de este ámbito.
- **Metal**: código listo, pero sin backend propio y sin activar; `is_available()` siempre false y sin verificar en hardware. Se puede conectar cuando existan hardware Apple y una tarea de backend propio.
- **WebGPU**: código listo, pero la superficie soportada sigue siendo Chrome y Edge; 4 entornos de navegador / 2 dispositivos / 2 versiones de artefacto pasan 19/19 cada uno, el adaptador de hardware está confirmado (`isFallbackAdapter=false`) y el nivel de escritorio está sin probar.
- **Codificación por hardware**: un esqueleto de sondeo para tres plataformas, sin implementación.
- **Aceleración GPU**: corrección verificada solo en lavapipe; la aceleración real en GPU no se mide ni se cifra, ya que las cifras de lavapipe son pseudovalores.
- **Escaneo de higiene**: las coincidencias existentes en comentarios de código se limpian una a una y el script las sigue.

<a id="compliance"></a>
## Cumplimiento y licencia

Las dependencias de código de terceros son cero, confirmado por autocomprobación:

- **C1 Sin código de terceros**: las dependencias de ejecución y de prueba son todas `path` internas al repositorio; sin `build.rs`, sin directivas de enlazado nativo; `Cargo.lock` contiene solo paquetes de este repositorio.
- **C2 Registro de activos completo**: las cinco entradas de activos tienen sus campos de tabla principal; las fuentes se distribuyen bajo SIL OFL 1.1, con el texto de licencia completo junto a la fuente en `src/prism-text/font_data/LICENSE`.
- **C3 Avisos de terceros**: `Compliance/THIRD-PARTY-NOTICES.md` distingue explícitamente los activos de datos de las dependencias de código.

Apache License 2.0, véase [`LICENSE`](../LICENSE). Al redistribuir, conserva los avisos y el registro de activos bajo `Compliance/`.

<p align="center">
  <sub>La imagen principal y la captura DSL están renderizadas por el propio motor; los parámetros están en las leyendas y en <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
