<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/prism-mark.png" width="140" alt="Prism Engine">
</p>
<h1 align="center">Prism Engine</h1>

<h3 align="center">Moteur multimédia procédural</h3>

<p align="center">
  <sub>Décoder · Composer · Path tracing · Simuler · Synthétiser · Encoder &nbsp;|&nbsp; Image fixe · Séquence · Montage final &nbsp;|&nbsp; CPU + Vulkan</sub>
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
  <img src="https://img.shields.io/badge/crates-30-blue.svg" alt="Crates">
  <img src="https://img.shields.io/badge/distribution-single--file%20TXT-lightgrey.svg" alt="Distribution">
  <a href="https://github.com/Qianjinqie/prism-engine/releases"><img src="https://img.shields.io/badge/release-v3.5.0-blue.svg" alt="Release"></a>
</p>

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/still-life.png" width="880" alt="Nature morte rendue par Prism Engine">
</p>

<p align="center">
  <sub>Pas une maquette, mais une sortie du moteur : 1200×675, 256 spp, path tracing + BSDF physique + mappage de tons ACES. Scène : <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>

<p align="center">
  <sub><b>875</b> fichiers &nbsp;·&nbsp; <b>30</b> crates &nbsp;·&nbsp; <b>376 k</b> lignes de Rust &nbsp;·&nbsp; <b>5016</b> tests &nbsp;·&nbsp; <b>23,74 MiB</b> en un seul fichier</sub>
</p>

<!-- TOC-START -->
<details>
<summary>Sommaire</summary>

- [Ce que fait le moteur](#capabilities)
- [Opérationnel en trois minutes](#quickstart)
- [Écrire une scène](#one-scene)
- [Ou seulement l'API Rust](#rust-api)
- [Quelques points à préciser](#internals)
- [Choix d'ingénierie](#engineering)
- [Architecture](#architecture)
- [Compiler et vérifier](#build-test)
- [Limites honnêtes](#boundaries)
- [Conformité et licence](#compliance)

</details>
<!-- TOC-END -->

<a id="capabilities"></a>
## Ce que fait le moteur

Prism Engine réunit décodage, composition typographique, path tracing, simulation physique, synthèse audio et encodage final dans un seul pipeline. On lui donne un fichier de scène `.prism` ou un appel depuis Rust ; il renvoie une image fixe, une séquence d'images ou un montage terminé.

L'image fixe et la vidéo viennent de la même description de scène. Figer un instant donne une image fixe ; avancer le long de l'axe temporel et enregistrer donne de la vidéo. Les deux passent par le même chemin d'évaluation.

Ci-dessous, par étape. La liste complète se trouve dans le code source.

### Lire

Images matricielles : PNG (8/16 bits, inversion des filtres), JPEG baseline (IDCT en virgule fixe, bit à bit identique sur toutes les plateformes), EXR (lecture et écriture, familles de compression, DWA), RAW d'appareil photo, et GIF/APNG image par image. L'audio lit le WAV.

Formats de scène : import de glTF, OBJ et USDA, ainsi que les formes binaires USD .usdc et .usdz. Les graphes de nœuds MaterialX couvrent 21 types de nœud, 45 alias et 17 emplacements BSDF. Les polices TTF et OTF se chargent via une chaîne de repli à quatre niveaux : intégrée, utilisateur, sous-ensembles multilingues, puis symboles mathématiques.

### Composer et rendre

La composition couvre l'analyse OpenType, le façonnage GSUB/GPOS, le texte bidirectionnel UAX #9, les quatre formes arabes et la disposition verticale. Les formules gèrent les exposants et indices, les fractions, les radicaux, les matrices et les grands opérateurs. DSL v1 et v2 se compilent en un graphe de triplets. Au-dessus se placent cinq combinateurs : carton de titre, bandeau de nom, écran partagé, Ken Burns et morph entre scènes, plus quatre transitions et morph, tous échantillonnables à tout instant.

Le rendu utilise le path tracing avec des BSDF physiques : diffus, spéculaire, verre, métal et subsurface. Le verre et le métal passent par une inversion stochastique (Monte Carlo en série de Neumann). Les volumes emploient le modèle hétérogène de Woodcock.

L'intersection suit deux voies. Sphères, cylindres, cônes, tores et surfaces de révolution utilisent des solutions analytiques, les quartiques étant résolues par la forme fermée de Ferrari. Sur GPU, elles deviennent une tessellation à tolérance de corde plus un SAH-BVH, les quatre primitives affichant une différence nulle. Les maillages triangulaires utilisent un SAH-BVH avec tri stable pour des constructions déterministes. Les maillages peuvent aussi être cuits en SDF pour les opérations booléennes, la déformation de domaine et la collision exacte.

Le pipeline de textures couvre les UV, le filtrage bilinéaire et trilinéaire, 7 niveaux de mip, les cartes normales et de rugosité, et le décodage sRGB. L'éclairage est un environnement HDR avec échantillonnage d'importance IBL et MIS. Parmi les autres capacités figurent l'instanciation géométrique (emplacements d'instance de 112 B plus BLAS local partagé), la subdivision Catmull-Clark avec déplacement, l'échantillonnage adaptatif par pixel, les milieux participants multirégions (régions disjointes avec ordre de priorité), la géométrie de mèches de cheveux et l'échantillonnage de Marschner.

La couche d'expression décrit tout film intégrable avec 10 primitives aveugles au pixel (`const` / `T` / `X` / `Y` / `add` / `mul` / `scale` / `hinge` / `clamp01` / `rgb`, avec `func_φ` en option). Toutes sont des fonctions totales, non tronquées, librement imbriquables, exposées via `Track::Field` et complètes pour les films intégrables sous L¹. Au-dessus se trouvent 19 briques prêtes à l'emploi dans cinq catégories de film : vulgarisation mathématique, films d'ambiance, 3D, visualisation de données et motion design. Elles couvrent environ 99 % des besoins courants. Ajouter un type de Track se fait avec la table de déclaration `register_track!`, qui réduit cinq points de modification à un seul et vérifie l'exhaustivité à la compilation. `Viewport` et `GroupTrack` permettent une composition imbriquée récursive, et le contexte d'évaluation du champ transporte le temps continu et la résolution. Côté géométrie s'ajoutent les isolignes marching squares, les icosphères procédurales, une caméra 3D et scale_ruler / gauge / board3d.

### Animer

Corps rigides, corps souples, tissu, articulations, fluides et fracture partagent un seul solveur XPBD : six jeux de paramètres du même cycle de projection de contraintes. S'y ajoutent la fumée FLIP, les systèmes de particules (avec AudioReactive), les contraintes et l'ombrage des cheveux, les champs de flux, les L-systèmes, les automates cellulaires, la réaction-diffusion, les fractales, Voronoi, les solutions fermées de ressorts et les keyframes.

### Couleur et son

La correction secondaire utilise des sélections HSL plus des courbes RGB. Il existe des préréglages cinematic, film et anime, avec des réglages distincts pour les niveaux brouillon, standard et film. Outre blur, bloom, vignette, aberration chromatique, sharpen, glitch et dissolve, on trouve le halation, le grain de pellicule à double échelle dérivé dans l'espace pixel et une réduction de bruit trois en un. NPR propose quatre styles : toon, watercolor, halftone et oil. La gestion des couleurs couvre les fonctions de transfert PQ et HLG, la conversion entre sRGB linéaire et ACEScg dans les deux sens, la transformation de sortie ACES et la conversion de configurations OCIO en LUT 1D/3D en virgule fixe Q24.

Le son est un noyau DAW intégré : oscillateur PolyBLEP anti-aliasing, enveloppe ADSR en forme fermée, 4 préréglages d'ambiance, bibliothèque de gammes avec 12-TET, automate à états avec grammaire fonctionnelle pour les progressions d'accords et conduite des voix, arpégiateur, boîte à rythmes par pas et grille de mesures et temps. Viennent s'y ajouter l'analyse SMF écrite à la main, l'échantillonneur SFZ, la synthèse granulaire, la modélisation physique, la spatialisation, les chaînes d'effets, le mixage multipiste et la limitation sûre des crêtes. L'analyse de beat, onset et FFT, le formatage AudioReactive et la normalisation de la sonorité sont inclus. Le WAV 16/24/32 bits fait un aller-retour octet pour octet.

### Sortie et intégration

Un conteneur PRMV propriétaire (v2 et v3, v3 lisant v1 et v2) porte le codage temporel des images I/P, la régulation de débit water-filling et l'estimation de mouvement sous-pixel qpel ; le PSNR mesuré est de +2,577 dB et la taille baisse de 21,6 %. ffmpeg est détecté à l'exécution : s'il est installé, il envoie vers H.264 ou HEVC via stdin ; sinon, il recule vers MJPEG. Il y a aussi des conteneurs MP4 et MJPEG, des séquences EXR, une ferme d'images multiprocédés avec tâches reprenables (MD5 parallèle égal à MD5 séquentiel) et le mappage temporel NLE avec keyframes.

Les points d'intégration sont trois outils MCP stdio (`scene_check` / `render_submit` / `diagnose`), un SDK de nœuds avec négociation de version sémantique et paquet de nœuds d'exemple, une CLI (`render` / `preview` et autres), un éditeur interactif à deux niveaux d'aperçu (Draft pour les motifs géométriques, Real en faible spp, identique octet pour octet à l'image finale) avec incréments par signature de sous-graphe, les produits cartésiens de manifestes par lot, et un squelette de sonde d'encodeurs matériels sur trois plateformes (VideoToolbox / NVENC / VAAPI, sans backend branché).

En marge se trouve l'art génératif : champs de flux, L-systèmes, automates cellulaires, réaction-diffusion, Mandelbrot, Voronoi, tracé progressif vectoriel et graphiques. S'y ajoute une couche d'inférence simulée déterministe pour storyboard, sous-titres et indications de couleur : les poids du modèle se lisent comme des données, l'arithmétique multiply-add est écrite à la main et aucun framework de ML n'est importé.

Les limites de chaque capacité figurent dans [Limites honnêtes](#boundaries).

<a id="quickstart"></a>
## Opérationnel en trois minutes

```bash
# 1. Récupérer le paquet source en un seul fichier et vérifier son SHA-256
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/prism-engine-v3.5.0-source.txt
curl -L -O https://github.com/Qianjinqie/prism-engine/releases/download/v3.5.0/SHA256SUMS.txt
grep 'v3.5.0-source.txt' SHA256SUMS.txt | sha256sum -c -

# 2. Extraire le script de dépaquetage intégré (Node 18+ uniquement, pas de npm install)
awk '/^UNPACK SCRIPT BEGIN$/{f=1;next} /^UNPACK SCRIPT END$/{f=0} f' \
  prism-engine-v3.5.0-source.txt > unpack.cjs
node unpack.cjs                    # restaure 875 fichiers

# 3. Compiler et lancer tous les tests
cargo test --workspace --release     # 5016 réussis / 0 échoués

# 4. N'écrire rien, regarder simplement le rendu
cargo run -p prism-app --release     # scène de démonstration intégrée
```

On obtient un workspace Cargo ordinaire (30 crates sous `src/`) ; à partir de là, tout se comporte comme un projet Rust classique. La première compilation prend quelques minutes.

> Chemin le plus court : sauter les étapes 1 et 2 et lancer simplement `cargo run -p prism-app --release` dans le dépôt complet de l'éditeur.

<a id="one-scene"></a>
## Écrire une scène

`.prism` est le langage de description de scène du moteur. Voici une prise de trois secondes, complète et directement rendable : sphère, matériau, caméra orbitale, lumière directionnelle, durée, correction et spécification de sortie, le tout dans un fichier texte.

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
    --out out/demo.mp4                                                     # film terminé en un appel
```

Une première ligne `// prism-dsl 2` active le frontend V3.0 : forme à fichier unique (ressources verrouillées par hash de contenu), `seed` et `finish` comme champs de première classe, tout paramètre pilotable dans le temps via des canaux nommés. Sans en-tête de version, ou avec `// prism-dsl 1`, la voie v2 est conservée avec une sortie identique octet pour octet. `render` compile, évalue image par image et encode directement dans un conteneur, sans images intermédiaires sur le disque. Les nœuds non pris en charge produisent une erreur `R5xxx` explicite et ne sont jamais ignorés silencieusement.

<p align="center">
  <img src="https://cdn.jsdelivr.net/gh/Qianjinqie/prism-engine@main/docs/assets/dsl-title.png" width="760" alt="Image de titre rendue depuis DSL">
  <sub>Image 10 de <code>examples/w2d_showcase.prism</code> : une sphère 3D, une couche de texte, une correction et une piste de fondu partagent une seule timeline.</sub>
</p>

<a id="rust-api"></a>
## Ou seulement l'API Rust

Si vous préférez passer le DSL, appelez directement la bibliothèque. Voici le squelette de l'image principale ; la scène complète fait 190 lignes, voir [`docs/gallery/gallery.rs`](gallery/gallery.rs).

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

// Un pixel : scène, caméra, contexte d'échantillonnage, coordonnée du pixel, résolution, paramètres
let color = render_pixel(&scene, &cam, &ctx, (640, 360), (1280, 720), &params);
```

`render_pixel` est une fonction pure : scène, caméra, contexte d'échantillonnage et coordonnée du pixel en entrée, RGB linéaire en sortie. Avec les mêmes paramètres, elle renvoie des bits identiques sur n'importe quel thread et dans n'importe quel ordre d'appel ; le rendu parallèle n'a donc besoin d'aucune synchronisation.

<a id="internals"></a>
## Quelques points à préciser

Ces points relèvent de l'infrastructure interne du moteur, hors de la prise en charge des formats.

### Pourquoi l'audio peut se brancher sur la même timeline

Les capacités audio sont listées plus haut ; voici comment elles fonctionnent :

- **Chaque fonction est une fonction pure de ses paramètres** : la même partition recalculée à toute position de recherche donne des échantillons bit à bit identiques, sans dépendance de l'historique de lecture
- **AudioReactive est cuit en une fonction pure par image** : l'image N lit une fenêtre fixe, donc sauter des images, lire à l'envers ou découper en parallèle ne change pas le résultat
- **Le mixage est une algèbre linéaire parallèle hors ligne** : somme de pistes, fondus et limitation sûre des crêtes, sans automate à états caché

> Limite : l'encodage AAC et mp3 n'est pas implémenté en interne (historique de brevets plus charge de travail) et passe par ffmpeg externe.

### Un registre de noyaux définissable

Chaque type de nœud du moteur est une solution particulière d'un triplet noyau / réseau / dual. Des tiers peuvent enregistrer statiquement de nouvelles solutions avec `registry!` sans toucher au noyau du moteur :

- Inclusion statique : la macro se développe dans la crate qui la définit ; `inventory` et les proc-macros sont interdites, pour garder le nombre de dépendances à zéro
- L'enregistrement effectue une vérification en trois questions (forme du noyau / réseau / dual) ; les réponses incomplètes sont rejetées avec une erreur en trois parties
- Les solutions officielles et personnalisées partagent un seul registre et sont indiscernables à l'exécution
- Mathématiquement, cela correspond aux six stratégies d'inversion de l'équation d'opérateur `f = g + Kf` (exacte, stochastique, locale, régularisée, itérative, spectrale). Ajouter une fonctionnalité revient à déclarer un triplet, pas à rapiécer la boucle de rendu

### GPU : trois voies, trois états

| Backend | État | Preuve |
| --- | --- | --- |
| **Vulkan** | Fonctionne réellement | Pipelines compute et ray tracing ; vérifiable sans GPU sur l'ICD logiciel lavapipe de Mesa ; la sortie de `render_scene` est bit à bit identique (différence 0) à la référence CPU ; `is_available()` est une double autovérification compute et render. S'y ajoute un path tracer wavefront en cinq étapes (`render_wavefront_frame`, avec les noyaux generate / extend / connect / shade / accumulate) : 0 différence par pixel par rapport au megakernel sur l'ICD logiciel, 47,23 dB de PSNR entre 4 et 8 rebonds. La voie de production reste inchangée ; la branche WebGPU n'a pas été échantillonnée à l'exécution |
| **Metal** | Code prêt (pas de backend Metal autonome, non activé), non vérifié sur matériel | Portage isomorphe terminé (actif historique), `is_available()` toujours false |
| **WebGPU** | Code prêt (T1/T2/T3 au vert), surface prise en charge encore limitée à Chrome et Edge ; T3 à 19/19 sur deux appareils avec le même wasm (aucun n'étant une marque Chrome ou Edge, le point de marque reste en attente) | Évaluation de faisabilité terminée (4 à 6 jours-homme de portage), voie de rendu atterrie en T03 ; 19/19 sur appareils réels dans 4 environnements de navigateur et 2 appareils |

<a id="engineering"></a>
## Choix d'ingénierie

Quelques choix qui traversent le projet :

- **Aucune dépendance de code tiers** : les dépendances d'exécution et de test sont toutes des dépendances `path` internes au dépôt, sans `build.rs`, sans édition de liens native et sans accès réseau à la compilation. Le coût : chaque format, algorithme, police et codec est écrit ici.
- **Sortie déterministe bit à bit** : IDCT en virgule fixe, séquences d'échantillonnage fixes et un hash de configuration à quatre dimensions donnent des bits identiques sur toute plateforme pour la même entrée.
- **Distribution en un seul fichier** : tout le code source est fusionné en un texte UTF-8 et restauré avec `node unpack.cjs`, afin qu'un seul fichier soit pratique à téléverser et télécharger.

Comment le déterminisme est vérifié : fermeture de signature (changer un paramètre doit changer la clé de cache), points fixes d'octets (aller-retour USD et WAV, EXR comparé octet pour octet à l'OpenEXR officiel), aller-retour d'emballage (emballer deux fois donne la même SHA-256, et déballer compare chaque fichier octet pour octet) et valeurs dorées de test (tolérance 1e-6, résidu mesuré 4,53e-7). La SHA-256 du paquet source v3.5.0 est `cb3ce4d8617ad21e0e3d74c464b025bdf3ef92ca4632573526bfc094d3ba52b0`.

<a id="architecture"></a>
## Architecture

```mermaid
flowchart LR
    IN["Entrée<br/>PNG · JPEG · EXR · RAW<br/>GIF · APNG · WAV<br/>glTF · OBJ · USDA"] --> DSL["Composer<br/>prism-dsl<br/>graphe de nœuds · canaux · timeline"]
    DSL --> RT["Évaluer<br/>raster 2D · path tracing 3D<br/>physique · particules · art génératif"]
    DSL --> AU["Audio<br/>prism-audio<br/>synthèse · arrangement · mixage"]
    RT --> FX["Post<br/>correction · bloom · débruitage · NPR"]
    FX --> OUT["Livraison<br/>PRMV · ffmpeg · séquences EXR"]
    AU --> OUT
```

Les 30 crates, groupées par responsabilité :

| Groupe | Crates |
| --- | --- |
| Noyau | `prism-core` · `prism-math` · `prism-bytes` · `prism-geometry` · `prism-noise` |
| E/S multimédia | `prism-io` · `prism-media` · `prism-mux` · `prism-audio` · `prism-texture` |
| Rendu | `prism-render` · `prism-raster` · `prism-gpu` · `prism-postfx` · `prism-vector` · `prism-particles` · `prism-mathviz` · `prism-rt` |
| Animation / génératif | `prism-anim` · `prism-genart` · `prism-aesthetic` · `prism-physics` |
| Texte / UI | `prism-text` · `prism-code` · `prism-rt` · `prism-app` |
| Avancé | `prism-ai` · `prism-dsl` · `prism-infra` · `prism-author` |
| Annexe (feature gate) | `prism-ffi-hwenc` |

Structure des répertoires après dépaquetage :

| Chemin | Contenu |
| --- | --- |
| `src/` | Code des 30 crates (nommées `crates/` dans le dépôt, réorganisées pour la distribution) |
| `Compliance/` dans le paquet | Vérification zéro dépendance, avis tiers, registre des actifs |
| `开发者指南.md` | Guide développeur : prise en main / architecture / noyau mathématique / vérifications / extension |
| `tools/` | Scripts de vérification et d'emballage |
| `examples/` | Exemples `.prism` et paquets de nœuds (lus via `include_str!` ; un fichier manquant casse la compilation) |
| `.github/workflows/` | Configuration CI |

> Les documents de conception (`docs/设计/`) ne vivent que dans le dépôt complet de l'éditeur et ne sont pas distribués ; la crate de démonstration `prism-anim-demo` n'est pas non plus dans le paquet.

<a id="build-test"></a>
## Compiler et vérifier

```bash
cargo test --workspace --release      # 5016 réussis / 0 échoués / 0 ignorés
cargo xtest                           # alias équivalent
cargo test -p prism-core --release    # test de fumée d'une seule crate

node tools/ghost_guard.mjs --check    # défense contre les écritures fantômes : G1 redéfinition / G2 sur-ensemble strict / G3 doc de premier niveau / G4 compilation
node tools/hygiene_scan.mjs           # hygiène : liste les termes internes restants et sort en 1 en cas de correspondance
node tools/compliance_check.mjs       # autovérification de conformité : doit passer 9/9
node tools/compliance_check.mjs --self-test  # contre-preuve : doit passer au rouge, prouvant que les critères discriminent
node tools/pack_source_txt.mjs --verify      # emballer et déballer en aller-retour, octet pour octet
```

- Total : 5016 réussis / 0 échoués / 0 ignorés, 262 binaires de test, tous les cœurs en mode release.
- La CI compte sept tâches : défense contre les écritures fantômes, compilation plus tous les tests, build wasm32, vérification statique WGSL, interopérabilité de flux d'octets avec l'OpenEXR officiel, contre-vérification avec hôte Node, et taille du paquet plus tendance du premier image.
- Le scan d'hygiène a encore des correspondances : la couche de documentation distribuée est propre, le reste se trouve dans les commentaires source et les fichiers propres au dépôt. Le script garde les restes visibles et nettoyables un par un.

Quatre scripts de vérification sans dépendance (Node uniquement) : défense contre les écritures fantômes avec contre-autotest, scan d'hygiène open source, autovérification de conformité (9/9 réussis plus 8/8 contre-preuves) et vérification d'aller-retour d'emballage. Une vérification a deux résultats : passer ou échouer.

<a id="boundaries"></a>
## Limites honnêtes

Ce qui suit n'est explicitement pas pris en charge aujourd'hui :

- **Compression DNG** : `Compression=1/7/8` est pris en charge (y compris 32946 Deflate), mais les modèles d'appareils réels n'ont pas été validés par échantillons. Les valeurs 6, 34892, 34712 et 52546 sont rejetées de façon structurée.
- **mp3 / AAC / FLAC** : le décodage passe par ffmpeg externe ; l'encodage n'est pas implanté en interne. Installez ffmpeg, ou restez sur WAV.
- **Rastérisation de tracés vectoriels 2D sur GPU** : activée, avec des noyaux compute Vulkan SPIR-V et WebGPU/WGSL correspondants, identique octet pour octet au scanline CPU ; sans appareil, repli sur CPU. Les primitives courbes 3D conservent leur voie existante de parcours de pile GPU et sortent de ce périmètre.
- **Metal** : code prêt, mais sans backend autonome et non activé ; `is_available()` toujours false et non vérifié sur matériel. Branchable dès qu'un matériel Apple et une tâche de backend autonome existent.
- **WebGPU** : code prêt, mais la surface prise en charge reste Chrome et Edge ; 4 environnements de navigateur / 2 appareils / 2 versions d'artefact passent chacun 19/19, l'adaptateur matériel est confirmé (`isFallbackAdapter=false`) et le palier desktop n'est pas testé.
- **Encodage matériel** : un squelette de sonde pour trois plateformes, sans implémentation.
- **Accélération GPU** : exactitude vérifiée seulement sur lavapipe ; l'accélération GPU réelle n'est ni mesurée ni chiffrée, les chiffres de lavapipe étant des pseudo-valeurs.
- **Scan d'hygiène** : les correspondances existantes dans les commentaires source sont nettoyées une par une, et le script les suit.

<a id="compliance"></a>
## Conformité et licence

Les dépendances de code tiers sont nulles, confirmé par autovérification :

- **C1 Aucun code tiers** : les dépendances d'exécution et de test sont toutes des dépendances `path` internes au dépôt ; pas de `build.rs`, pas de directives d'édition de liens natives ; `Cargo.lock` ne contient que des paquets de ce dépôt.
- **C2 Registre des actifs complet** : les cinq entrées d'actifs ont leurs champs de table principale ; les polices sont distribuées sous SIL OFL 1.1, avec le texte de licence complet à côté de la police dans `src/prism-text/font_data/LICENSE`.
- **C3 Avis tiers** : `Compliance/THIRD-PARTY-NOTICES.md` distingue explicitement les actifs de données des dépendances de code.

Apache License 2.0, voir [`LICENSE`](../LICENSE). En cas de redistribution, conservez les avis et le registre des actifs sous `Compliance/`.

<p align="center">
  <sub>L'image principale et la capture DSL sont toutes deux rendues par le moteur lui-même ; les paramètres figurent dans les légendes et dans <a href="gallery/gallery.rs"><code>docs/gallery/gallery.rs</code></a>.</sub>
</p>
