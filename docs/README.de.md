<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Prozedurale Medien-Engine</h3>

<p align="center">
  <sub>Dekodieren · Setzen · Path-Tracing · Simulieren · Synthese · Kodieren &nbsp;|&nbsp; Standbild · Sequenz · Fertiger Schnitt</sub>
</p>

<p align="center">
  <a href="../README.md">中文</a>
  · <a href="README.en.md">English</a>
  · <b><a href="README.de.md">Deutsch</a></b>
  · <a href="README.es.md">Español</a>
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
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Von Prism Engine gerendertes Stillleben">
</p>

<p align="center">
  <sub>Kein Mock-up, sondern Engine-Ausgabe: 1200×675 · 256 spp · Raytracing + physikalisches BSDF + ACES-Tonemapping. Szenenquelle: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>1017</b> Dateien · <b>37</b> Crates · <b>411.000</b> Zeilen Rust · <b>5319</b> Tests · <b>25,09 MiB</b> Einzeldatei</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Inhaltsverzeichnis</summary>

- [Was die Engine kann](#capabilities)
- [In drei Minuten lauffähig](#quickstart)
- [Eine Szene schreiben](#one-scene)
- [Oder einfach die Rust-API](#rust-api)
- [Ein paar Designs, die erklärt werden sollten](#internals)
- [Engineering-Abwägungen](#engineering)
- [Architektur](#architecture)
- [Bauen und Gates](#build-test)
- [Ehrliche Grenzen](#boundaries)
- [Compliance](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## Was die Engine kann

Prism Engine fügt Dekodieren, Setzen, Path-Tracing, physikalische Simulation, Audiosynthese und Kodieren des fertigen Schnitts zu einer Pipeline zusammen. Eingabe ist eine `.prism`-Szene oder ein Aufruf der Rust-API; Ausgabe ist ein Standbild, eine Bildsequenz oder ein fertiger Schnitt.

Standbild und Video stammen aus derselben Szenenbeschreibung. Ein eingefrorener Zeitpunkt ergibt ein Standbild, das Fortschreiben entlang der Zeitachse und Aufzeichnen ergibt ein Video. Beide laufen über denselben Auswertungspfad.

Unten geht es abschnittweise weiter; die vollständige Liste steht im Quelltext.

### Lesen

Bitmaps: PNG (8/16 Bit, Filter-Inversion), Baseline-JPEG (Festkomma-IDCT, plattformübergreifend bitgleich), EXR (Lesen/Schreiben, Kompressionsfamilien, DWA), Kamera-RAW sowie GIF / APNG Bild für Bild. Ton liest WAV.

Szenenformate umfassen glTF, OBJ und USDA; außerdem lassen sich die USD-Binärformate `.usdc` und `.usdz` dekodieren; die Export-Schreibseite deckt ebenfalls glTF / OBJ / USD ab, mit verlustfreiem Round-Trip. MaterialX-Knotengraphen lesen 21 Knotentypen, 45 Aliase und 17 BSDF-Slots. Schriften werden als TTF/OTF geladen mit vierstufigem Fallback: eingebaut → Benutzer → mehrsprachige Saat-Subsets → mathematische Symbole.

### Setzen und Zeichnen

Der Satz umfasst OpenType-Parsing, GSUB/GPOS-Shaping, UAX-#9-Bidirektionalität, vier arabische Formen und vertikalen Satz. Der Formelsatz beherrscht Hoch-/Tiefstellung, Brüche, Wurzeln, Matrizen und große Operatoren. Die DSL kompiliert v1/v2 zu einem Tripel-Graph. Darüber stehen fünf High-Level-Kombinatoren (Titel / Bauchbinde / Splitscreen / Ken Burns / Szenen-Morph) sowie vier Übergänge und Morph, alle zu jedem Zeitpunkt abtastbar.

Das Rendern nutzt Path-Tracing mit physikalischen BSDFs: diffus, spiegelnd, Glas, Metall, Subsurface. Glas und Metall laufen über stochastische Inversion (Neumann-Reihe, Monte Carlo). Volumen verwenden das Woodcock-Modell für heterogene Medien. Die Render-Seite bietet außerdem spektrales Rendering, SVGF-OIDN-Denoising, pixelweises adaptives Sampling, physikalische Kameras mit Verzerrung / Flare, ACEScg und NPR-Stilvorlagen; Long-Tail-Kriterien sind über die Auslieferungskette erreichbar.

Die Schnittberechnung geht zwei Wege. Kugeln, Zylinder, Kegel, Tori und Rotationsflächen nutzen analytische Lösungen, Quartiken per Ferrari'scher geschlossener Form; auf der GPU wird daraus sehnentoleranzgesteuerte Triangulierung plus SAH-BVH, bei null Differenz über alle vier Primitive. Dreiecksnetze nutzen ein SAH-BVH mit stabiler Sortierung für deterministische Konstruktion. Netze können außerdem zu SDF gebacken werden für Booleans, Domain-Warping und exakte Kollision.

Die Textur-Pipeline deckt UV, bilineare und trilineare Filterung, 7 Mip-Stufen, Normal- und Rauheits-Maps sowie sRGB-Dekodierung ab. Beleuchtung ist HDR-Umgebung plus IBL-Importance-Sampling mit MIS. Zum Rest gehören Geometrie-Instancing (112-B-Instanzslots plus geteilte lokale BLAS), Catmull-Clark-Subdivision und Displacement, pixelweises adaptives Sampling, mehrregionige partizipierende Medien (disjunkte Regionen plus Prioritäts-Gesamtordnung), Haarsträhnen-Geometrie und Marschner-Sampling.

Die Ausdrucksschicht beschreibt mit 10 pixelblinden Primitiven (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, optional `func_φ`) jeden integrierbaren Film; die Primitive sind total, nicht abschneidend und beliebig verschachtelbar, mit `Track::Field` als allgemeinem Ausgang, vollständig unter L¹. Darauf aufbauend gibt es 19 fertige Bausteine (Mathematik-Erklärfilme, emotionale Kurzfilme, 3D, Datenvisualisierung, Motion Graphics), die etwa 99 % des Alltagsbedarfs abdecken. Eine neue Track-Klasse erweitert man über die `register_track!`-Deklarationstabelle, die die fünf zu ändernden Stellen auf eine zusammenführt und zur Compile-Zeit auf Vollständigkeit prüft; `Viewport` / `GroupTrack` erlauben verschachtelte rekursive Komposition, und der Feld-Auswertungskontext führt nun kontinuierliche Zeit und Auflösung mit. Auf der Näherungsseite gibt es rationale Approximation (Total-Funktion-Division), Spektralmethoden (sin / cos / exp), Wavelets (Haar) und polynomielle Optimierung (Cheb-Basiswechsel): Padé-Polfamilien werden exakt wiederhergestellt, analytische Familien konvergieren exponentiell, Cheb-Basiswechsel senken den Fehler messbar, mit Mathematik-Belegdokument. Auf Geometrieseite gibt es marching-squares-Konturen, prozedurale Ikosphären, eine 3D-Kamera, scale_ruler / gauge / board3d sowie eine Reihe von 3D-Modellierungsverben (extrude / bevel / inset / loopcut / knife / bridge, decimate / remesh, Skelett-Mesh-Deformierung, Bezier / NURBS / loft) und eine 35+ Baustein-Registry; 3D-Vollständigkeit ist eine konstruktive Fähigkeitsaussage, kein Approximationsargument.

### Bewegen

Starrkörper, Soft Bodies, Tuch, Gelenke, Fluide und Bruch teilen sich einen einzigen XPBD-Solver — im Wesentlichen sechs Parametersätze derselben Constraint-Projektionsschleife. Darüber hinaus: FLIP-Rauch, Partikelsysteme (mit AudioReactive), Haar-Constraints und Shading, Strömungsfelder, L-Systeme, zelluläre Automaten, Reaktions-Diffusion, Fraktale, Voronoi sowie geschlossene Federlösungen und Keyframes.

### Grading und Ton

Sekundäres Grading nutzt HSL-Auswahl plus RGB-Kurven. Es gibt die Presets cinematic, film und anime, mit Parametern für die drei Stufen Entwurf / Standard / Film. Neben blur, bloom, vignette, chromatischer Aberration, sharpen, glitch und dissolve gibt es Halation, im Pixelraum abgeleitetes Filmkorn in zwei Skalen und einen dreifachen Denoiser. NPR bietet vier Stilvorlagen: toon, watercolor, halftone, oil. Farbenmanagement umfasst PQ-/HLG-Transferfunktionen, lineares sRGB ↔ ACEScg, die ACES-Ausgangstransformation und das Überführen von config.ocio in eine Q24-Festkomma-1D/3D-LUT.

Ton ist ein eingebauter DAW-Kern: PolyBLEP-Antialiasing-Oszillatoren, geschlossene ADSR-Hüllkurven, 4 Stimmungs-Presets, eine Skalenbibliothek und 12-TET, eine funktionalgrammatische Zustandsmaschine für Akkordfolgen mit Stimmführung, einen Arpeggiator, eine Step-Drum-Machine und ein Takt-Raster. Dazu handgeschriebener SMF-Parser, SFZ-Sampler, Granularsynthese, physikalische Modellierung, räumliches Pannen, Effektketten, Mehrspur-Mixing und Peak-Limiting. Beat / Onset / FFT, AudioReactive-Baking und Loudness-Normalisierung werden unterstützt. WAV 16/24/32 Bit bytegenauer Round-Trip. Die Audio-Seite hat außerdem ein eindimensionales E\*-Ausdruckssystem (`AudioExpr`) für Synthese, Mixing, räumliche Klangbearbeitung und Effektketten — jedes Audio ist darstellbar.

### Ausgabe und Anbindung

Ein eigener PRMV-Container (v2/v3, v3 liest v1/v2) mit I/P-Frame-Zeitkodierung, Water-Filling-Ratensteuerung plus qpel-Subpixel-Bewegungsschätzung, gemessen bei PSNR +2,577 dB und −21,6 % Größe. Container und Codecs sind selbst geschrieben für FLAC, MKV und MP4 (keine Fremdcrates, echte abspielbare Bitströme), auf Metal-Seite läuft VideoToolbox mit echten Bitströmen; MJPEG ist nicht mehr Standard, AVI / MP4 / MKV-Mehrcontainer werden unterstützt. Dazu kommen EXR-Sequenzen, eine Mehrprozess-Frame-Farm (fortsetzbar, parallele MD5 == serielle MD5) sowie NLE-Zeitabbildung mit Keyframes.

Anbindungen: drei MCP-stdio-Werkzeuge (`scene_check` / `render_submit` / `diagnose`), ein Node-SDK mit semantischer Versionsaushandlung plus Beispiel-Node-Paket, eine CLI (`render` / `preview` / `film` und weitere Unterbefehle), ein interaktiver Editor mit zwei Vorschau-Stufen (Draft geometrische Muster, Real niedrige spp, dieselbe Quelle wie der Endschnitt, byteidentisch, mit Subgraph-Signatur-Inkrementen), ein Web-Code-Viewport (Code links, Bild rechts, zwei umschaltbare Stufen, KI über externes MCP), Batch-Manifeste als kartesisches Produkt sowie eine Hardware-Encoder-Sonde für drei Plattformen (VideoToolbox / NVENC / VAAPI). Eine vereinheitlichte Film-Beschreibung macht Bild, Audio, Feld, Sonde, AOV und Interaktionsstatus zu gleichberechtigten Spuren, drei Modi teilen sich einen Zustandsbaum; zuvor getrennte Fähigkeiten sind alle aus der Auslieferungskette erreichbar, und die Audio-Spur des Films ist per ffprobe als echtes, nicht-stilles PCM verifiziert.

Seitlich liegen generative Kunst (Strömungsfelder, L-Systeme, zelluläre Automaten, Reaktions-Diffusion, Mandelbrot, Voronoi, Vektor-Draw-on und Diagramme) und eine deterministische Mock-Inferenzschicht für KI (Storyboard / Untertitel / Farbhinweise): Modellgewichte werden als Daten gelesen, die Multiplikation-Addition selbst geschrieben, kein ML-Framework eingebunden. Dazu kommen Digitale Zwillinge (CSV / Voxelfeld-Import, optisch-thermische und kraft-Deformations-Kopplung, Sonden, RIR für beliebige Räume), synthetische Daten (15-Kanal-AOV / G-Buffer, Domänen-Randomisierung, Dataset-Pipeline, 4K HEVC), Spiele (Eingabe / Zustandsmaschine / Replay, Zerstörung, Gameplay-Primitives, dynamisches Mixing, spielbare Demo) und ein Einzeldatei-Terminal (1,49 MiB Offline-HTML, Annotationswerkzeug, Persistenz).

Die Grenzen jeder Fähigkeit stehen unter [Ehrliche Grenzen](#boundaries).

<a id="quickstart"></a>
## In drei Minuten lauffähig

```bash
# 1. Einzeldatei-Paket holen und per SHA-256 prüfen
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/prism-engine-v4.0.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/SHA256SUMS.txt
grep 'v4.0.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Das eingebettete Entpack-Skript herausziehen (nur Node 18+, kein npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v4.0.0-source.txt > unpack.cjs
node unpack.cjs                    # stellt 1017 Dateien wieder her

# 3. Bauen und die vollständige Testsuite ausführen
cargo test --workspace --release     # 5319 passed / 0 failed

# 4. Nichts schreiben, einfach rendern lassen
cargo run -p prism-app --release     # eingebaute Demo-Szene
```

Nach dem Entpacken liegt ein gewöhnlicher Cargo-Workspace vor (37 Crates unter `src/`); ab da verhält er sich wie jedes Rust-Projekt. Der erste Build dauert einige Minuten.

> Kürzester Weg: Schritte 1 und 2 überspringen und im vollständigen Repository des Herausgebers einfach `cargo run -p prism-app --release` ausführen.

<a id="one-scene"></a>
## Eine Szene schreiben

`.prism` ist die Szenenbeschreibungssprache der Engine. Unten steht eine vollständige, direkt renderbare Drei-Sekunden-Einstellung — Kugel, Material, Orbit-Kamera, gerichtetes Licht, Dauer, Grading und Ausgabespezifikation stehen in derselben Textdatei.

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # Bildfolge
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # fertiger Film in einem Aufruf
```

Eine erste Zeile `// prism-dsl 2` schaltet auf das V3.0-Frontend: Einzeldatei-Form (Assets per Inhalts-Hash gesperrt), `seed` und `finish` als vollwertige Felder und jeder Parameter über benannte Kanäle zeitlich steuerbar. Ohne Versionskopf oder mit `// prism-dsl 1` bleibt es beim v2-Pfad mit byteidentischem Ergebnis. `render` kompiliert, wertet Bild für Bild aus und kodiert direkt in einen Container, ohne Zwischenbilder auf der Platte. Nicht unterstützte Nodes erzeugen einen expliziten `R5xxx`-Fehler, nie ein stillschweigendes Überspringen.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Aus DSL gerendertes Titelmotiv">
  <sub>Bild 10 aus `examples/w2d_showcase.prism`: 3D-Kugel, Textebene, Grading und eine Fade-Spur teilen sich eine Timeline.</sub>
</p>

<a id="rust-api"></a>
## Oder einfach die Rust-API

Wer keine DSL schreiben will, ruft die Bibliothek direkt auf. Das ist das Skelett des Titelbilds; die vollständige Szene umfasst 190 Zeilen, siehe [`docs/gallery/gallery.rs`](gallery/gallery.rs).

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
    Vec3::new(0.0, 1.2, 4.8),   // Auge
    Vec3::new(0.0, 0.72, 0.0),  // Ziel
    Vec3::new(0.0, 1.0, 0.0),   // Oben
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 256 Samples pro Pixel, bis zu 10 Bounces

// Ein Pixel: Szene, Kamera, Sampling-Kontext, Pixelkoordinate, Auflösung, Parameter
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` ist eine reine Funktion: Szene, Kamera, Sampling-Kontext und Pixelkoordinate hinein, lineares RGB heraus. Bei gleichen Parametern liefert sie unabhängig von Thread oder Aufrufreihenfolge identische Bits — paralleles Rendering braucht daher keinerlei Synchronisation.

<a id="internals"></a>
## Ein paar Designs, die erklärt werden sollten

Das Folgende ist Infrastruktur innerhalb der Engine und hat nichts mit Formatunterstützung zu tun.

### Warum Ton an derselben Zeitachse hängen kann

Was Ton kann, steht im vorigen Abschnitt; hier geht es darum, wie er läuft:

- **Jede Funktion ist eine reine Funktion ihrer Parameter**: dieselbe Partitur an beliebiger Seek-Position neu berechnet liefert bitgleiche Samples, ohne Abhängigkeit von der Wiedergabehistorie
- **AudioReactive wird zu einer reinen Funktion pro Frame gebacken**: Frame N liest ein festes Fenster, daher ändern Springen, Rückwärtslaufen oder paralleles Aufteilen das Ergebnis nicht
- **Mixing ist offline-parallele lineare Algebra**: Mehrspur-Summation plus Fades plus Peak-Limiting, ohne versteckte Zustandsmaschine

> Grenze: AAC-/mp3-Kodierung wird nicht selbst implementiert (Patentgeschichte plus Aufwand); sie läuft über externes ffmpeg.

### Eine definierbare Kernel-Registry

Jeder Node-Typ der Engine ist eine Partikulärlösung eines Tripels aus „Kernel + Gitter + Dual“. Dritte können mit `registry!` neue Lösungen statisch registrieren, ohne den Engine-Kern anzufassen:

- Statische Einbindung: Das Makro expandiert in der definierenden Crate; `inventory` und Prozedur-Makros sind verboten, damit die Abhängigkeitszahl null bleibt
- Bei der Registrierung prüft ein Drei-Fragen-Test (Kernelform / Gitter / Dual); unvollständige Antworten werden mit einem dreiteiligen Fehler abgelehnt
- Offizielle und eigene Lösungen teilen sich eine Registry und sind zur Laufzeit nicht unterscheidbar
- Mathematisch entspricht das den sechs Inversionsstrategien der Operatorgleichung `f = g + Kf` (exakt / stochastisch / lokal / regularisiert / iterativ / spektral). Eine neue Fähigkeit ist eine deklarierte Tripel, kein Patch im Render-Loop

### GPU: drei Backends, alle laufen wirklich

| Backend | Status | Beleg |
| --- | --- | --- |
| **Vulkan** | Läuft wirklich | Compute- und Render-Pipeline; läuft auf lavapipe, Ausgabe **byteidentisch (0 Differenz)** zur CPU-Referenz; `is_available()` ist ein Compute-∧-Render-Selbsttest. Ein fünfstufiger Wavefront-Path-Tracer (`render_wavefront_frame`, generate / extend / connect / shade / accumulate-Kernel) ist pixelweise 0 Differenz zum Megakernel, 4 gegen 8 Bounces bei PSNR 47,23 dB |
| **Metal** | Läuft wirklich | Echter Compute- und Render-Dispatch auf macOS 26 Apple Paravirtual, bitgenau gegen die CPU-Referenz geprüft |
| **WebGPU** | Läuft wirklich | Echter Lauf auf SwiftShader + Headed Chromium, gegen die CPU-Referenz abgeglichen; Auslieferungskette nutzbar |

Alle drei Backends führen echtes Compute + repräsentative Kernel auf echter Hardware aus, SKIP ist verboten, der Anti-False-Green-Selbsttest bleibt erhalten.

<a id="engineering"></a>
## Engineering-Abwägungen

Ein paar Abwägungen, die durch die Entwicklung laufen:

- **Keine Fremdcode-Abhängigkeiten**: Laufzeit- und Testabhängigkeiten sind ausschließlich `path`-Abhängigkeiten im Repo; kein `build.rs`, keine native Linkung, und der Build geht nicht ins Netz. Der Preis: jedes Format, jeder Algorithmus, jede Schrift und jeder Codec wird hier geschrieben.
- **Bit-genaue Ausgabe**: Fixpunkt-IDCT, feste Sampling-Sequenzen, ein vierdimensionaler Konfigurations-Hash; gleiche Eingabe ergibt auf jeder Plattform dieselben Bits.
- **Einzeldatei-Verteilung**: Der gesamte Quelltext wird zu einem UTF-8-Text zusammengefasst und mit `node unpack.cjs` entpackt, damit Hoch- und Herunterladen an einer Datei bequem sind.
- **Ungültige Eingaben werden explizit abgewiesen**: Physikschritte (XPBD / SPH / Haare / Kamerabewegung) liefern bei nicht-endlichen oder nicht-positiven Werten strukturierte Fehler; die Feldkopplung (`CoupledState::new`) lehnt nicht-endliche Umgebungstemperatur sowie Beleuchtungs-/Spannungsfelder ab (TW2008 / TW2009); Divergenz erfasst der `DivergenceDetector`. Grenzwerte erzeugen nie stillschweigend NaN.

Wie Determinismus geprüft wird: Signatur-Abschluss (ändert sich ein Parameter, muss sich der Cache-Schlüssel ändern), Byte-Fixpunkte (USD-/WAV-Rundreisen, EXR-Bitstream gegen offizielles OpenEXR), Paket-Rundlauf (zweimal packen ergibt dieselbe SHA-256; Entpacken vergleicht jedes Byte), goldene Testwerte (Toleranz 1e-6, gemessene Residuen 4,53e-7). Auf CPU-Seite deckt SIMD x86_64 AVX2 und aarch64 NEON mit einem scalar-Fallback ab, plattformübergreifende Bitgleichheit ist eine harte Linie; auf GPU-Seite läuft der wavefront-Physik-Kernel-Benchmark auf allen drei Backends wirklich. Die SHA-256 des v4.0.0-Quellpakets ist `def1cd5324504065232f6da36ed9ece8006e12f191ab7467d02ec944ad8d8e95`.

<a id="architecture"></a>
## Architektur

```mermaid
flowchart LR
    IN["Eingabe<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Komposition<br/>prism-dsl<br/>Node-Graph · Kanäle · Timeline"]
    DSL --> RT["Auswertung<br/>2D-Raster · 3D-Raytracing<br/>Physik · Partikel · Generative Art"]
    DSL --> AU["Audio<br/>prism-audio<br/>Synthese · Arrangement · Mix"]
    RT --> FX["Post<br/>Grading · Bloom · Denoise · NPR"]
    FX --> OUT["Ausgabe<br/>PRMV · ffmpeg · EXR-Sequenzen"]
    AU --> OUT
```

37 Crates, nach Verantwortung gruppiert:

| Gruppe | Crates |
| --- | --- |
| Kern | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| Medien-I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Rendering | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` · `prism-v4render` |
| Animation / generativ | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Text / UI | `prism-text` · `prism-code` · `prism-app` |
| Fortgeschritten | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Bereichsübergreifend / Auslieferung | `prism-twin` · `prism-synth` · `prism-game` · `prism-terminal` · `prism-webview-wasm` · `prism-film` |
| Sidecar (Feature-Gate) | `prism-ffi-hwenc` |

Verzeichnisstruktur nach dem Entpacken:

| Pfad | Inhalt |
| --- | --- |
| `src/` | Quellcode der 37 Crates (im Repo `crates/`, für die Verteilung umbenannt) |
| im Paket `Compliance/` | Null-Abhängigkeits-Prüfung, Drittanbieter-Hinweise, Asset-Register |
| `开发者指南.md` | Eigenständiger Entwicklerleitfaden: Einstieg / Architektur / mathematischer Kern / Gates / Erweiterung |
| `tools/` | Gate- und Pack-Skripte |
| `examples/` | `.prism`-Beispiele und Node-Pakete (per `include_str!` gelesen, fehlt eine Datei, bricht der Build) |
| `.github/workflows/` | CI-Konfiguration |

> Designdokumente (`docs/设计/`) liegen nur im vollständigen Repository des Herausgebers und werden nicht verteilt; die Demo-Crate `prism-anim-demo` ist ebenfalls nicht im Paket.

<a id="build-test"></a>
## Bauen und Gates

```bash
cargo test --workspace --release      # 5319 passed / 0 failed / 0 ignored
cargo xtest                           # gleichwertiger Alias
cargo test -p prism-core --release    # Smoke-Test einer einzelnen Crate

node tools/ghost_guard.mjs --check    # Ghost-Write-Schutz: G1 Neudefinition / G2 echte Obermenge / G3 Top-Level-Doku / G4 Build
node tools/hygiene_scan.mjs           # Hygiene: listet jeden verbliebenen internen Begriff (Datei:Zeile), Exit 1 bei Treffer
node tools/compliance_check.mjs       # Compliance-Selbstprüfung: muss 9/9 bestehen
node tools/compliance_check.mjs --self-test  # Gegenprobe: muss rot werden und zeigt damit die Trennschärfe
node tools/pack_source_txt.mjs --verify      # Pack- und Entpack-Rundlauf, Byte für Byte
```

- Vollsuite: 5319 passed / 0 failed / 0 ignored, 292 Testabschnitte, alle Kerne (Release).
- CI mit sieben grünen Jobs: Ghost-Write-Schutz, Build + Volltests, wasm32-Build, Node-Host-Tests, DWA-Interop-Prüfung, WGSL-Statikprüfung, macOS-Metal-Compute-Pipeline.
- Der Hygiene-Scan hat weiterhin Treffer: Die verteilte Dokumentationsebene ist sauber, der Rest steckt in Quellkommentaren und nicht verteilten Repo-Dateien. Das Skript hält Reste sichtbar und einzeln abarbeitbar, statt Sauberkeit vorzutäuschen.

Vier Gate-Skripte ohne Abhängigkeiten (nur Node): Ghost-Write-Schutz (inklusive Gegen-Selbsttest), Open-Source-Hygiene-Scan, Compliance-Selbstprüfung (9/9 bestanden plus 8/8 Nachweise, dass die Kriterien anschlagen) und Pack-Rundlauf. Ein Gate kennt genau zwei Ergebnisse: bestanden oder rot.

<a id="boundaries"></a>
## Ehrliche Grenzen

Das Folgende ist heute ausdrücklich nicht oder nur teilweise unterstützt:

- **DNG-Kompression**: unterstützt `Compression=1/7/8` (inkl. 32946 Deflate), aber echte Kameramodelle sind nicht durch Muster verifiziert; die Werte 6/34892/34712/52546 werden strukturell abgelehnt.
- **mp3 / AAC**: Dekodierung läuft über externes ffmpeg-Probing; Kodierung wird nicht selbst implementiert; FLAC ist selbst geschrieben (keine Fremdcrates, echte abspielbare Bitströme). ffmpeg installieren oder einfach WAV verwenden.
- **2D-Vektorpfad-Rasterung auf der GPU**: aktiviert; Vulkan-SPIR-V und WebGPU/WGSL-Compute folgen derselben Formel, byteidentisch zur CPU-Scanline; ohne Gerät automatische Rückfall auf CPU. 3D-Kurvenprimitive nutzen den bestehenden GPU-Stack-Durchlauf und fallen nicht unter diesen Punkt.
- **Metal**: echtes Compute- und Rendern auf macOS 26 Apple Paravirtual, bitgenau gegen die CPU-Referenz geprüft; dieses Backend ist nur auf Apple-Plattformen verfügbar.
- **WebGPU**: echter Lauf auf SwiftShader + Headed Chromium, gegen die CPU-Referenz abgeglichen, Auslieferungskette nutzbar; erfordert eine WebGPU-fähige Browserumgebung.
- **Hardware-Kodierung**: Probe-Skelett für drei Plattformen; Metal VideoToolbox erzeugt echte Bitströme.
- **GPU-Beschleunigung**: Korrektheit nur auf lavapipe geprüft; echte GPU-Beschleunigung wird nicht gemessen, keine Zahl geschrieben. Die lavapipe-Zahlen sind Pseudowerte.
- **Hygiene-Scan**: Bestehende Treffer in Quellkommentaren, einzeln abarbeiten; das Skript verfolgt sie.

<a id="compliance"></a>
## Compliance

Fremdcode-Abhängigkeiten sind null, selbst geprüft:

- **C1 Kein Fremdcode**: Laufzeit- und Testabhängigkeiten sind ausschließlich `path`-Abhängigkeiten im Repo; kein `build.rs`, keine nativen Link-Direktiven; `Cargo.lock` enthält nur Repo-Pakete.
- **C2 Vollständiges Asset-Register**: Alle fünf Assets haben vollständige Haupttabellenfelder; Schriften stehen unter SIL OFL 1.1, der vollständige Lizenztext liegt bei der Schrift unter `src/prism-text/font_data/LICENSE`.
- **C3 Drittanbieter-Hinweise**: `Compliance/THIRD-PARTY-NOTICES.md` trennt ausdrücklich Datenassets von Codeabhängigkeiten.

Apache License 2.0, siehe [`LICENSE`](../LICENSE). Bei der Weitergabe bitte die Hinweise und das Asset-Register unter `Compliance/` erhalten.

<p align="center">
  <sub>Titelbild und DSL-Screenshot wurden von der Engine selbst gerendert; die Parameter stehen in den Bildunterschriften und in <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
