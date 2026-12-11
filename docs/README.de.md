<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Prozedurale Medien-Engine</h3>

<p align="center">
  <sub>Dekodieren · Setzen · Path-Tracing · Simulieren · Synthese · Kodieren &nbsp;|&nbsp; Standbild · Sequenz · Fertiger Schnitt &nbsp;|&nbsp; CPU + Vulkan</sub>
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
  <img src="https://img.shields.io/badge/crates-30-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v3.5.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Still life, gerendert von Prism Engine">
</p>

<p align="center">
  <sub>Kein Mock-up, sondern Engine-Ausgabe: 1200×675, 256 spp, Path Tracing + physikalisches BSDF + ACES-Tonemapping. Szene: <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>875</b> Dateien &nbsp;·&nbsp; <b>30</b> Crates &nbsp;·&nbsp; <b>376k</b> Zeilen Rust &nbsp;·&nbsp; <b>5016</b> Tests &nbsp;·&nbsp; <b>23,74 MiB</b> Einzeldatei</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Inhalt</summary>

- [Was die Engine kann](#capabilities)
- [In drei Minuten laufen](#quickstart)
- [Eine Szene schreiben](#one-scene)
- [Oder nur die Rust-API](#rust-api)
- [Ein paar Dinge, die erklärt gehören](#internals)
- [Technische Entscheidungen](#engineering)
- [Architektur](#architecture)
- [Bauen und Prüfen](#build-test)
- [Ehrliche Grenzen](#boundaries)
- [Compliance und Lizenz](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## Was die Engine kann

Prism Engine legt Dekodieren, Setzen, Path Tracing, physikalische Simulation, Audiosynthese und fertige Kodierung in eine Pipeline. Man gibt eine `.prism`-Szene oder einen Rust-Aufruf hinein und erhält ein Standbild, eine Bildsequenz oder einen fertigen Schnitt.

Standbild und Video kommen aus derselben Szenenbeschreibung. Hält man einen Augenblick fest, entsteht ein Standbild; läuft man entlang der Zeitachse weiter und zeichnet auf, entsteht Video. Beide laufen über denselben Auswertungspfad.

Unten nach Abschnitten aufgeteilt. Die vollständige Liste steht im Quellcode.

### Einlesen

Bitmaps: PNG (8/16 Bit, Filter-Inversion), Baseline-JPEG (Festkomma-IDCT, plattformübergreifend bitidentisch), EXR (lesen und schreiben, Kompressionsfamilien, DWA), Kamera-RAW sowie GIF und APNG Bild für Bild. Audio liest WAV.

Szenenformate: glTF, OBJ und USDA zum Import, dazu die USD-Binärformen .usdc und .usdz. MaterialX-Knotengraphen decken 21 Knotentypen, 45 Aliase und 17 BSDF-Slots ab. Schriften werden als TTF und OTF über eine vierstufige Ersetzungskette geladen: integriert, benutzerdefiniert, mehrsprachige Teilmengen, dann mathematische Symbole.

### Setzen und Rendern

Das Setzen umfasst OpenType-Parsing, GSUB/GPOS-Shaping, UAX #9 bidirektionalen Text, die vier arabischen Formen und vertikalen Satz. Formeln unterstützen Hoch- und Tiefstellung, Brüche, Wurzeln, Matrizen und große Operatoren. DSL v1 und v2 werden in einen Tripel-Graphen übersetzt. Darüber liegen fünf Kombinatoren: Titelkarte, Namenszeile, Split Screen, Ken Burns und Morph zwischen Szenen, plus vier Übergänge und Morph, alle zu jedem Zeitpunkt abtastbar.

Das Rendern nutzt Path Tracing mit physikalischen BSDFs: diffus, spiegelnd, Glas, Metall und Subsurface. Glas und Metall laufen über stochastische Inversion (Neumann-Reihen-Monte-Carlo). Volumina verwenden das Woodcock-Modell für inhomogene Medien.

Die Schnittberechnung geht zwei Wege. Kugeln, Zylinder, Kegel, Ringe und Rotationsflächen nutzen analytische Lösungen, Quartiken mit Ferrari geschlossener Form. Auf der GPU werden daraus dreieckige Approximationen mit kontrollierter Sehnenhöhe plus SAH-BVH, wobei alle vier Grundkörper null Unterschied zeigen. Dreiecksnetze nutzen SAH-BVH mit stabiler Sortierung für deterministische Konstruktion. Netze lassen sich außerdem in SDF backen, für Boolesche Operationen, Gebietsverformung und exakte Kollision.

Die Textur-Pipeline deckt UV, bilineare und trilineare Filterung, 7 Mip-Stufen, Normalen- und Rauheits-Maps sowie sRGB-Dekodierung ab. Beleuchtung ist HDR-Umgebung plus IBL-Wichtigkeitssampling mit MIS. Weitere Fähigkeiten sind Geometrie-Instancing (112 B Instanz-Slots plus geteiltes lokales BLAS), Catmull-Clark-Unterteilung mit Displacement, adaptive Stichproben pro Pixel, mehrregionige streuende Medien (getrennte Gebiete mit Prioritätsreihenfolge), Haar-Kurvengeometrie und Marschner-Sampling.

Die Ausdrucksebene beschreibt jeden integrierbaren Film mit 10 pixelblinden Primitiven (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, optional `func_φ`). Alle sind Totalfunktionen, nicht abgeschnitten und beliebig verschachtelbar, über `Track::Field` zugänglich und unter L¹ vollständig für integrierbare Filme. Darüber liegen 19 fertige Bausteine in fünf Filmkategorien: Mathematik-Erklärfilme, Stimmungsfilme, 3D, Datenvisualisierung und Motion Graphics. Sie decken etwa 99 % des Alltagsbedarfs ab. Einen neuen Track-Typ fügt man über die `register_track!`-Deklarationstabelle hinzu, die fünf Änderungsstellen auf eine reduziert und zur Compile-Zeit vollständig prüft. `Viewport` und `GroupTrack` erlauben rekursive verschachtelte Komposition, und der Feld-Auswertungskontext trägt kontinuierliche Zeit und Auflösung. Im geometrischen Teil kommen marching-squares-Isolinien, prozedurale Ikosphären, eine 3D-Kamera sowie scale_ruler / gauge / board3d hinzu.

### Bewegen

Starre Körper, weiche Körper, Stoff, Gelenke, Flüssigkeiten und Bruch nutzen einen gemeinsamen XPBD-Solver: sechs Parametersätze desselben Constraint-Projektions-Zyklus. Dazu kommen FLIP-Rauch, Partikelsysteme (mit AudioReactive), Haar-Constraints und -Shading, Strömungsfelder, L-Systeme, zelluläre Automaten, Reaktions-Diffusion, Fraktale, Voronoi sowie geschlossene Federlösungen und Keyframes.

### Farbe und Ton

Sekundäre Gradation nutzt HSL-Auswahlen plus RGB-Kurven. Es gibt die Presets cinematic, film und anime, mit getrennten Einstellungen für Entwurf, Standard und Film. Neben blur, bloom, vignette, chromatischer Aberration, sharpen, glitch und dissolve gibt es Halation, doppelskaliges Filmkorn aus dem Pixelbereich und Drei-in-eins-Rauschreduktion. NPR bietet vier Stile: toon, watercolor, halftone und oil. Farbenverwaltung deckt PQ- und HLG-Transferfunktionen, lineares sRGB zu ACEScg in beide Richtungen, die ACES-Ausgangstransformation und OCIO-Konfigurationen als Q24-Festkomma-1D/3D-LUTs ab.

Ton ist ein eingebauter DAW-Kern: PolyBLEP-Oszillator gegen Aliasing, geschlossene ADSR-Hüllkurve, 4 Stimmungspresets, eine Tonleitern-Bibliothek mit 12-TET, ein Zustandsautomat mit funktionaler Grammatik für Akkordfolgen mit Stimmführung, Arpeggiator, Step-Drum-Machine und Takt-Raster. Dazu kommen handgeschriebenes SMF-Parsing, SFZ-Sampler, granulare Synthese, physikalische Modellierung, räumliche Klangortung, Effektketten, Mehrspur-Mischung und Spitzenbegrenzung. Beat-, Onset- und FFT-Analyse, AudioReactive-Baking und Lautheitsnormierung sind enthalten. WAV mit 16/24/32 Bit läuft Byte für Byte durch.

### Ausgabe und Anbindung

Ein privater PRMV-Container (v2 und v3, wobei v3 v1 und v2 liest) trägt I/P-Frame-Zeitkodierung, Water-Filling-Ratenregelung und qpel-Subpixel-Bewegungsschätzung; gemessen sind PSNR +2,577 dB und 21,6 % weniger Größe. ffmpeg wird zur Laufzeit erkannt: ist es installiert, geht es über stdin nach H.264 oder HEVC, sonst wird auf MJPEG zurückgefallen. Dazu gibt es MP4- plus MJPEG-Container, EXR-Sequenzen, eine Multiprozess-Bildfarm mit fortsetzbaren Aufträgen (parallele MD5 entspricht serieller MD5) und NLE-Zeitzuordnung mit Keyframes.

Anbindungen: drei MCP-stdio-Werkzeuge (`scene_check` / `render_submit` / `diagnose`), ein Node-SDK mit semantischer Versionsaushandlung und Beispiel-Knotenpaket, eine CLI (`render` / `preview` und weitere), ein interaktiver Editor mit zwei Vorschaurufen (Draft für geometrische Muster, Real mit niedriger spp, Byte-gleich mit dem finalen Bild) plus Inkrementierung über Subgraph-Signaturen, Batch-Manifest-Kartesische Produkte und ein Probe-Gerüst für Hardware-Kodierer auf drei Plattformen (VideoToolbox / NVENC / VAAPI, ohne angebundenes Backend).

Am Rand stehen generative Kunst: Strömungsfelder, L-Systeme, zelluläre Automaten, Reaktions-Diffusion, Mandelbrot, Voronoi, vektorielles draw-on und Diagramme. Dazu eine deterministische Mock-Inferenzschicht für Storyboard, Untertitel und Farbhinweise: Modellgewichte werden als Daten gelesen, die Multiplikations-Additions-Logik ist selbst geschrieben, und kein ML-Framework wird eingebunden.

Die Grenzen jeder Fähigkeit stehen in [Ehrliche Grenzen](#boundaries).

<a id="quickstart"></a>
## In drei Minuten laufen

```bash
# 1. Einzeldatei-Quellpaket holen und SHA-256 prüfen
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/prism-engine-v3.5.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/SHA256SUMS.txt
grep 'v3.5.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Eingebettetes Entpack-Skript extrahieren (nur Node 18+, kein npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-source.txt > unpack.cjs
node unpack.cjs                    # stellt 875 Dateien wieder her

# 3. Bauen und alle Tests laufen lassen
cargo test --workspace --release     # 5016 bestanden / 0 fehlgeschlagen

# 4. Nichts schreiben, einfach zusehen
cargo run -p prism-app --release     # eingebaute Demo-Szene
```

Heraus kommt ein normaler Cargo-Workspace (30 Crates unter `src/`); ab hier verhält sich alles wie ein gewöhnliches Rust-Projekt. Der erste Build dauert ein paar Minuten.

> Kürzester Weg: Schritte 1 und 2 überspringen und im vollständigen Repository des Herausgebers `cargo run -p prism-app --release` ausführen.

<a id="one-scene"></a>
## Eine Szene schreiben

`.prism` ist die Szenenbeschreibungssprache der Engine. Unten steht eine vollständige, direkt renderbare Drei-Sekunden-Einstellung: Kugel, Material, umlaufende Kamera, Richtlicht, Dauer, Gradation und Ausgabeformat, alles in einer Textdatei.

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # Bildsequenz
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # fertiger Film in einem Aufruf
```

Eine erste Zeile `// prism-dsl 2` schaltet auf das V3.0-Frontend: Dateiform mit über Inhalts-Hash gesperrten Assets, `seed` und `finish` als erstklassige Felder und jeder Parameter über benannte Kanäle zeitgesteuert. Ohne Versionskopf oder mit `// prism-dsl 1` bleibt der v2-Pfad mit byte-identischem Ergebnis. `render` übersetzt, wertet Bild für Bild aus und kodiert direkt in einen Container, ohne Zwischenbilder auf der Platte. Nicht unterstützte Knoten liefern einen eindeutigen `R5xxx`-Fehler und werden nie still übersprungen.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Aus DSL gerendertes Titelbild">
  <sub>Frame 10 von <code>examples/w2d_showcase.prism</code>: eine 3D-Kugel, eine Text-Ebene, eine Gradation und eine Einblendspur teilen sich eine Zeitachse.</sub>
</p>

<a id="rust-api"></a>
## Oder nur die Rust-API

Wenn die DSL übergangen werden soll, die Bibliothek direkt aufrufen. Hier das Gerüst des Titelbilds; die vollständige Szene hat 190 Zeilen, siehe [`docs/gallery/gallery.rs`](gallery/gallery.rs).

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
    Vec3::new(0.0, 1.2, 4.8),   // Augpunkt
    Vec3::new(0.0, 0.72, 0.0),  // Blickziel
    Vec3::new(0.0, 1.0, 0.0),   // Oben
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 256 Stichproben pro Pixel, maximal 10 Reflexionen

// Ein Pixel: Szene, Kamera, Sampling-Kontext, Pixelkoordinate, Auflösung, Parameter
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` ist eine reine Funktion: Szene, Kamera, Sampling-Kontext und Pixelkoordinate hinein, lineares RGB heraus. Bei gleichen Parametern liefert sie auf jedem Thread und in jeder Aufrufreihenfolge identische Bits, weshalb paralleles Rendern keine Synchronisierung braucht.

<a id="internals"></a>
## Ein paar Dinge, die erklärt gehören

Diese Punkte gehören zur internen Infrastruktur, nicht zur Formatunterstützung.

### Warum Ton an derselben Zeitachse hängt

Was Ton kann, steht oben; hier geht es um die Ausführung:

- **Jede Funktion ist eine reine Funktion ihrer Parameter**: dieselbe Partitur liefert an jeder Seek-Position bitidentische Samples, ohne Abhängigkeit von der Wiedergabegeschichte
- **AudioReactive wird in eine bildweise reine Funktion gebacken**: Bild N liest ein festes Fenster, sodass Überspringen, Rückwärtsabspielen und paralleles Aufteilen das Ergebnis nicht verändern
- **Mischen ist offline-parallele lineare Algebra**: Mehrspur-Summierung, Ein- und Ausblendungen und Spitzenbegrenzung ohne versteckten Zustandsautomaten

> Grenze: AAC- und mp3-Kodierung sind nicht selbst implementiert (Patentgeschichte plus Aufwand) und laufen über externes ffmpeg.

### Eine definierbare Kern-Registry

Jeder Knotentyp in der Engine ist eine konkrete Lösung eines Tripels aus Kern, Gitter und Dual. Dritte können über `registry!` neue Lösungen statisch registrieren, ohne den Engine-Kern anzufassen:

- Statische Aufnahme: das Makro expandiert innerhalb der definierenden Crate; `inventory` und Proc-Macros sind verboten, damit die Abhängigkeitszahl bei null bleibt
- Bei der Registrierung läuft eine Drei-Fragen-Prüfung (Kernform / Gitter / Dual); unvollständige Antworten werden mit einer dreiteiligen Fehlermeldung abgelehnt
- Offizielle und eigene Lösungen teilen eine Registry und sind zur Laufzeit nicht unterscheidbar
- Mathematisch entspricht das den sechs Inversionsstrategien für die Operatorgleichung `f = g + Kf` (exakt, stochastisch, lokal, regularisiert, iterativ, spektral). Eine neue Eigenschaft bedeutet, ein Tripel zu deklarieren, nicht die Render-Schleife zu flicken

### GPU: drei Wege, drei Zustände

| Backend | Status | Beleg |
| --- | --- | --- |
| **Vulkan** | Läuft wirklich | Compute- und Ray-Tracing-Pipelines; ohne GPU auf Mesas lavapipe-Software-ICD prüfbar; `render_scene`-Ausgabe ist bitidentisch (0 Unterschied) zum CPU-Referenzbild; `is_available()` ist eine Compute-und-Render-Selbstprüfung. Dazu ein fünfstufiger Wavefront-Path-Tracer (`render_wavefront_frame` mit generate / extend / connect / shade / accumulate): auf dem Software-ICD 0 Pixelunterschied zum Megakernel, 47,23 dB PSNR zwischen 4 und 8 Bounces. Der Auslieferungspfad bleibt unverändert; der WebGPU-Zweig wurde zur Laufzeit nicht abgetastet |
| **Metal** | Codefertig (kein eigenständiges Metal-Backend, nicht aktiviert), nicht auf Hardware geprüft | Isomorphe Portierung abgeschlossen (historisches Asset), `is_available()` immer false |
| **WebGPU** | Codefertig (T1/T2/T3 grün), unterstützte Fläche weiter nur Chrome und Edge; T3 auf zwei Geräten mit identischem wasm 19/19 grün (keines davon eine Chrome- oder Edge-Marke, daher der Markenpunkt noch offen) | Machbarkeitsprüfung abgeschlossen (4–6 Personentage Portierung), Render-Pfad in T03 gelandet; 19/19 auf echten Geräten in 4 Browser-Umgebungen und 2 Geräten |

<a id="engineering"></a>
## Technische Entscheidungen

Ein paar Entscheidungen, die das Projekt durchziehen:

- **Keine fremden Code-Abhängigkeiten**: Laufzeit- und Testabhängigkeiten sind alle `path`-Abhängigkeiten im Repo, ohne `build.rs`, ohne natives Linken und ohne Netzwerkzugriff beim Bauen. Der Preis: jedes Format, jeder Algorithmus, jede Schrift und jeder Codec wird hier selbst geschrieben.
- **Bitgenau deterministische Ausgabe**: Festkomma-IDCT, feste Sampling-Folgen und ein vierdimensionaler Konfigurations-Hash liefern bei gleicher Eingabe auf jeder Plattform identische Bits.
- **Einzeldatei-Verteilung**: der gesamte Quellcode wird in eine UTF-8-Textdatei zusammengeführt und mit `node unpack.cjs` wiederhergestellt, damit eine Datei bequem hoch- und heruntergeladen werden kann.

Wie Determinismus geprüft wird: Signatur-abschluss (ein Parameter geändert, der Cache-Schlüssel muss sich ändern), Byte-Fixpunkte (USD- und WAV-Rundlauf, EXR Byte für Byte gegen offizielles OpenEXR), Verpackungs-Rundlauf (zweimaliges Packen ergibt dieselbe SHA-256, Entpacken vergleicht jede Datei Byte für Byte) und goldene Testwerte (Toleranz 1e-6, gemessene Restabweichung 4,53e-7). Die SHA-256 des v3.5.0-Quellpakets ist `cb3ce4d8617ad21e0e3d74c464b025bdf3ef92ca4632573526bfc094d3ba52b0`.

<a id="architecture"></a>
## Architektur

```mermaid
flowchart LR
    IN["Eingabe<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Setzen<br/>prism-dsl<br/>Knotengraph · Kanäle · Zeitachse"]
    DSL --> RT["Auswertung<br/>2D-Raster · 3D-Path-Tracing<br/>Physik · Partikel · Generative Kunst"]
    DSL --> AU["Audio<br/>prism-audio<br/>Synthese · Anordnung · Mischung"]
    RT --> FX["Nachbearbeitung<br/>Gradation · bloom · Rauschreduktion · NPR"]
    FX --> OUT["Ausgabe<br/>PRMV · ffmpeg · EXR-Sequenzen"]
    AU --> OUT
```

Die 30 Crates nach Zuständigkeit gruppiert:

| Gruppe | Crates |
| --- | --- |
| Kern | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| Medien-I/O | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Rendern | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` |
| Animation / Generativ | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Text / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| Fortgeschritten | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Beiwerk (feature gate) | `prism-ffi-hwenc` |

Verzeichnisstruktur nach dem Entpacken:

| Pfad | Inhalt |
| --- | --- |
| `src/` | Quellcode der 30 Crates (im Repo `crates/` genannt, für die Verteilung umgruppiert) |
| `Compliance/` im Paket | Null-Abhängigkeits-Prüfung, fremde Hinweise, Asset-Register |
| `开发者指南.md` | Entwicklerdoku: Einstieg / Architektur / mathematischer Kern / Prüfungen / Erweiterung |
| `tools/` | Skripte für Prüfungen und Verpackung |
| `examples/` | `.prism`-Beispiele und Knotenpakete (über `include_str!` gelesen, eine fehlende Datei bricht den Build) |
| `.github/workflows/` | CI-Konfiguration |

> Die Entwurfsdokumente (`docs/设计/`) liegen nur im vollständigen Repository des Herausgebers und werden nicht verteilt; die Demo-Crate `prism-anim-demo` ist ebenfalls nicht im Paket.

<a id="build-test"></a>
## Bauen und Prüfen

```bash
cargo test --workspace --release      # 5016 bestanden / 0 fehlgeschlagen / 0 ignoriert
cargo xtest                           # gleichwertiger Alias
cargo test -p prism-core --release    # Rauchtest einer einzelnen Crate

node tools/ghost_guard.mjs --check    # Ghost-Write-Abwehr: G1 Neudefinition / G2 strenge Obermenge / G3 Top-Doku / G4 Build
node tools/hygiene_scan.mjs           # Hygiene: listet verbliebene interne Begriffe, bricht bei Treffer ab
node tools/compliance_check.mjs       # Compliance-Selbstprüfung: muss 9/9 bestehen
node tools/compliance_check.mjs --self-test  # Gegenbeweis: muss rot werden, damit die Kriterien unterscheiden
node tools/pack_source_txt.mjs --verify      # Verpacken und Entpacken Rundlauf, Byte für Byte
```

- Gesamt: 5016 bestanden / 0 fehlgeschlagen / 0 ignoriert, 262 Test-Binaries, alle Kerne im Release-Modus.
- CI hat sieben Jobs: Ghost-Write-Abwehr, Bauen plus alle Tests, wasm32-Build, statische WGSL-Prüfung, Bitstrom-Vergleich mit offiziellem OpenEXR, Node-Host-Gegenprüfung sowie Paketgröße und First-Frame-Trend.
- Der Hygiene-Scan hat noch Treffer: die verteilte Dokumentationsebene ist sauber, der Rest liegt in Quellkommentaren und nur im Repo vorhandenen Dateien. Das Skript hält Reste sichtbar und einzeln bereinigbar.

Vier abhängigkeitsfreie Prüfskripte (nur Node): Ghost-Write-Abwehr mit Gegen-Selbsttest, Open-Source-Hygiene-Scan, Compliance-Selbstprüfung (9/9 bestanden plus 8/8 Gegenbeweise) und Verpackungs-Rundlauf. Eine Prüfung hat zwei Ergebnisse: bestanden oder fehlgeschlagen.

<a id="boundaries"></a>
## Ehrliche Grenzen

Das Folgende wird heute ausdrücklich nicht unterstützt:

- **DNG-Kompression**: `Compression=1/7/8` wird unterstützt (einschließlich 32946 Deflate), aber echte Kameramodelle sind nicht an Handproben geprüft. Die Werte 6, 34892, 34712 und 52546 werden strukturiert abgelehnt.
- **mp3 / AAC / FLAC**: Dekodierung über externes ffmpeg, Kodierung nicht selbst implementiert. ffmpeg installieren oder bei WAV bleiben.
- **2D-Vektorpfad-Rasterisierung auf der GPU**: aktiviert, passende Vulkan-SPIR-V- und WebGPU/WGSL-Compute-Kernel, Byte-gleich zur CPU-Scanline; ohne Gerät Rückfall auf CPU. 3D-Kurvenkörper nutzen weiter den bestehenden GPU-Stapelpfad und fallen nicht in diesen Bereich.
- **Metal**: codefertig, aber ohne eigenständiges Backend und nicht aktiviert; `is_available()` immer false, nicht auf Hardware geprüft. Anbindbar, sobald Apple-Hardware und eine eigene Backend-Aufgabe vorhanden sind.
- **WebGPU**: codefertig, aber die unterstützte Fläche bleibt Chrome und Edge; 4 Browser-Umgebungen / 2 Geräte / 2 Artefaktstände bestehen jeweils 19/19, der Hardware-Adapter ist bestätigt (`isFallbackAdapter=false`), die Desktop-Stufe ist ungeprüft.
- **Hardware-Kodierung**: ein Probe-Gerüst für drei Plattformen, ohne Implementierung.
- **GPU-Beschleunigung**: Richtigkeit nur auf lavapipe geprüft; echte GPU-Beschleunigung wird weder gemessen noch beziffert, da lavapipe-Werte scheinwerte sind.
- **Hygiene-Scan**: vorhandene Treffer in Quellkommentaren werden einzeln bereinigt, das Skript verfolgt sie.

<a id="compliance"></a>
## Compliance und Lizenz

Fremde Code-Abhängigkeiten sind null, per Selbstprüfung bestätigt:

- **C1 Kein fremder Code**: Laufzeit- und Testabhängigkeiten sind alle `path`-Abhängigkeiten im Repo; kein `build.rs`, keine nativen Link-Anweisungen; `Cargo.lock` enthält nur Pakete aus diesem Repo.
- **C2 Vollständiges Asset-Register**: alle fünf Asset-Einträge haben ihre Haupt-tabellen-Felder; Schriften stehen unter SIL OFL 1.1, der vollständige Lizenztext liegt bei der Schrift unter `src/prism-text/font_data/LICENSE`.
- **C3 Fremde Hinweise**: `Compliance/THIRD-PARTY-NOTICES.md` trennt ausdrücklich Daten-Assets von Code-Abhängigkeiten.

Apache License 2.0, siehe [`LICENSE`](../LICENSE). Bei Weiterverteilung die Hinweise und das Asset-Register unter `Compliance/` erhalten.

<p align="center">
  <sub>Titelbild und DSL-Screenshot werden beide von der Engine selbst gerendert; die Parameter stehen in den Bildunterschriften und in <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
