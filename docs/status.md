# Portage Rust · suivi

> Auteur : codex · 2026-12-20

## Standard NM · référence feat/mod-badges

Révision C# e38ee37b38, framework Torii 25e68d530, ressources 2a516e45b. Le prototype initial c44f0e4 comptait un seul jugement par objet. Le barème actuel reprend ScoreProcessor, OsuHitWindows, les jugements de sliders et la rotation signée de SpinnerSpinHistory. Les nouveaux scores et replays utilisent le préfixe v2. Les données v1 restent sur disque, sans conversion ni mise en concurrence des deux barèmes.

### Comparaison du score

Depuis la racine, avec le client de référence déjà compilé dans le dépôt voisin en Debug net11.0, exécuter `dotnet run --project tools/reference -- fixtures/pulse.osu fixtures/turns.osu fixtures/warmup.osu`. Le projet accepte aussi la propriété MSBuild RitsuBin. Cet outil de validation séparé utilise les DLL C# locales. L'exécutable Rust ne les charge pas.

Le comparateur C# décode les difficultés et applique les résultats imposés à OsuScoreProcessor. Le test Rust standardised_scores_match_csharp simule les entrées correspondantes et compare les scores et combos maximums à ces valeurs. Chaque cellule donne les points puis le combo.

| Difficulté | Tout réussi, bonus maximum | Premier 100 | Première note ratée | Toutes les fins de sliders ratées |
| --- | --- | --- | --- | --- |
| Pulse | 1 000 320 / 20 | 888 840 / 20 | 801 648 / 19 | 752 054 / 12 |
| Turns | 1 000 000 / 25 | 795 248 / 25 | 680 201 / 24 | 235 628 / 6 |
| Warmup | 1 000 000 / 12 | 847 932 / 12 | 727 665 / 11 | 1 000 000 / 12 |

Douze comparaisons réussies. Warmup ne contient aucun slider. Cette vérification couvre le barème sur ces séquences. Il reste à faire jouer les mêmes mouvements et appuis au client C# pour évaluer son comportement interactif.

### Exécution locale Windows

- Le test graphique Pulse injecte des entrées dans une vraie fenêtre wgpu. Pause, reprise, dix retries puis relecture après reconstruction de l'application dans le même processus. Les deux passages donnent 16 résultats à 300, trois ticks ou répétitions, une fin de slider, 20 de combo et 1 000 070 points. Le spinner réalise ici 70 points de bonus sur les 320 possibles.
- Tests ciblés sur les bornes OD5, le blocage des notes anticipées, les combos et empilements, le second bouton déjà maintenu, le relâchement à 35 et 37 ms de la fin du slider, le changement de direction du spinner et les replays à plusieurs cadences. Les fixtures de relâchement sont synthétiques.
- L'horloge suit la position soumise à rodio. L'exemple du framework a demandé un tampon de 512 échantillons, soit 10,67 ms à 48 kHz. Un essai sur 120 images donne un intervalle p99 de 15,06 ms. Aucune mesure physique clic → son ou clic → pixel.
- La présentation reprend les références Argon en primitives egui. Les captures du jeu montrent les cercles, les indicateurs d'erreur, les sliders, la traînée, le spinner et le détail du résultat. Les polices et effets de lumière restent approximatifs.

### Entrées, santé et skins

- Windows, `cargo run --release -p ritsu-framework --example input_capture` vérifie deux activations du thread Raw Input, sa position initiale et le rétablissement des enregistrements winit à chaque pause. Les tests simulent un blocage de 120 ms et comparent trois frappes de 7 ms traitées ensemble ou séparément. Les six transitions, les jugements, la vie et le score concordent. Les positions sont échantillonnées à la réception.
- Les taux de perte de vie par milliseconde correspondent à OsuHealthProcessor sur Pulse (0,000030517578125), Turns (0,0000457763671875) et Warmup (0,000034332275390625). Le test graphique sans appuis sur Pulse échoue après neuf notes manquées.
- Un dossier de skin legacy externe a été testé en fenêtre sur Pulse, avec relecture à score identique. Un test séparé charge une archive .osk synthétique avec un sous-dossier. La variable RITSU_TEST_SKIN permet de tester un dossier local contenant curseur, cercle et sons. Aucun skin externe n’est fourni.

### Liaison avec osu!lazer

- Sur le dossier Windows de test, 359 difficultés standard visibles indexées et 359 décodées par le moteur. 357 fonds référencés et accessibles. La lecture audio et l’affichage en jeu ont été vérifiés sur une difficulté avec un skin externe. Les autres morceaux n’ont pas tous été joués.
- Le test de liaison vérifie le rafraîchissement, le redémarrage avec la liaison et le retour à la bibliothèque locale. Empreinte de client.realm identique avant et après. Le lecteur fourni utilise Realm .NET 20.1.0, schéma dynamique et accès en lecture seule. La compatibilité avec tous les schémas reste à vérifier.
- Tests de liste virtualisée sur 20 000 difficultés synthétiques, recherche après remplacement à taille égale, lecture de fonds sans extension, contrôle des chemins, échec de liaison et conservation des scores locaux entre dossier extrait et magasin de fichiers.

### Phase 1 · comparaison sur entrées communes

- Le script tools/compare.ps1 compare les événements de la trace Rust à une seconde évaluation par tools/reference/Compare.cs. Les résultats Rust ne sont consultés qu’après la construction des jugements de référence. Les horodatages sont comparés à 0,01 ms près, la vie à 0,0001 près, le score et le combo final à l’unité. Le code de sortie signale aussi les événements manquants.
- Sur Pulse, Turns et Warmup, les cas clean, late, miss et break couvrent 228 jugements. Une première exécution a révélé un bonus de vie attribué à tort à la dernière note. Corrections validées sur ces douze cas. Sur trois difficultés denses de la bibliothèque liée, 8 648 jugements sur traces générées clean concordent après rétablissement de l’arrondi float de LegacyRulesetExtensions sur les vitesses héritées. Les entrées générées peuvent manquer des objets superposés.
- L’adaptateur reproduit le routage en dehors du client interactif. Les blocages de notes, les appuis simultanés, les spinners et les pauses complexes nécessitent une comparaison supplémentaire avec une session C# réelle. Une divergence peut venir de l’adaptateur. Les bonus du spinner sont contrôlés par leur effet cumulé sur le score.
- Avec le jeu au premier plan, le test live a constaté 150 ms de progression pendant 150 ms d’arrêt forcé du rendu. Un essai framework à 120 FPS sans synchronisation verticale a donné un intervalle p99 de 9,23 ms sur 120 images. Aucune mesure physique du délai entre l’entrée et la sortie audio ou vidéo.
- La fenêtre de réglages est accessible en sélection et en pause. Le stylet via curseur OS reste à vérifier sur matériel. La fin de slider peut être validée 36 ms en avance, le son attend maintenant la fin réelle.

## Phase 2 · 2026-12-22

Le framework décrit la scène avec Drawable, Container, Sprite et SpriteText, ancres, dimensions relatives, animations et cache de textures. Le premier adaptateur utilise encore egui sur wgpu. L’en-tête de sélection, les informations de difficulté, le record et les statistiques utilisent cette couche. Le fond de sélection est décodé en tâche de fond avec une seule texture conservée. Les listes, la saisie, les options et le dessin du terrain utilisent encore egui directement.

Les touches se configurent au clic. Ctrl + F11 bascule le graphe en session. Les mesures CPU et Raw Input sont décrites dans le README. Le test live introduit volontairement un blocage de 150 ms.

Le dessin legacy tient mieux compte des dimensions des textures, du rayon et du bord des sliders, du grossissement du curseur et de la traînée. Les effets additifs, certaines animations de la balle et du cercle de suivi, les éléments absents et les réglages de l’atelier peuvent encore différer du C#.

## Clavier et cadence · 2026-12-22

Le profil accepte toujours les anciennes lettres et écrit désormais des codes de touches. La capture utilise les messages de la fenêtre active pendant la réaffectation. Le jeu Windows normalise les codes Raw Input. Certaines touches système peuvent être interceptées. Le plein écran s’applique après création de la fenêtre, pour éviter une surface de 1 280 × 800 malgré un état plein écran positif.

Le test --bench sur RAISE MY SWORD [RAISE MY HOPE] avec WhiteCat en 1 920 × 1 080 a reproduit la chute à environ 350 FPS. Passer la file de présentation de une à deux images n’a pas résolu le problème. Retour à une image. Le client évite désormais de remplir deux fois l’écran derrière un fond opaque, ignore sa texture à 100 % d’assombrissement et précalcule les variantes du skin.

Sur un essai après ces changements, 909–935 FPS puis 415–440 FPS. Le passage coïncide avec une baisse de fréquence mémoire de 6 001 à 810 MHz et une occupation GPU passant de 31–34 % à 96–100 %. Le pilote NVIDIA signalait une limitation thermique pendant les deux phases. Ces mesures locales ne garantissent pas la cadence sur une autre machine ou en jeu manuel. Aucune modification du pilote.

## Profileur local · 2026-12-22

Settings → Debug propose les captures de 30 s, continues ou limitées aux pics. Un rapport HTML autonome et un résumé JSON sont générés en Rust. Les formules des percentiles et des 1 % et 0,1 % low suivent le client C#. Les intervalles mesurés sont ceux de la boucle Rust entre préparations, les pics ne sont donc pas des durées du thread Draw C#. Les métriques GC et allocations managées ne s’appliquent pas. Le format Rust est indépendant du script Python C#.

La chronologie distingue une chute de cadence et un pic isolé. Elle suit notamment la mémoire résidente du processus sous Windows, le nombre et la taille estimée des textures egui, les créations de textures du client, les échantillons audio et, sur option, la température, la charge, les fréquences, la VRAM utilisée et la limitation thermique du GPU NVIDIA 0. Une corrélation seule ne permet pas de conclure à une fuite ou à une cause thermique.

## Limiteur et captures · 2026-12-22

En partie, le mode de précision à 1 000 FPS augmente la durée maximale d’attente active de 300 à 600 µs. Il est facultatif. Un essai isolé avec les durées de travail estimées à partir de la capture a donné 934–939 FPS avec la marge initiale et environ 993 avec la marge étendue. Un test en jeu reste nécessaire pour évaluer la régularité, la consommation et la température.

Les nouvelles captures classent l’image de démarrage d’une partie en Loading. Les anciennes captures incluaient le chargement dans Gameplay, ce qui déformait le maximum et les 1 % low. L’ouverture des profils passe un chemin absolu avec séparateurs Windows à l’Explorateur.

## Prochaines vérifications

1. Enregistrer et comparer les traces d'entrées des deux clients sur des maps denses avec sliders courts et objets simultanés. Mesurer la latence physique à différentes cadences de rendu. Le repli egui reste horodaté à l’image.
2. Comparer la vie sur des maps avec objets superposés et spinners. Compléter les boucles audio des sliders, les options de skin manquantes et les storyboards. L'empilement reproduit la variante moderne à partir du format v6.
3. Vérifier tablette, décalages par périphérique, grandes bibliothèques et replays inter-clients séparément. Nathan garde la validation du rendu et de la compatibilité externe.

## Mesures GPU et panneau de réglages du 22 décembre 2026

Le paquet Windows inclut les mentions et la licence Apache de la copie instrumentée de egui-wgpu 0.31.1 (vendor/egui-wgpu). Les compteurs couvrent les maillages egui. Les horodatages couvrent la passe de rendu, hors présentation et transferts. Le relevé nvidia-smi facultatif ajoute état, puissance, limites et motifs de ralentissement. Le pilote du portable fournit la limite effective et laisse la limite nominale indisponible.

La navigation reprend la maquette de décembre et conserve egui. Les options non portées sont inactives. Les deux styles de spinner sont séparés, avec rotation et compteur de vitesse approximatif. Le tracé des sliders sépare bord et corps et suit les options de progression. Contrôler encore les virages serrés et intersections, les animations, les skins incomplets et les différences avec le client C#.

## Phase 3 · Lot initial du 22 décembre 2026

Les sprites de skin, le fond de map, les cercles, les anneaux, la traînée, les disques et le corps des sliders utilisent les sommets et les indices du framework. Les quadrilatères adjacents de même texture sont regroupés sans trier les objets translucides. Le backend wgpu possède un pipeline WGSL et des buffers réutilisés par emplacement de soumission. Les directions des anneaux sont précalculées. Les sliders sont encore reconstruits sur CPU. Les textures et la passe de présentation restent partagées avec egui. Le texte, les menus et certains tracés et éléments du HUD utilisent son moteur.

Le contrat dans crates/framework/src/render.rs décrit des pixels logiques, UV, couleurs prémultipliées, indices absolus, lots ordonnés et rectangle de découpe. render::set_renderer accepte un autre consommateur de ces commandes. Le test avec enregistreur vérifie le changement de cible hors GPU. Un futur hôte Direct3D 11 devra encore créer le périphérique et la swapchain, fournir les textures par identifiant, compiler ses shaders et composer le reste de l’interface. Aucun pilote Direct3D 11 natif n’est livré.

Sous Windows la préférence de backend est persistée et prise en compte au démarrage. La capture indique le backend effectif. Pour tester dans un profil temporaire, exécuter ritsu-desktop.exe --self-test-live puis --self-test-live --dx12 séparément en conservant le premier plan. Vérifier la ligne Renderer et le nombre de lots natifs. Le compteur de lots sert à confirmer le chemin de dessin. Ce test court plafonné à 120 FPS ne compare pas les performances.

## Phase 3.1 · 22 décembre 2026

Le comparateur Windows lance Vulkan et DirectX 12 dans des processus successifs. Les entrées générées ou enregistrées suivent la même chronologie. Chaque passage contrôle la trace, les jugements imbriqués, le score, le combo et la consommation des événements. Les rapports locaux indiquent les moyennes, les percentiles, les intervalles par seconde et les relevés NVIDIA facultatifs. Continuous ventile les lots natifs par couche. Les limites de mesure sont dans [rendering.md](rendering.md).

Sur ce PC, validation de la séquence à quatre passages sur Pulse puis de deux passages sur Black Rover [Extreme] avec WhiteCat 2.1 new-lite. Les deux API ont produit le même score sur chaque série. La fréquence mémoire a changé en cours d’essai et le pilote a rapporté des limites thermiques. Ces essais précèdent les derniers ajustements visuels du HUD. Ils ne permettent aucun classement général des API ni de comparaison directe des watts avec Torii.

Le HUD legacy dispose d’une disposition distincte d’Argon. Les arrière-plans de vie utilisent la surface complète, les chiffres reprennent les sprites disponibles et le joueur peut afficher la jauge par-dessus le décor. La couleur de combo de la map est configurable. Le tracé d’un slider traite ses intersections comme une seule surface. Des tests couvrent les aller-retours, les croisements, la transparence et les mises à jour partielles.

La référence locale est une partie complète de Black Rover en C# sous Autoplay et une capture Rust à 30 images/s avec le même skin. Le harnais C# utilise un profil isolé. Le lecteur hors ligne permet l’inspection des deux vidéos. Les animations, la trajectoire de visée, les panneaux de replay et certaines couleurs restent à rapprocher. Le contrôle visuel est distinct du comparateur de jugements.

### Phase 3.2 et première édition Legacy · 22 décembre 2026

Le jeu, le replay et l’atelier emploient le même dessin. Deux vues peuvent afficher des instants distincts d’une difficulté sans lire d’audio ni écrire de score. La disposition pilote vie, score, précision, progression, combo, rang, touches et timing. Les ensembles et les pièces de HUD C# connus sont lus sur demande. Les zones v1 absentes héritent du skin et les calques volontairement vides restent vides.

Sur Black Rover [Extreme] et WhiteCat 2.1 new-lite, les contrôles GPU en fenêtre ont utilisé une trace générée. Après retour en arrière, les deux vues à 450 × 253 ont les mêmes statistiques, vie et entrée. Dans chaque passage, Vulkan puis DirectX 12, 4 978 pixels diffèrent entre les deux emplacements d’écran, avec un écart maximal de 3 sur 255 par canal. Le contrôle hors GPU de la barre à 40 % vérifie l’ordre et la géométrie à 1024 × 768, 1280 × 720, 1920 × 1080 et 3440 × 1440 sur une origine décalée.

Le test de déplacement du décor vérifie une seule annulation par glisser. Pour WhiteCat, deux groupes sont reconnus. Le losange est translaté de −125 et +8 unités, puis le test rouvre la recette et une nouvelle archive, compare les pixels SD et HD et vérifie l’empreinte de la source. Une entrée inconnue est conservée à l’export. La jauge de progression du HUD Legacy par défaut peut suivre ce déplacement dans le profil Rust. La copie Legacy ne contient pas cette relation. Le harnais C# local a importé la copie dans un profil isolé, contrôlé sa sélection et capturé Pulse jusqu’aux résultats (437 images). La parité visuelle et les autres clients restent à vérifier.

Le lecteur C# couvre les remplacements d’images et de sons, certaines couleurs fixes et options de visibilité. En 3.2, le rendu simplifiait les rotations, les miroirs et les échelles indépendantes. Il reste à porter les dégradés, des familles complètes, le repli par image des pièces partielles et les animations de rang. Les touches affichent l’état instantané. En 3.2, le catalogue des skins Realm, la séparation manuelle et l’édition générale des calques restaient à faire. Les ateliers utilisent encore egui. Aucun gain de FPS n’est déduit de ces contrôles.

### Phase 3.3 · Éditeur de HUD · 23 décembre 2026

L’atelier reprend les catégories, l’aperçu central, les calques, l’inspecteur et les actions de pied de page de Ritsu C#. Le HUD accepte les transformations, les groupes, les guides d’alignement et le changement d’ordre. Le profil conserve les réglages par skin. Un test simule un glisser, l’annulation, le rétablissement, le regroupement et la réouverture des propriétés. Un autre vérifie la séparation des cinq éléments de gauche de WhiteCat, le regroupement et la copie SD/HD sans modifier la source. Le losange reste entier car ses variantes ne contiennent pas le même nombre de parties.

Le test sur Black Rover [Extreme] avec WhiteCat et Argon produit 15 captures par API. Sur la RTX 3060 Laptop en fenêtre, Vulkan et DirectX 12 redonnent les mêmes pixels après reconstruction de la même vue. Entre les vues synchronisées à 462 × 260, 11 pixels dépassent 4 niveaux par canal, maximum 11 sur 255. Les différences les plus marquées se trouvent sur l’indicateur de timing. Aucun résultat de performance ne se déduit de ces contrôles.

Les contrôles utilisent encore egui. Le sélecteur affiche les composants présents dans la disposition. Les nouveaux groupes et transformations du HUD restent dans Ritsu. La copie .osk intègre les déplacements du décor. Les autres catégories du Skin Workshop et l’Interface Workshop complet restent à porter. La parité visuelle avec le client C# reste à mesurer.

### Cadence, halos et tracés partagés · 23 décembre 2026

Le limiteur reprend le principe de compensation du temps de sommeil de Ritsu C# et borne le rattrapage. Un test déterministe injecte 75 µs de retard pendant 10 000 intervalles de 1 ms. Les retards ne s’accumulent plus dans ce cas. Le mode silencieux `--pacing-worker` ajoute au replay les mesures de temps passé dans et hors du limiteur.

Sur Turns et WhiteCat 2.1 old-blue en Vulkan fenêtré 1280 × 800, la cible de 240 a donné 236,6 FPS avant puis 240,0 après. Sous cible 1 000, un premier passage standard a donné 962 puis 993. D’autres passages ont varié fortement, dont un à 632 FPS avec une baisse prolongée. Avec le détail d’attente actif, un passage standard a donné 964 FPS (p99 de 1,97 ms) et un passage précis 997 (p99 de 1,22 ms). Ces essais courts à charge et température variables ne garantissent pas la cadence. La cause des fortes baisses reste à isoler. Ces relevés précèdent le partage des points de sliders.

La préparation des textures de skins applique désormais la prémultiplication dans l’espace de mélange des surfaces testées. La vérification couvre les 256 valeurs d’alpha sur quatre fonds. Une comparaison visuelle de deux enregistrements du même replay montre des halos plus discrets. La parité exacte avec les captures C# reste à mesurer.

### Phase 3.3.1 · Mesure avant et après le 23 décembre 2026

Les caches et leurs conditions d’invalidation sont décrits dans [le guide du rendu](rendering.md#phase-331--réutiliser-le-travail-entre-images). Les deux maxima du score sont préparés par difficulté chargée. Le bouton Retry recharge encore la difficulté. Le suivi du premier plan et les mesures NVIDIA du comparateur sont facultatifs.

Comparaison Windows release de `8b43f6b` et du paquet 3.3.1. Vulkan sur GeForce RTX 3060 Laptop, WhiteCat 2.1 old-blue, First Light / Turns, replay `2d8408d4c5c98390`, 1 810 entrées, 1 000 000 points, combo 25. Chaque mode utilise quatre passages avant, après, après, avant. Préchauffage de 2 s puis environ 13,65 s sans audio. Moyennes des deux passages par version, en conservant les chutes.

| Mode | FPS avant → après | p99 en ms | Préparation CPU en µs | Géométrie en octets/image | GPU entier en W |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 000 précis, 1280 × 800 | 996,0 → 995,2 | 1,23 → 1,29 | 120,0 → 113,0 | 9 975 → 919 | 38,7 → 38,6 |
| 1 000 standard, 1280 × 800 | 987,2 → 803,4 | 1,51 → 6,43 | 130,7 → 119,1 | 9 975 → 899 | 38,7 → 38,8 |
| Illimité, plein écran 1920 × 1080 | 2 037,1 → 1 853,2 | 1,48 → 2,51 | 104,6 → 88,2 | 9 926 → 429 | 42,4 → 41,9 |
| 1 000 standard, contrôle du focus séparé | 997,2 → 981,6 | 1,43 → 1,58 | 120,6 → 118,6 | 9 974 → 916 | 39,0 → 39,1 |

En standard, le passage 07 descend à 92–94 FPS après 9 s. La quasi-totalité des 10,7 à 10,9 ms par image est passée hors du limiteur. Aucun signal thermique dans cette série. Dans la répétition séparée avec contrôle du premier plan, le passage 03 perd le focus lors de 5 relevés sur 27. Le focus de la première série est inconnu.

En illimité, les 108 relevés ont le signal de limitation thermique logicielle actif. La mémoire descend à 810 MHz sur 13 des 54 relevés après et aucun des 54 avant. Chacune des cinq tranches sous 800 FPS après inclut un tel relevé. Un essai exploratoire antérieur avait aussi rencontré cet état sur l’ancien exécutable. Le temps médian de l’image passe de 0,394 à 0,360 ms mais les images longues pénalisent la moyenne. Ce test montre moins de transferts et une préparation CPU plus rapide. Il ne démontre ni hausse globale des FPS ni baisse reproductible de la consommation. Les octets de textures restent hors mesure. Confirmer sur une map longue, au premier plan et à état thermique comparable, en isolant chaque cache.

Les vérifications couvrent fmt, Clippy strict, 140 tests unitaires hors test pilote, un doctest, test pilote lancé séparément et 12 scénarios du comparateur C# sans divergence. Les MP4 de 411 images issus du même replay ont le même SHA-256. Sur les 15 captures Vulkan du Workshop, les seules différences se situent dans le rectangle du bouton Reset et de son survol, hors des aperçus. Les captures n’établissent pas la parité visuelle avec le client C#.

### Phase 3.3.2 · Chargement et replay long

Le client prépare la difficulté sélectionnée en arrière-plan, partage les médias lors des retries et recrée la simulation. La mise en ligne des textures du skin est progressive. Les objets terminés sortent du parcours actif. Une introduction visuelle couvre les premières notes proches du début de la piste. Voir [rendu et mesures](rendering.md) pour les limites, les variables de contrôle et les marqueurs Continuous.

Sur la démo Pulse, la médiane de dix appels de retry à chaud dans le test local passe de 2,49 à 0,81 ms (−67,5 %). Cette durée couvre la préparation dans le test. La latence entre le clic et le premier son reste à mesurer en jeu.

Le 23 décembre 2026, quatre passages en ordre avant, après, après, avant ont rejoué les mêmes 34 533 entrées sur 215 objets en 67,5 s. Score 617 581 et combo maximal 233 dans les quatre cas. Vulkan en fenêtre 1 280 × 800, RTX 3060 Laptop, même skin, limite précise de 1 000 FPS. Les valeurs sont les moyennes des deux passages par version.

| Mesure | 3.3.1 | 3.3.2 |
| --- | ---: | ---: |
| FPS | 997,38 | 996,25 |
| Temps médian par image en ms | 1,000 | 1,000 |
| 99e percentile en ms | 1,123 | 1,176 |
| 1 % low en FPS | 717 | 700 |
| Préparation CPU en µs | 108,7 | 109,5 |
| Passe GPU échantillonnée en µs | 57,3 | 57,2 |
| Puissance GPU en W | 40,26 | 40,52 |

Le focus a varié pendant les deux premiers passages et le signal de limitation thermique a changé au fil des essais. Sur les 24 secondes communes où tous les relevés confirment le premier plan, la moyenne passe de 995,66 à 998,18 FPS. Aucun gain global de cadence ou de puissance démontré. Le benchmark silencieux isole le rendu du chargement audio. La nouvelle instrumentation relève environ 43 ko par image de mises à jour de textures contre 1,6 ko de géométrie. Les pics de transferts ne suffisent pas à expliquer les images lentes.

Les vérifications couvrent fmt, Clippy strict, 155 tests unitaires, un doctest, le test pilote lancé séparément et 12 comparaisons C#/Rust sans divergence. Le paquet Windows a ouvert en lecture seule 359 difficultés lazer dans un profil de test. Actualisation, redémarrage et déconnexion vérifiés.

### Phase 3.4 · Accueil, barre supérieure et Skin Workshop

L’accueil reprend le logo et le fond animé Silk du client C# de Ritsu. Il donne accès à la sélection musicale, aux paramètres et à l’atelier. L’éditeur de beatmaps est désactivé. La barre commune à l’accueil, à la sélection et à l’atelier affiche l’heure, le temps de session et la piste sélectionnée. Le profil reste local. La cloche affiche un état vide.

Le client partage le dessin des onglets, des titres, des lignes de fichiers, des vignettes, du sélecteur et des modules du pied de page. Les contrôles utilisent encore egui. L’atelier propose sept catégories, une bibliothèque de composants avec filtrage, la copie par calque, l’import PNG et une grille de quinze sons. Voir [le mode d’emploi](../README.md#skin-workshop-et-bibliothèque). Le fichier du profil conserve les copies avec chaque skin. Les transformations du décor restent enregistrées si une copie de scorebar-bg les masque.

**Limites observées.** La bibliothèque Gameplay sélectionne les objets présents dans la disposition. Les variantes graphiques de la barre de vie et des chiffres sont dans Elements. Les vues agrandies bougent au survol et utilisent des composites, sans reproduire toutes les animations ou les réglages de couleurs et dégradés du client C#. L’export .osk reste limité aux déplacements du décor. Les listes et médias des skins lazer n’ont pas été ajoutés au lecteur de beatmaps. Aucune parité interclients revendiquée.

**Vérifications.** Tests du trajet depuis l’accueil, d’une copie depuis une vignette, du changement de skin avec brouillon, de la réouverture après retrait du donneur, des fenêtres étroites et de la liaison des touches. Captures du menu et de l’atelier à 1 280 × 720 et 800 × 600, en profil temporaire. Sur Pulse et WhiteCat, les deux aperçus synchronisés ont les mêmes jugements et la reconstruction à la même position est identique. Ce test contrôle la cohérence interne de Rust. Les repères C# ont été comparés visuellement. Les captures restent locales.

### Phase 3.4.1 · Sous-menus et sélection musicale

Les sous-menus Play et Workshop, la sélection musicale et la recherche locale sont disponibles. Voir [les commandes](../README.md#sélection-musicale). Le carrousel dessine les lignes visibles et regroupe les difficultés par identifiant de set Realm quand il est disponible. Le regroupement de secours par artiste, titre et mapper peut réunir des sets distincts. Les cartes utilisent des dégradés. Les badges LOCAL et LAZER ont été retirés en 3.4.2. Les statuts de set et de difficulté proviennent de la bibliothèque liée en lecture seule. La présentation locale suit Ritsu C# sans les exclusions PP par profil. Le client ne contacte aucun catalogue pour actualiser ces données et ne peut pas attribuer une valeur enregistrée à un serveur précis. Les classements en ligne, les conversions, les collections nommées et l’Interface Workshop restent indisponibles.

Les étoiles sont des estimations locales de rosu-pp 4.0.1. Le calcul asynchrone priorise la sélection et garde un cache en mémoire par contenu et mods. L’index actualise les tris par lots. La préécoute utilise le cache audio du chargement, limité à 320 Mio par sélection. Elle part de PreviewTime ou de 40 % de la piste. La lecture a été testée en mémoire. Les écrans utilisent encore egui.

Contrôle sous Vulkan, profil temporaire et dossier lazer en lecture seule. La sélection retrouve Jump Pack 3, A Match Into Water, avec le fond de la référence et 196 BPM. Rust estime 6,77 étoiles contre 6,90 sur la capture C#. Le fichier local comporte 487 cercles, 227 sliders et un spinner. La bibliothèque de test renvoie 359 difficultés standard. La référence affiche 486 résultats. L’équivalence des catalogues et des calculs de difficulté reste à vérifier.

### Phase 3.4.2 · Du lancement à l’échec

Les réglages rapides utilisent les mêmes préférences que le panneau général, avec un offset local à la difficulté. Le délai de départ de 1,8 s et le fondu de 240 ms précèdent le départ de l’horloge de jeu. Le chargement asynchrone continue pendant les réglages. Les contrôles sans moteur de lecture vidéo, storyboard ou skin intégré restent indisponibles. La lecture des replays suit encore le chemin précédent.

La pause et l’échec affichent le nombre de relances, la progression et la précision. La transition d’échec de 2,5 s arrête les jugements, transforme le terrain et ralentit la piste. La transformation est commune aux objets. La dispersion individuelle et les filtres audio du C# restent à reproduire. Le test `--self-test-launch <dossier-lazer> <nouveau-dossier> [skin]` utilise un profil temporaire, une souris simulée et un échec provoqué. Le test `--self-test-fail` couvre la perte de vie et le maintien du dernier score.

Les boutons inclinés et les dégradés de difficulté utilisent un lissage adapté à la densité de pixels. Les anneaux tiennent compte de la taille physique à l’écran. Le chargement conserve onze niveaux de fond dont dix floutés, préparés hors du rendu. L’interface de sélection et les menus ont des transitions de navigation. La parité image par image avec le C# et le coût GPU à cadence élevée restent à mesurer.

### Phase 3.4.3 · Replays locaux et résultats

[Commandes de lecture](../README.md#revoir-une-partie). L’écran de lancement est partagé. Les contrôles reprennent les intervalles et les raccourcis de ReplayPlayer, avec une barre basse et un volet de réglages à droite. Les résultats présentent le score, les jugements, le combo, la précision et la distribution des écarts de frappe de la partie. Les sauts reconstruisent le suivi des objets, la vie et le score sans rejouer les sons passés. La vitesse modifie la hauteur du son. La latence physique de sortie reste estimée.

Le test `--self-test-replay <dossier-lazer> <nouveau-dossier> <skin-ou-tiret> <fichier-map-lazer> <replay-v2.json>` copie le replay dans un profil temporaire, utilise les médias liés en lecture seule et vérifie le score après des sauts et changements de vitesse. Vérifier la parité visuelle et sonore avec le C# séparément. La lecture des replays externes et des échecs reste à développer.

### Paramètres superposés · avant la phase 3.5

Le panneau reste au-dessus de l’écran actif et conserve la sélection. La recherche, la navigation et les réglages disponibles sont décrits dans [le guide](../README.md#régler-le-jeu). Les contrôles grisés et les différences avec le C# sont suivis dans [la carte des paramètres](settings-parity.md). Le changement de profil local utilise un identifiant indépendant du nom. Les fonctions de serveur et les migrations automatiques restent désactivées.

Test GPU avec `--self-test-select <dossier-lazer> <nouveau-dossier> --settings`. Un profil temporaire ouvre la sélection, parcourt dix catégories et revient à la même difficulté. Les tests de rendu seuls ne valident pas le confinement réel de la souris, la mise à l’échelle sur plusieurs moniteurs ou la fidélité des effets sonores.

### Phase 3.4.5 · Paramètres locaux

[Guide des réglages](../README.md) et [écarts avec le client C#](settings-parity.md). Le profil conserve les commandes, la sortie et le tampon audio, la configuration Windows Ink et la géométrie du terrain. Les réglages du terrain utilisent le même repère pour le dessin, les entrées natives et la lecture. Le stylet reste à valider sur matériel.

### Phase 3.5 · Modèles de sélection et Interface Workshop

Un état de sélection commun alimente les deux dispositions. Les copies versionnées restent dans settings.json du profil. Les positions des neuf composants servent au rendu et à la miniature. Voir [le guide](../README.md) et les tests de bascule dans song_select/tests.rs. Le cache de sélection est lié au skin. La liste lit son image de panneau. Le résolveur expose les autres ressources (statuts, boutons, décors) pour les présentations à venir. Aucun pack Classic intégré. La validation automatique vérifie l’état de préécoute, sans écoute physique.

### Phase 3.5-A · Présentation Lazer de la sélection

Le module `client/src/presentation/lazer.rs` dessine les panneaux, le bloc titre, les onglets, le fondu du fond et le bas de l’écran du modèle Lazer. Les emplacements, les zones de clic, les raccourcis et le dessin de Stable sont inchangés. Rendu validé par Nathan sur captures le 23 décembre 2026, en 1280 × 720, 1920 × 1080, 1920 × 820 et 1024 × 768. Seul le set sélectionné affiche sa jaquette. Les sons de sélection, la pulsation au rythme, la police de référence et les caractères japonais restent à raccorder. Le ressenti, le son, les raccourcis remappés, le changement d’échelle en direct et les performances n’ont pas été contrôlés.

### Suite proposée

1. Rejouer les mêmes positions de curseur et états de touches dans les deux clients. Comparer les captures aux mêmes instants sur plusieurs skins, avec des seuils séparés par élément.
2. Distinguer les mises à jour de textures des sliders, du HUD et des polices. Comparer les API à cadence plafonnée et à état thermique stable.
3. Affiner les présentations Lazer et Stable, raccorder les autres composants aux ressources du skin et comparer les transitions et les sons au C#. Les écrans de lancement et de résultats gardent leur présentation actuelle.
