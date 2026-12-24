<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Moteur multimédia procédural</h3>

<p align="center">
  <sub>Décoder · Composer · Lancer de rayons · Simuler · Synthétiser · Encoder &nbsp;|&nbsp; Image fixe · Séquence · Montage final</sub>
</p>

<p align="center">
  <a href="../README.md">中文</a>
  · <a href="README.en.md">English</a>
  · <a href="README.de.md">Deutsch</a>
  · <a href="README.es.md">Español</a>
  · <b><a href="README.fr.md">Français</a></b>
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
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Nature morte rendue par Prism Engine">
</p>

<p align="center">
  <sub>Pas une maquette, une sortie du moteur : 1200×675 · 256 spp · lancer de rayons + BSDF physique + tonemapping ACES. Source de la scène : <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>1017</b> fichiers · <b>37</b> crates · <b>411 000</b> lignes de Rust · <b>5319</b> tests · <b>25,09 MiB</b> en un seul fichier</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Sommaire</summary>

- [Ce que peut faire le moteur](#capabilities)
- [Opérationnel en trois minutes](#quickstart)
- [Écrire une scène](#one-scene)
- [Ou simplement l'API Rust](#rust-api)
- [Quelques conceptions qui méritent d'être expliquées](#internals)
- [Choix d'ingénierie](#engineering)
- [Architecture](#architecture)
- [Compiler et gates](#build-test)
- [Limites honnêtes](#boundaries)
- [Conformité](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## Ce que peut faire le moteur

Prism Engine assemble en un seul pipeline le décodage, la composition, le lancer de rayons, la simulation physique, la synthèse audio et l'encodage du montage final. On lui fournit un fichier de scène `.prism`, ou on appelle l'API Rust ; la sortie est une image fixe, une séquence d'images ou un montage final.

L'image fixe et la vidéo proviennent de la même description de scène. Figer un instant donne une image fixe ; avancer le long de l'axe temporel et enregistrer donne une vidéo. Les deux empruntent le même chemin d'évaluation.

Ci-dessous, la visite étape par étape ; la liste complète est dans le code source.

### Lire

Bitmaps : PNG (8/16 bits, inversion des filtres), JPEG baseline (IDCT en virgule fixe, identique au bit près entre plateformes), EXR (lecture/écriture, familles de compression, DWA), RAW d'appareil, et GIF / APNG image par image. Le son se lit depuis un WAV.

Les formats de scène couvrent glTF, OBJ et USDA, et les formats binaires USD `.usdc` et `.usdz` peuvent aussi être décodés; le côté écriture de l'export couvre également glTF / OBJ / USD, avec aller-retour sans perte. Les graphes de nœuds MaterialX lisent 21 types de nœuds, 45 alias et 17 emplacements BSDF. Les polices se chargent en TTF/OTF avec une repli à quatre niveaux : intégrée → utilisateur → sous-ensembles semences multi-écritures → symboles mathématiques.

### Composer et dessiner

La composition couvre l'analyse OpenType, le shaping GSUB/GPOS, le bidirectionnel UAX #9, les quatre formes arabes et la composition verticale. La composition de formules gère les indices/exposants, fractions, radicaux, matrices et grands opérateurs. Le DSL compile v1/v2 en un graphe de triplets. Au-dessus se situent cinq combinateurs de haut niveau (carton titre / bandeau bas / écran divisé / Ken Burns / morph entre scènes), plus quatre transitions et morph, tous échantillonnables à tout instant.

Le rendu utilise le lancer de rayons avec des BSDF physiques : diffus, spéculaire, verre, métal, subsurface. Le verre et le métal passent par une inversion stochastique (série de Neumann, Monte Carlo). Les volumes utilisent le modèle hétérogène de Woodcock. Le rendu offre en outre le rendu spectral, le débruitage SVGF-OIDN, l'échantillonnage adaptatif par pixel, des caméras physiques avec distorsion / flare, ACEScg et des préréglages de style NPR; les critères de longue traîne sont atteignables via la chaîne de livraison.

L'intersection suit deux voies. Sphères, cylindres, cônes, tores et surfaces de révolution utilisent des solutions analytiques, les quartiques étant résolues par la forme fermée de Ferrari ; sur GPU, cela devient une tessellation à tolérance de corde plus un SAH-BVH, à différence nulle sur les quatre primitives. Les maillages triangulaires utilisent un SAH-BVH avec tri stable pour une construction déterministe. Les maillages peuvent aussi être cuits en SDF pour booléens, déformation de domaine et collision exacte.

Le pipeline de textures couvre UV, filtrage bilinéaire et trilinéaire, 7 niveaux mip, cartes de normale et de rugosité et décodage sRGB. L'éclairage est un environnement HDR avec échantillonnage par importance IBL et MIS. Le reste inclut l'instanciation de géométrie (112 B d'emplacements d'instance plus BLAS locales partagées), la subdivision Catmull-Clark et le déplacement, l'échantillonnage adaptatif par pixel, les milieux participants multi-régions (régions disjointes plus un ordre total de priorité), la géométrie de mèches et l'échantillonnage Marschner.

La couche d'expression utilise 10 primitives aveugles au pixel (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, optionnellement `func_φ`) pour décrire tout film intégrable ; les primitives sont totales, non tronquées et arbitrairement imbriquées, avec `Track::Field` comme sortie générale, complètes sous L¹. Au-dessus se trouvent 19 briques prêtes à l'emploi (vulgarisation mathématique, courts métrages émotionnels, 3D, visualisation de données, motion design) couvrant environ 99 % des besoins courants. Étendre une famille Track utilise la table de déclaration `register_track!`, qui ramène en un seul endroit les cinq points à modifier et vérifie l'exhaustivité à la compilation ; `Viewport` / `GroupTrack` prennent en charge la composition récursive imbriquée, et le contexte d'évaluation de champ porte désormais le temps continu et la résolution. Côté approximation, il offre l'approximation rationnelle (division de fonction totale), les méthodes spectrales (sin / cos / exp), les ondelettes (Haar) et l'optimisation polynomiale (changement de base Cheb) : les familles de pôles Padé sont reconstruites exactement, les familles analytiques convergent exponentiellement et le changement de base Cheb réduit l'erreur de façon mesurable, avec un document de preuve mathématique. Côté géométrie : contours marching squares, icosphères procédurales, caméra 3D, scale_ruler / gauge / board3d, ainsi qu'un ensemble de verbes de modélisation 3D (extrude / bevel / inset / loopcut / knife / bridge, decimate / remesh, habillage squelettique, Bezier / NURBS / loft) et un registre de 35+ briques; la complétude 3D est une affirmation de capacité constructive, pas un argument d'approximation.

### Bouger

Corps rigides, déformables, tissu, articulations, fluides et fracture partagent un seul solveur XPBD — essentiellement six jeux de paramètres de la même boucle de projection de contraintes. En plus : fumée FLIP, systèmes de particules (avec AudioReactive), contraintes et shading de cheveux, champs de flux, systèmes L, automates cellulaires, réaction-diffusion, fractales, Voronoi, ainsi que ressorts en forme fermée et keyframes.

### Étalonnage et son

L'étalonnage secondaire utilise des sélections HSL plus des courbes RVB. Il existe des presets cinematic, film et anime, avec des paramètres pour chacun des trois niveaux brouillon / standard / cinéma. Outre blur, bloom, vignette, aberration chromatique, sharpen, glitch et dissolve, on trouve la halation, un grain argentique à deux échelles dérivé dans l'espace du pixel et un débruiteur trois-en-un. NPR propose quatre préréglages de style : toon, watercolor, halftone, oil. La gestion des couleurs couvre les fonctions de transfert PQ / HLG, la conversion entre sRGB linéaire et ACEScg, la transformation de sortie ACES et la conversion de config.ocio en une LUT 1D/3D en virgule fixe Q24.

Le son est un noyau DAW intégré : oscillateurs PolyBLEP anti-repliement, enveloppes ADSR en forme fermée, 4 presets d'ambiance, bibliothèque de gammes et 12-TET, une machine à états de grammaire fonctionnelle pour les progressions d'accords avec conduite des voix, un arpégiateur, une boîte à rythmes par pas et une grille de mesures et de temps. Également : parseur SMF écrit à la main, sampleur SFZ, synthèse granulaire, modélisation physique, panoramique spatial, chaînes d'effets, mixage multipiste et limiteur de crête. Beat / onset / FFT, cuisson AudioReactive et normalisation de sonie sont pris en charge. WAV 16/24/32 bits en aller-retour octet pour octet exact. Le côté audio dispose en outre d'un système d'expression E* unidimensionnel (`AudioExpr`) couvrant synthèse, mixage, spatialisation et chaînes d'effets : tout audio peut être produit.

### Sortie et intégration

Un conteneur PRMV propriétaire (v2/v3, v3 lit v1/v2) avec codage temporel de trames I/P, contrôle de débit water-filling plus estimation de mouvement qpel sous-pixel, mesuré à PSNR +2,577 dB et −21,6 % de taille. Les conteneurs et codecs sont écrits en interne pour FLAC, MKV et MP4 (aucun crate tiers, flux de bits réellement lisibles), et côté Metal VideoToolbox produit des flux réels ; MJPEG n'est plus le défaut et les multiconteneurs AVI / MP4 / MKV sont pris en charge. Il y a aussi des séquences EXR, une ferme de trames multiprocessus (reprise possible, MD5 parallèle == MD5 série) et le mapping temporel NLE avec keyframes.

Les points d'entrée comprennent trois outils MCP stdio (`scene_check` / `render_submit` / `diagnose`), un SDK de nœuds avec négociation de version sémantique plus un paquet de nœuds d'exemple, une CLI (`render` / `preview` / `film` et autres sous-commandes), un éditeur interactif à deux niveaux d'aperçu (Draft motifs géométriques, Real faible spp, même source que le montage final, identique au bit près, avec incréments par signature de sous-graphe), un viewport de code Web (code à gauche, image à droite, deux niveaux commutables, IA via MCP externe), les manifestes batch en produit cartésien et un squelette de sonde d'encodeur matériel pour trois plateformes (VideoToolbox / NVENC / VAAPI). Une description de film unifiée fait de l'image, de l'audio, du champ, de la sonde, de l'AOV et de l'état d'interaction des pistes de première classe, trois modes partageant un même arbre d'état ; les capacités auparavant déconnectées sont toutes pilotables depuis la chaîne de livraison, et la piste audio du film est vérifiée par ffprobe comme un PCM réel non silencieux.

À part : l'art génératif (champs de flux, systèmes L, automates cellulaires, réaction-diffusion, Mandelbrot, Voronoi, draw-on vectoriel et graphiques) et une couche d'inférence IA simulée déterministe (storyboard / sous-titres / indications de couleur) : les poids du modèle sont lus comme des données, la multiplication-addition est écrite ici, aucun framework ML n'est importé. Il y a en outre des jumeaux numériques (import CSV / champ de voxels, couplage optique-thermique et déformation mécanique, sondes, RIR acoustique de salle arbitraire), des données synthétiques (AOV / G-Buffer 15 canaux, randomisation de domaine, pipeline de datasets, 4K HEVC), des jeux (entrée / machine à états / rejeu, destruction, primitives de gameplay, mixage dynamique, démo jouable) et un terminal monofichier (HTML hors ligne de 1,49 MiB, outil d'annotation, persistance).

Les limites de chaque capacité figurent dans [Limites honnêtes](#boundaries).

<a id="quickstart"></a>
## Opérationnel en trois minutes

```bash
# 1. Récupérer le paquet source en un seul fichier et vérifier son SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/prism-engine-v4.0.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v4.0.0/SHA256SUMS.txt
grep 'v4.0.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Extraire le script de dépaquetage embarqué (Node 18+ seulement, sans npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v4.0.0-source.txt > unpack.cjs
node unpack.cjs                    # restaure 1017 fichiers

# 3. Compiler et lancer toute la suite de tests
cargo test --workspace --release     # 5319 passed / 0 failed

# 4. Sans rien écrire, le regarder rendre
cargo run -p prism-app --release     # scène de démonstration intégrée
```

Après dépaquetage, on obtient un workspace Cargo ordinaire (37 crates sous `src/`) ; à partir de là, tout se comporte comme dans un projet Rust. La première compilation prend quelques minutes.

> Chemin le plus court : sauter les étapes 1 et 2 et simplement lancer `cargo run -p prism-app --release` dans le dépôt complet de l'éditeur.

<a id="one-scene"></a>
## Écrire une scène

`.prism` est le langage de description de scènes du moteur. Voici un plan de trois secondes complet et directement rendable — sphère, matériau, caméra orbitale, lumière directionnelle, durée, étalonnage et spécification de sortie, le tout dans un seul fichier texte.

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
cargo run -p prism-app --release -- examples/spin_red_ball.prism          # séquence d'images
cargo run -p prism-app --release -- render examples/w2d_showcase.prism \
    --out out/demo.mp4                                                     # film fini en un appel
```

Une première ligne `// prism-dsl 2` bascule sur le front-end V3.0 : forme fichier unique (actifs verrouillés par empreinte de contenu), `seed` et `finish` comme champs de première classe, tout paramètre pilotable dans le temps via des canaux nommés. Sans en-tête de version, ou avec `// prism-dsl 1`, le chemin v2 est conservé avec une sortie identique au bit près. `render` compile, évalue image par image et encode directement dans un conteneur, sans images intermédiaires sur disque. Les nœuds non pris en charge produisent une erreur explicite `R5xxx`, jamais une omission silencieuse.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Image de titre rendue depuis le DSL">
  <sub>Image 10 de `examples/w2d_showcase.prism` : une sphère 3D, un calque de texte, un étalonnage et une piste de fondu partagent une même timeline.</sub>
</p>

<a id="rust-api"></a>
## Ou simplement l'API Rust

Si vous préférez éviter le DSL, appelez directement la bibliothèque. Voici le squelette de l'image d'en-tête ; la scène complète fait 190 lignes, voir [`docs/gallery/gallery.rs`](gallery/gallery.rs).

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
    Vec3::new(0.0, 1.2, 4.8),   // œil
    Vec3::new(0.0, 0.72, 0.0),  // cible
    Vec3::new(0.0, 1.0, 0.0),   // haut
    30.0, 0.05, 4.85, 0.0, 1.0 / 48.0,
);
let ctx = EvalCtx::new(20261028, 0, 0);
let params = RenderParams::new(256, 10);  // 256 échantillons par pixel, jusqu'à 10 rebonds

// Un pixel : scène, caméra, contexte d'échantillonnage, coordonnée de pixel, résolution, paramètres
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` est une fonction pure : scène, caméra, contexte d'échantillonnage et coordonnée de pixel en entrée ; RGB linéaire en sortie. À paramètres égaux, elle renvoie des bits identiques quel que soit le thread ou l'ordre d'appel, donc le rendu parallèle n'a besoin d'aucune synchronisation.

<a id="internals"></a>
## Quelques conceptions qui méritent d'être expliquées

Ce qui suit est une infrastructure interne au moteur, sans rapport avec la prise en charge des formats.

### Pourquoi le son peut pendre à la même timeline

Ce que le son peut faire est décrit à la section précédente ; ici, comment il fonctionne :

- **Chaque fonction est une fonction pure de ses paramètres** : la même partition recalculée à n'importe quelle position de seek donne des échantillons identiques au bit près, sans dépendre de l'historique de lecture
- **AudioReactive est cuit en fonction pure par image** : l'image N lit une fenêtre fixe, donc sauter des images, lire à l'envers ou découper en parallèle ne change pas le résultat
- **Le mixage est de l'algèbre linéaire parallèle hors ligne** : sommation multipiste plus fondus et limiteur de crête, sans machine à états cachée

> Limite : l'encodage AAC / mp3 n'est pas implémenté ici (histoire des brevets plus charge de travail) ; il passe par ffmpeg externe.

### Un registre de noyaux définissables

Chaque type de nœud du moteur est une solution particulière d'un triplet « noyau + réseau + dual ». Des tiers peuvent enregistrer statiquement de nouvelles solutions avec `registry!`, sans toucher au cœur du moteur :

- Inclusion statique : la macro se développe dans le crate qui définit ; `inventory` et les proc-macros sont interdits pour garder zéro dépendance
- L'enregistrement effectue une vérification en trois questions (forme du noyau / réseau / dual) ; une réponse incomplète est refusée avec une erreur en trois parties
- Les solutions officielles et personnalisées partagent le même registre et sont indistinguables à l'exécution
- Mathématiquement, cela correspond aux six stratégies d'inversion de l'équation d'opérateur `f = g + Kf` (exacte / stochastique / locale / régularisée / itérative / spectrale). Ajouter une capacité, c'est déclarer un triplet, pas corriger la boucle de rendu

### GPU : trois backends, tous fonctionnent réellement

| Backend | État | Preuve |
| --- | --- | --- |
| **Vulkan** | Fonctionne réellement | Pipelines compute + rendu ; fonctionne sur lavapipe, sortie **identique octet pour octet (0 différence)** à la référence CPU ; `is_available()` est un auto-contrôle compute ∧ render. Un lanceur wavefront en cinq étapes (`render_wavefront_frame`, noyaux generate / extend / connect / shade / accumulate) a une différence 0 pixel pour pixel avec le mégakernel, 4 contre 8 rebonds à PSNR 47,23 dB |
| **Metal** | Fonctionne réellement | Compute + rendu réels sur macOS 26 Apple Paravirtual, comparaison bit à bit avec la référence CPU |
| **WebGPU** | Fonctionne réellement | Exécution réelle sur SwiftShader + Chromium avec interface, comparée à la référence CPU ; chaîne de livraison utilisable |

Les trois backends exécutent du compute réel + des noyaux représentatifs sur matériel réel, SKIP est interdit et l'auto-test anti-faux-vert est conservé.

<a id="engineering"></a>
## Choix d'ingénierie

Quelques choix qui traversent le développement :

- **Aucun code tiers** : les dépendances d'exécution et de test sont toutes des dépendances `path` internes ; pas de `build.rs`, pas de liaison native, et la compilation ne va pas sur le réseau. Le prix : chaque format, algorithme, police et codec est écrit ici.
- **Sortie déterministe au bit près** : IDCT en virgule fixe, séquences d'échantillonnage fixes, un hachage de configuration à quatre dimensions ; même entrée, mêmes bits sur toute plateforme.
- **Distribution en un seul fichier** : tout le code est fusionné en un texte UTF-8 et restauré par `node unpack.cjs`, pour qu'envoyer et télécharger un seul fichier soit pratique.
- **Rejet explicite des entrées invalides** : les pas de physique (XPBD / SPH / cheveux / mouvement de caméra) renvoient des erreurs structurées pour les valeurs non finies ou non positives ; la construction du couplage de champs (`CoupledState::new`) rejette une température ambiante ou des champs d'éclairage/contrainte non finis (TW2008 / TW2009) ; la divergence est capturée par `DivergenceDetector`. Les entrées limites ne produisent jamais de NaN silencieusement.

Comment le déterminisme est vérifié : clôture des signatures (changer un paramètre doit changer la clé de cache), points fixes d'octets (aller-retour USD / WAV, bitstream EXR contre l'OpenEXR officiel), aller-retour d'empaquetage (deux empaquetages donnent le même SHA-256 ; l'extraction compare chaque octet), valeurs d'or des tests (tolérance 1e-6, résidu mesuré 4,53e-7). Côté CPU, le SIMD couvre x86_64 AVX2 et aarch64 NEON avec un repli scalaire, et l'identité bit à bit entre chemins est une ligne rouge ; côté GPU, le benchmark du noyau physique wavefront fonctionne réellement sur les trois backends. Le SHA-256 du paquet source v4.0.0 est `def1cd5324504065232f6da36ed9ece8006e12f191ab7467d02ec944ad8d8e95`.

<a id="architecture"></a>
## Architecture

```mermaid
flowchart LR
    IN["Entrée<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Composition<br/>prism-dsl<br/>graphe de nœuds · canaux · timeline"]
    DSL --> RT["Évaluation<br/>raster 2D · lancer de rayons 3D<br/>physique · particules · art génératif"]
    DSL --> AU["Audio<br/>prism-audio<br/>synthèse · arrangement · mixage"]
    RT --> FX["Post<br/>étalonnage · bloom · débruitage · NPR"]
    FX --> OUT["Livraison<br/>PRMV · ffmpeg · séquences EXR"]
    AU --> OUT
```

37 crates groupés par responsabilité :

| Groupe | Crates |
| --- | --- |
| Noyau | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| E/S médias | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Rendu | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` · `prism-v4render` |
| Animation / génératif | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Texte / UI | `prism-text` · `prism-code` · `prism-app` |
| Avancé | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Multidomaine / livraison | `prism-twin` · `prism-synth` · `prism-game` · `prism-terminal` · `prism-webview-wasm` · `prism-film` |
| Sidecar (feature gate) | `prism-ffi-hwenc` |

Structure après dépaquetage :

| Chemin | Contenu |
| --- | --- |
| `src/` | Sources des 37 crates (nommées `crates/` dans le dépôt, réorganisées pour la distribution) |
| dans le paquet `Compliance/` | Vérification zéro dépendance, avis tiers, registre des actifs |
| `开发者指南.md` | Guide du développeur : démarrage / architecture / noyau mathématique / portes / extension |
| `tools/` | Scripts de portes et de paquetage |
| `examples/` | Exemples `.prism` et paquets de nœuds (lus par `include_str!` ; un fichier manquant casse la compilation) |
| `.github/workflows/` | Configuration CI |

> Les documents de conception (`docs/设计/`) ne vivent que dans le dépôt complet de l'éditeur et ne sont pas distribués ; le crate de démonstration `prism-anim-demo` n'est pas empaqueté non plus.

<a id="build-test"></a>
## Compiler et gates

```bash
cargo test --workspace --release      # 5319 passed / 0 failed / 0 ignored
cargo xtest                           # alias équivalent
cargo test -p prism-core --release    # test de fumée d'un crate

node tools/ghost_guard.mjs --check    # défense écriture fantôme : G1 redéfinition / G2 sur-ensemble strict / G3 doc de premier niveau / G4 compilation
node tools/hygiene_scan.mjs           # hygiène : liste chaque terme interne restant (fichier:ligne), exit 1 si touché
node tools/compliance_check.mjs       # auto-contrôle de conformité : doit passer 9/9
node tools/compliance_check.mjs --self-test  # preuve inverse : doit échouer, montrant que le critère discrimine
node tools/pack_source_txt.mjs --verify      # aller-retour paquetage/dépaquetage, octet par octet
```

- Suite complète : 5319 passed / 0 failed / 0 ignored, 292 sections de tests, tous les cœurs (release).
- La CI compte sept jobs au vert : défense écriture fantôme, compilation + tests complets, compilation wasm32, tests sur hôte Node, contrôle d'interopérabilité DWA, vérification statique WGSL, pipeline de calcul macOS Metal.
- Le scan d'hygiène a encore des occurrences : la couche documentaire distribuée est propre, le reste se trouve dans les commentaires de source et les fichiers propres au dépôt. Le script garde les restes visibles et corrigeables un par un, sans prétendre que tout est propre.

Quatre scripts de gate sans dépendance (Node uniquement) : défense contre les écritures fantômes (avec auto-test inverse), scan d'hygiène open source, auto-contrôle de conformité (9/9 réussis plus 8/8 preuves d'échec quand il faut) et vérification aller-retour du paquet. Un gate n'a que deux issues : réussir, ou échouer.

<a id="boundaries"></a>
## Limites honnêtes

Voici ce qui n'est explicitement pas pris en charge, ou seulement en partie, aujourd'hui :

- **Compression DNG** : prend en charge `Compression=1/7/8` (dont 32946 Deflate), mais les modèles d'appareils réels ne sont pas validés par échantillon ; les valeurs 6/34892/34712/52546 sont rejetées structurellement.
- **mp3 / AAC** : le décodage passe par une sonde ffmpeg externe ; l'encodage n'est pas implémenté ici ; FLAC est écrit en interne (aucun crate tiers, flux de bits réellement lisibles). Installer ffmpeg, ou rester en WAV.
- **Rastérisation de chemins vectoriels 2D sur GPU** : activée ; Vulkan SPIR-V et WebGPU/WGSL compute suivent la même forme, identiques au bit près au scanline CPU ; repli automatique sur le CPU sans périphérique. Les primitives courbes 3D gardent leur parcours GPU par pile et sont hors du cadre de ce point.
- **Metal** : compute + rendu réels sur macOS 26 Apple Paravirtual, comparaison bit à bit avec la référence CPU ; ce backend n'est disponible que sur les plateformes Apple.
- **WebGPU** : exécution réelle sur SwiftShader + Chromium avec interface, comparée à la référence CPU, chaîne de livraison utilisable ; nécessite un environnement de navigateur doté de WebGPU.
- **Encodage matériel** : squelette de sonde pour trois plateformes ; Metal VideoToolbox produit des flux de bits réels.
- **Accélération GPU** : la correction n'a été vérifiée que sur lavapipe ; l'accélération GPU réelle n'est pas mesurée, aucun nombre n'est écrit. Les nombres de lavapipe sont des pseudo-valeurs.
- **Scan d'hygiène** : occurrences existantes dans les commentaires de source, à corriger une par une ; le script les suit.

<a id="compliance"></a>
## Conformité

Les dépendances de code tiers sont nulles, vérifiées par auto-contrôle :

- **C1 Zéro code tiers** : les dépendances d'exécution et de test sont toutes des dépendances `path` internes ; pas de `build.rs`, pas de directive de liaison native ; `Cargo.lock` ne contient que des paquets du dépôt.
- **C2 Registre d'actifs complet** : les cinq entrées d'actifs ont tous les champs de la table principale ; les polices sont distribuées sous SIL OFL 1.1 avec le texte intégral de la licence à côté de la police dans `src/prism-text/font_data/LICENSE`.
- **C3 Avis tiers** : `Compliance/THIRD-PARTY-NOTICES.md` sépare explicitement les actifs de données des dépendances de code.

Apache License 2.0, voir [`LICENSE`](../LICENSE). Lors d'une redistribution, conservez les avis et le registre d'actifs sous `Compliance/`.

<p align="center">
  <sub>L'image d'en-tête et la capture DSL ont été rendues par le moteur lui-même ; les paramètres figurent dans les légendes et dans <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
