# Rendu 2D et intégration future de Direct3D 11

> Auteur : codex · 2026-12-22

## Chemin livré

Le jeu utilise le même Painter pour la skin et les objets de jeu. Le pont accumule les triangles dans un Frame puis soumet ce flux à chaque changement de découpe ou passage à une primitive egui. Une image peut donc contenir plusieurs Frame. Le backend actif par défaut est WgpuLayer. Il enregistre un callback dans la couche courante, au même emplacement que la géométrie dans l’ordre de dessin.

Le backend wgpu prépare un emplacement de buffers par callback. Le compteur de frame de l’hôte permet de les réutiliser seulement après la préparation de tous les callbacks de la frame précédente. La passe partage la cible, la découpe et les textures avec egui. Le pipeline du jeu est défini dans crates/framework/src/render/wgpu.rs et mesh.wgsl. Le profileur comptabilise chaque draw réellement émis.

## Contrat commun

| Donnée | Interprétation |
|---|---|
| Vertex.pos | Pixels logiques, origine en haut à gauche, Y vers le bas |
| Vertex.uv | Coordonnées de texture normalisées |
| Vertex.color | Quatre octets RGBA prémultipliés en espace gamma |
| Frame.indices | Indices u32 absolus dans le tableau de sommets de cette soumission |
| Batch.indices | Plage d’indices à fin exclusive, multiples de trois |
| Frame.clip | Limites gauche, haut, droite, bas en pixels logiques |
| TextureId::White | Source blanche pour géométrie sans image |
| TextureId::Managed et User | Identifiants opaques à résoudre dans le registre de l’hôte |

Les lots contigus de même texture fusionnent. Le tri global par texture est exclu pour conserver les transparences. Un Renderer reçoit la propriété du flux et peut le conserver jusqu’au passage GPU. Le test same_draws_can_target_a_non_wgpu_host injecte un enregistreur via set_renderer, sans périphérique GPU.

## Portage Direct3D 11 restant

1. Créer un hôte Windows sélectionné au démarrage avant la création de surface. Il sera propriétaire du périphérique D3D11, du contexte immédiat, de la swapchain DXGI et du redimensionnement. Une seule API doit présenter la fenêtre.
2. Détacher la gestion des textures du backend egui-wgpu. Alimenter un registre D3D11 avec les créations, mises à jour partielles et libérations, y compris les atlas de texte. Une libération doit attendre la dernière commande qui référence la texture.
3. Implémenter Renderer avec une file ordonnée. Convertir la découpe en pixels physiques en tenant compte du DPI et la borner à la surface. Ajouter le shader HLSL, le mélange prémultiplié, les buffers d’indices et de sommets dynamiques et les vues de textures.
4. Composer les éléments egui restants dans le même ordre, soit en adaptant leurs maillages au flux commun, soit après migration de ces éléments. Enregistrer seulement les lots Ritsu et continuer à présenter egui via wgpu ne suffit pas pour obtenir un hôte D3D11.
5. Intégrer les compteurs de dessins et de triangles, puis les requêtes temporelles D3D11 avec détection des intervalles invalides. Garder les mesures absentes si indisponibles.
6. Valider le même replay en modes fenêtré et plein écran avec plusieurs DPI, une skin HD, une transparence, un changement de taille et une perte de focus. Comparer les images, les scores et les percentiles à cadence égale avant de rendre le choix disponible.

DirectX 12 reste une préférence à l’intérieur de wgpu. L’ajout de Direct3D 11 demandera un choix d’hôte distinct.

## Phase 3.1 · Composition et mesures

Les pistes fixes et fractionnelles de `ritsu_framework::ui` répartissent une région en lignes et colonnes. Les marges utilisent des multiples de quatre points. Les panneaux, les textes et la palette sont communs au HUD et aux futures vues. Le HUD compose score, précision, vie, combo, jugements, progression et indicateurs de timing. Le client conserve la composition egui pour les panneaux et le texte. Les chiffres du skin passent par le moteur de sprites quand ils sont disponibles.

Pour les sliders, la distance minimale à la ligne centrale donne une seule couverture par pixel, y compris aux croisements. Le corps legacy utilise 70 % d’opacité et Argon 98 %, avant le fondu de l’objet. Les couleurs RGB du skin pilotent le corps et la bordure. Le client réutilise la texture tant que le tracé est stable et recalcule sur CPU le rectangle modifié pendant le mouvement. Les textures sont plafonnées à 1 536 pixels de côté. Les longues courbes animées restent à profiler.

Les commandes publiques conservent leurs indices u32. Le backend regroupe sommets et indices dans un transfert et compacte les indices sur 16 bits quand ils tiennent. Les mesures par couche couvrent les lots soumis par le moteur, hors images de textures et primitives egui. Activer la capture peut séparer des lots aux frontières de couches. Le chronométrage GPU échantillonne la passe globale.

Le benchmark exécute un processus par passage et compare la trace produite à une simulation indépendante de la cadence. Même version du binaire, même carte graphique déclarée, même taille, même skin déclaré et mêmes entrées sont nécessaires. La charge du bureau, le mode de présentation choisi par le pilote, les limites de puissance et l’état thermique peuvent varier. Le rapport ne mesure ni le délai entrée-écran ni la consommation du processus seul.

## Phase 3.2 · Rendu commun et premier atelier

Le client transforme la vue en `GameplaySnapshot`. Le calcul de jeu reste côté core et desktop. Un instantané emprunte les objets visibles, les jugements, le temps et les statistiques. L’hôte contrôle la souris et les effets externes. Le jeu et les deux aperçus utilisent `Gameplay::draw_view`. Les textures du skin, des pièces et du fond sont préparées une fois par ensemble et contexte egui. Chaque `GameplayState` possède ses animations, sa traînée, ses points de suivi et ses textures de sliders. `slider_metrics()` indique les créations, mises à jour, pixels recalculés, réutilisations et textures actives pour cette vue.

Le module `desktop::workshop` avance les événements datés du replay et reconstruit les instantanés intermédiaires à 120 Hz au retour en arrière ou après changement de rectangle. Seule la dernière image est dessinée. L’aperçu utilise la même sélection de ressources et de disposition que le jeu. Une retouche du décor remplace sa texture dans le brouillon. Une sauvegarde reconstruit les ressources du joueur, publie le JSON par remplacement atomique et active ces ressources. Le test GPU compare score, vie, entrée et pixels après synchronisation. Il tolère des différences de quantification et ne mesure aucune cadence.

`SkinArchive` inventorie dossiers et archives, conserve les noms inconnus et refuse les entrées ambiguës lors d’une copie. `Skin::resolve` sépare les fournisseurs, les variantes et la provenance. Les séquences d’animation proviennent d’un fournisseur à la fois. `HudLayout` projette les zones des documents C# en composants connus. Les octets lus restent disponibles pendant la session. Les pivots, ancres, échelles uniformes, positions et opacités s’appliquent après résolution des sources. Le calcul des dimensions de la précision précède le dessin de la progression.

Les fragments transparents sont analysés sur CPU à l’ouverture de l’atelier. Les groupes sont formés par connexité à huit voisins et fusion des boîtes en contact. Le profil conserve la révision BLAKE3 et les déplacements. L’export relit et vérifie la source, recompose le décor dans ses dimensions d’origine et contrôle l’archive temporaire avant publication sans écrasement. Il ne capture jamais de score ni de données de jeu.

Le rendu dépend encore du contexte egui pour les textures et le texte. Les chargements et les recherches temporelles sont synchrones. Les restaurations de périphérique, le décodage asynchrone révisé et une interface de textures indépendante du backend restent à construire.

## Travail réutilisé entre deux images

En jeu, chaque image passe par la préparation des objets visibles puis par le dessin de la vue. La sélection musicale, les résultats et le panneau de paramètres ignorent désormais cette préparation. Les objets affichés partagent avec la carte les points du tracé après empilement via `Arc`. Chaque instantané conserve ses propres ticks visibles.

Les textures du skin et du fond restent chargées. Le corps d’un slider garde sa texture sur les images consécutives. Seuls les pixels de la zone modifiée sont recalculés pendant le déploiement ou la rétraction. Une variation d’opacité seule ne reconstruit pas ce corps. Le rendu reprojette encore les points du terrain, prépare les chiffres du HUD et transmet la géométrie des lots. Les buffers sont réemployés. Aucun cache de l’image composite entière n’est activé.

## Cadence et transparence des sprites

La période du limiteur est calculée à partir de la cible. Après chaque réveil, le retard cumulé vaut le retard précédent plus la durée observée moins la période, borné entre zéro et une demi-période. Au tour suivant, la correction est limitée à un huitième de période. Un intervalle d’au moins deux périodes, un changement de fréquence ou un passage en illimité réinitialise ce retard. La boucle ne fabrique aucune image supplémentaire et conserve les horloges de simulation et d’entrée.

Sur les surfaces Windows testées, le shader restitue les valeurs sRGB et le mélange combine la source prémultipliée avec le fond pondéré par un moins l’alpha. Pour les PNG de skin, la conversion au chargement calcule chaque composante par `(canal × alpha + 127) / 255` en entiers. La conversion générique de couleur d’egui prémultiplie en lumière linéaire avant réencodage, ce qui éclaircissait les faibles opacités sur cette cible. Les aperçus du décor utilisent le même chemin que les sprites. Les PNG sources, le calcul des groupes et l’export ne changent pas. Une future cible à mélange linéaire devra reprendre ce choix.

## Phase 3.3 · Calques et transformations

Le HUD résout un identifiant par élément et son rectangle avant transformation. `hud_edit::Geometry` calcule le pivot dans le repère du composant. Le dessin applique le déplacement, les deux échelles signées puis la rotation autour du pivot. L’éditeur utilise la transformation inverse pour retrouver la zone cliquée. Le jeu ordinaire ne construit aucune liste de sélection. Seule une modification de l’ordre demande une liste à trier.

`Painter::transformed` applique les axes et l’origine aux triangles. Les masques locaux sont découpés avant la projection, puis la découpe de la vue borne le résultat. Les formes egui transformées passent par la tessellation, y compris les glyphes. Les callbacks GPU personnalisés restent hors de ce mécanisme.

Un glisser part de la géométrie initiale du geste. L’aperçu conserve ses textures et sa chronologie pendant l’édition des calques. L’historique commun conserve jusqu’à 50 états de propriétés et recettes sans pixels. Les groupes de calques utilisent les identifiants d’éléments. Les groupes de décor enregistrent les identifiants de parties et leurs translations dans une recette v2. Les recettes simples gardent la sérialisation v1. Le lien de la jauge suit une partie même si son groupe change.

Le contrôle GPU reconstruit A au même endroit et exige une égalité pixel par pixel. Après synchronisation, la comparaison A/B à deux emplacements différents accepte au plus un pixel sur 5 000 au-delà de 4 niveaux par canal, avec un maximum de 16. L’état de jeu comparé doit rester identique.

## Phase 3.3.1 · Réutiliser le travail entre images

Les entrées et la simulation continuent d’avancer indépendamment des caches. L’application reconstruit et présente encore une image à chaque rafraîchissement demandé. Les éléments animés, le temps, le curseur et la vie continuent d’évoluer.

- **Objets visibles.** Chaque `Game` conserve sa propre liste et les vecteurs des ticks. La prochaine apparition, un jugement, un tick ou une nouvelle traversée du slider déclenchent la reconstruction. Idem sur retour en arrière, changement de map ou de durée d’approche. La pause et le Workshop empruntent cette liste. Le nombre d’objets en avance dépend du temps d’approche.
- **Sliders.** Une projection appartient à une vue, à un tracé partagé, à son instant de départ et au rectangle du terrain. Les points projetés et les bornes restent disponibles jusqu’à la disparition du slider ou au changement de repère. La partie visible est réutilisée tant que la coupe reste identique. `SliderMetrics` expose aussi `projection_hits`, `projected_points` et `live_projections`. Les mises à jour de la texture restent effectuées sur CPU.
- **HUD.** Chaque vue garde les chaînes des compteurs. Seules les valeurs modifiées sont reformatées. Les mesures des chiffres Legacy sont propres au skin, avec trois emplacements pour le HUD et 32 pour les numéros des objets. Le chargement des textures invalide les mesures. L’animation Legacy peut afficher des valeurs intermédiaires pendant une seconde après un jugement.
- **Géométrie.** Le backend wgpu compare les données transformées aux données précédentes du même emplacement. Si tout correspond, aucune écriture de géométrie. Sinon une seule plage alignée couvre les modifications, y compris les indices si leur contenu ou leur emplacement change. Un nouveau buffer impose une réécriture. La copie CPU est bornée à 32 emplacements de 512 Kio chacun. Les autres lots sont transférés normalement. `upload_bytes` mesure les écritures de sommets et d’indices, alignement compris, hors textures, uniformes et primitives egui.
- **Score.** Au chargement, `Chart` calcule le nombre de jugements et la somme pondérée du combo parfait dans l’ordre de la simulation C#. Les parties avec ce même objet en mémoire réutilisent ces deux nombres. Chaque partie a ses propres cumuls. Seuls les jugements réels, y compris les ticks et fins de sliders, et les bonus de spinner modifient le score. Aucun arbre de scores hypothétiques. Le bouton Retry recharge encore la difficulté.

Le test de versions utilise deux binaires distincts et garde le même backend. Il complète le test des renderers, qui utilise un seul binaire. Les moyennes sont calculées par passage, puis à poids égal entre les deux passages de chaque version. Le p99 affiché est la moyenne des p99 de passage.

## Phase 3.3.2 · Du choix de la map à la première note

### Chargement et durée de vie

`desktop/src/loading.rs` garde un seul travail de préparation en cours et un ensemble réutilisable pour la sélection courante. Sur une sélection stable, le délai de 350 ms évite de décoder chaque piste pendant le défilement. Play ou Replay n’attendent pas ce délai. Un travail déjà lancé peut terminer l’étape de décodage en cours. Les contrôles d’annulation entre étapes et le rejet du résultat à la réception empêchent un ancien choix de remplacer le choix courant, y compris A → B → A. La perte d’un résultat spéculatif laisse la possibilité de retenter explicitement.

Le worker reçoit les métadonnées d’une seule difficulté et des références partagées aux sons du skin. Il prépare le graphe de jeu, les hitsounds, la musique, le fond et, à la demande, le replay. La lecture du dossier lié reste directe. Une nouvelle tentative valide l’identité du fichier .osu et les chemins et métadonnées des médias, y compris les samples susceptibles de remplacer un son de secours. La validation ne peut pas garantir la détection d’un remplacement qui conserve le chemin, la taille et tous les horodatages. Les données décodées audio dépassant 320 Mio ne sont pas retenues dans ce cache. Le skin, le changement de bibliothèque et la sélection invalident le travail concerné.

L’interface récupère le résultat avant de verrouiller la sortie audio. Le chargement progressif partage un budget de 32 textures et 2 097 152 pixels par appel entre skin, éléments importés et fond, avec une texture surdimensionnée seule si nécessaire. Quand le contenu du fond correspond à la couverture, la texture existante peut être réutilisée. Le chemin direct de l’atelier peut encore terminer les uploads immédiatement. Le choix manuel d’un autre skin lit encore le skin sur le thread du client. L’ouverture initiale du périphérique audio est synchrone. Le scan local complet conserve la validation des difficultés.

### Simulation et introduction

La chaîne ordonnée de `core/src/active.rs` retire les objets terminés pendant le parcours. La détection des frappes, la simulation et les objets visibles gardent des limites temporelles différentes. Les sliders actifs restent présents entre leurs extrémités. Sur la fixture à 400 cercles pendant un slider long, le test vérifie au point de mesure le passage de 401 à 1 indice éligible en simulation et de 402 à 2 pour la visibilité. Le test vérifie aussi la trace des jugements et les sons.

La nouvelle partie reçoit une simulation neuve. La musique démarre en pause. L’introduction visuelle commence avec le premier dessin, au plus tôt nécessaire pour garantir au moins 2 s ou la durée d’approche avant le premier objet. Pour un premier départ à 300 ms et une approche de 1 200 ms, l’horloge commence à −1 700 ms et le cercle apparaît à −900 ms. Échap suspend aussi ce temps. Au passage à zéro, la piste et les entrées de gameplay prennent le relais. Les offsets sont ensuite appliqués par l’horloge habituelle. Un offset négatif peut donc avancer immédiatement le temps de jeu. Aucun événement négatif n’entre dans les replays v2. Les workers de mesure silencieux et les aperçus du Workshop conservent leurs propres horloges.

### Où lire les mesures

Dans Continuous, `timeline[].markers` donne les durées des étapes du chargement. `load_worker` comprend les phases détaillées. `cold_start` ou `warm_start` incluent l’attente de publication. `first_draw` mesure la demande jusqu’à la construction de la première scène. `audio_start` marque la reprise de la piste côté application. L’instant sonore physique et l’affichage réel de la dalle restent inconnus. La colonne de présentation vise le retour de l’appel à present. Le verrou audio, le temps hors focus et les fréquences aident à interpréter les images longues.

Les workers avec diagnostics ajoutent `timeline[].diagnostics.render`. Les valeurs acquisition, soumission, présentation et texture sont des durées de travail ou d’attente sur CPU. Les compteurs de textures additionnent les rectangles RGBA8 transmis à wgpu, y compris les polices et les mises à jour partielles. Ils ne mesurent ni la VRAM simultanément occupée, ni les octets réellement transmis sur le bus. Le chronométrage GPU échantillonné reste distinct. Les relevés du pilote portent sur tout le GPU 0.
