# Ritsu Rust

Prototype desktop hors ligne, Windows x64. Le nouveau dépôt démarre à la racine du workspace Cargo. Le client C# de référence reste dans [ritsuniverse/ritsu](https://github.com/ritsuniverse/ritsu/tree/e38ee37b38b45aadd377b3f3dcade9ceedd066ae).

## Interfaces 3.5

Depuis Song Select, ouvrir **Settings → Appearance → Interface Workshop**. Choisir Lazer ou Stable dans la liste. L’aperçu sous le panneau suit le brouillon. Apply enregistre le choix pour ce profil. Back ou Échap annule. Le menu principal conserve sa propre présentation.

Entrer un nom puis cliquer sur **Create copy** pour éditer l’un des deux modèles protégés. Dans la miniature, cliquer ou glisser un élément. Utiliser aussi la liste sous la miniature pour retrouver un élément masqué. Régler la position, la taille et la visibilité. Le glisser peut suivre une grille de 8 unités sur la base de 1366 × 768. Les réglages numériques permettent de sortir de la grille. Le bouton Reset du panneau réactive Lazer et conserve les copies. L’historique Undo/Redo appartient au brouillon.

Les neuf éléments sont la recherche, la liste, les informations de la map, le classement, les mods, le pied de page, le retour, la barre haute et le bouton de jeu. Les raccourcis restent disponibles lorsque leurs contrôles sont cachés. Échap permet de revenir au menu. La barre haute reste contrainte à l’écran pour préserver ses commandes. Les autres éléments peuvent se chevaucher ou sortir du cadre. Reset component restaure l’élément sélectionné.

Le modèle Stable utilise par défaut `menu-button-background` du skin. Sur une copie de chaque modèle, cette priorité est réglable. Les images absentes utilisent le dessin natif. La présentation Stable reste provisoire, notamment la recherche à droite et les boutons du bas. L’éditeur concerne la sélection musicale. Il ne modifie ni le HUD ni le dossier du skin.

Pour reproduire le contrôle Windows avec un profil temporaire, exécuter `ritsu-desktop.exe --self-test-select <dossier-lazer> <nouveau-dossier-captures> --interfaces [chemin-skin]`. Le test ouvre le menu et la sélection, change le modèle, crée une copie temporaire, ouvre l’éditeur puis revient à Lazer. Il vérifie la sélection et l’état de préécoute, sans mesurer la continuité sonore.

## Réglages 3.4.5

Ouvrir les paramètres avec Ctrl+O par défaut. Les raccourcis indiqués dans ce guide sont les valeurs initiales. Appliquer pour enregistrer dans le profil actif. Échap annule la capture d’un raccourci. Les réglages modifiés proposent un retour individuel aux valeurs par défaut.

- **Input**. Deux frappes et 60 commandes contextuelles. Chercher par exemple `current track`. Les modificateurs seuls, le retour et les interactions des champs de texte gardent des fonctions réservées.
- **Input → Tablet**. Chercher `tablette`. Activer Windows Ink pour ajuster la zone, la rotation et la pression. Les dimensions sont relatives à la surface que Windows expose. Un pilote qui émule uniquement une souris continue à utiliser le chemin souris.
- **Audio**. Chercher `sortie audio`. Choisir la sortie et un tampon pilote ou 128 à 2048 échantillons par puissances de deux. Une sortie absente reste mémorisée, avec repli sur une sortie disponible. Le temps affiché estime le tampon, sans mesurer la latence totale.
- **Graphics → Playfield layout**. Réduire l’échelle de 100 % à 50 % au minimum pour déplacer le terrain. Le ratio 4:3 reste fixe. Ces réglages ne redimensionnent ni le HUD ni la fenêtre.

## Jouer

Avec Rust stable MSVC et les outils de compilation Visual Studio installés, exécuter `cargo run --locked --release -p ritsu-desktop`. Le binaire Windows se trouve dans `target/release/ritsu-desktop.exe`. Une sortie audio et un pilote graphique compatible wgpu sont nécessaires.

Sans argument, le client ouvre l’accueil. **Play → Solo** (P puis P) ouvre la sélection, **Settings** ou O les réglages, **Settings → Appearance → Open workshop** l’atelier de la difficulté sélectionnée. Échap remonte d’un niveau. Échap revient de la sélection à l’accueil. Si aucune map n’est disponible, choisir un dossier ou lier lazer dans la sélection. Un chemin de dossier passé au démarrage ouvre directement la sélection. Le bouton d’édition de beatmap est indisponible.

La barre commune à l’accueil, à la sélection et à l’atelier permet de revenir à l’accueil ou à la bibliothèque, d’ouvrir les paramètres (Ctrl+O) et de consulter la piste sélectionnée (F6) ou le profil hors ligne (Ctrl+P). Le bouton de l’horloge change le format de l’heure. Les autres modes de jeu et les services de compte ne sont pas disponibles.

Trois difficultés originales de First Light sont fournies. Warmup propose des cercles, Turns des sliders et Pulse une partie mixte de 16 objets. Sélectionner une ligne et appuyer sur Entrée. Viser à la souris, jouer avec Z et X ou les deux boutons de souris, maintenir sur les sliders et tourner en maintenant sur les spinners. Échap met en pause et R recommence. Watch replay relit la dernière partie terminée.

### Sélection musicale

- Sous l’artiste figure le statut du set. La fiche de gauche montre celui de la difficulté. Survoler son badge pour lire les deux valeurs d’origine. Les filtres `status=ranked`, `status:loved` et `status!=approved` utilisent le libellé local de la difficulté. Le mode local Ritsu affiche Approved pour les valeurs None, Unranked ou Blacklisted. Un fichier sans métadonnées de classement reste sans badge.
- Ctrl+F place le curseur dans la recherche. Combiner du texte et des filtres, par exemple `mapper:helloisuck stars>=5 bpm<210 length<3:00`. Glisser les deux bornes de la plage d’étoiles, clic droit pour réinitialiser. Les comparaisons utilisent la valeur non arrondie. Les valeurs en attente sont exclues des filtres numériques correspondants.
- Trier et grouper la liste dans **Sort** et **Group**. **Collection** filtre les favoris et les scores locaux positifs. Le cœur ou le clic droit modifie les favoris dans `favorites.json` du profil Rust, indexés par chemin de difficulté.
- Naviguer avec les flèches, Page précédente/suivante, Début et Fin. Cliquer sur la difficulté active, sur le logo ou presser Entrée pour jouer. **Mute** coupe la préécoute. **Ranking** présente le meilleur score local. **Watch replay** relit la dernière partie enregistrée.
- F1 ouvre les mods d’entraînement. Easy réduit les statistiques sans vies supplémentaires. Hard Rock augmente les statistiques et inverse verticalement la map. Avec un mod, les scores et replays ne sont pas enregistrés. Désactiver les mods pour relire un replay.
- F2 choisit une difficulté parmi les résultats. F3 ouvre les options et le choix du skin. La gestion de la bibliothèque se trouve dans **Settings → Library**.

**Options → Open folder** lit des fichiers .osu standard extraits et leur audio local MP3, WAV ou Ogg Vorbis. Utiliser un petit dossier de confiance. Analyse synchrone jusqu’à cinq niveaux. Un chemin de dossier peut aussi être passé comme premier argument. Les données propres au prototype sont dans `%LOCALAPPDATA%/RitsuRust/local-001`. Ce profil neuf conserve le dossier choisi, le meilleur score et le dernier replay interne de chaque difficulté. Les fichiers sources restent en lecture seule.

### Lancement et pause

Le lancement d’une map affiche sa bannière, sa difficulté, son auteur et trois panneaux à droite. Les réglages visuels permettent de prévisualiser le fond en survolant leur panneau. Une interaction avec les contrôles suspend le départ (« Loading paused… »). Quitter le panneau ou laisser la souris immobile pendant 1,5 s pour reprendre. Le jeu attend que le chargement soit prêt et que la fenêtre soit active. **Back** ou Échap annule le départ.

L’assombrissement, le flou, les couleurs de la map, la normalisation des couleurs de combo, les hitsounds de la map, leur volume et les clics souris sont communs avec les paramètres du profil. Les changements sont enregistrés au départ, au retour ou à l’ouverture des réglages. L’offset de la difficulté s’ajoute à l’offset général. Il est conservé dans `offset-<hash>.txt` du profil, entre −300 et +300 ms. La clé de contenu dépend du type de bibliothèque. Le dossier lazer reste en lecture seule. La vidéo, le storyboard et le skin intégré à la map ne sont pas pris en charge.

En pause, utiliser les flèches et Entrée ou cliquer sur Continue, Retry, Quit ou Settings. La reprise garde la simulation et l’audio suspendus pendant 350 ms. En cas d’échec, R relance et Échap quitte avec les touches par défaut. La dernière partie terminée reste intacte. La sauvegarde d’un replay d’échec reste indisponible.

### Revoir une partie

Choisir **Watch replay** sur la difficulté ou dans les résultats. Le client relit la dernière partie terminée et enregistrée localement au format Ritsu Rust v2, avec les mods d’entraînement désactivés. Le lancement reprend les réglages de la map. Une interaction suspend le départ. Un replay peut démarrer et continuer en arrière-plan.

| Commande | Effet |
| --- | --- |
| Espace ou clic molette | Pause et reprise |
| ← ou → | Reculer ou avancer de cinq secondes multipliées par la vitesse |
| Virgule ou point | Mettre en pause et rejoindre l’entrée précédente ou suivante |
| ↑ ou ↓ | Ajuster la vitesse de 0,10× |
| Maj maintenue | Doubler temporairement la vitesse, jusqu’à 2× |
| Début ou R, Fin | Revenir au début ou rejoindre la fin |
| Ctrl+H | Afficher ou masquer les contrôles du replay |
| Échap | Revenir à la sélection |

La barre de lecture accepte le glisser-déposer, les sauts de 1 et 10 secondes et les vitesses de 0,05× à 2×. Cliquer sur le multiplicateur pour revenir à 1×. La hauteur du son suit la vitesse. Approcher la souris du bord droit pour ouvrir les réglages visuels et audio temporaires du replay. Les réglages du lancement restent ceux du profil et de la difficulté.

**Watch again** rouvre le lancement. **Retry** lance une nouvelle partie jouable. La lecture seule ne remplace aucun score. Le retour arrière reconstruit la partie depuis le début et peut prendre davantage de temps sur les longues maps.

## Régler le jeu

Ouvrir **Settings** avec **Ctrl+O** ou la roue dentée. Le volet se superpose au menu, à la sélection, au Workshop, au lancement ou à la pause. **Apply** enregistre les réglages dans `settings.json` du profil Rust. **Reset** rétablit les valeurs du brouillon. Hors capture, Échap, **Back**, **Ctrl+O** ou un clic à l’extérieur annulent le brouillon. Les actions explicites telles que changer de skin, exporter ou ouvrir un dossier prennent effet immédiatement.

- **Local profiles** crée ou active un profil séparé. Le premier conserve son dossier `local-001`. Les autres ont un identifiant interne indépendant du nom. Le profil actif est mémorisé dans `%LOCALAPPDATA%\RitsuRust\active-profile.txt`. Un profil neuf démarre sans scores et sans liaison. Pour reprendre la même bibliothèque, choisir la source dans **Library**. Les profils ne fusionnent pas leurs scores.
- **Replays** permet un import explicite des fichiers `v2-<identifiant>.json` d’un dossier, sans écraser d’enregistrement existant. Le contrôle de format ne certifie pas les scores. La vérification contre la map a lieu à la lecture. L’export prend toutes les dernières parties par difficulté ou les 50 meilleurs scores parmi celles-ci, sans classement PP.
- **General** écrit un diagnostic local sans identifiants. **Menus** contrôle l’animation du fond, la parallaxe de l’accueil, les conseils, la barre automatique, le flou de sélection et le tirage aléatoire par difficulté ou set.
- **Maintenance** relance le calcul des difficultés. Après confirmation, la réinitialisation des offsets déplace les fichiers du profil dans une sauvegarde locale. Le dossier lié reste en lecture seule.
- **Audio** propose volume général, volume hors focus et aperçu des morceaux. **Graphics** propose l’échelle de l’interface et la résolution de fenêtre. La disponibilité du confinement du curseur dépend de la plateforme.

Voir [l’inventaire par rapport au C#](docs/settings-parity.md) pour les limites. La recherche reconnaît aussi quelques termes français, dont « touches », « écran », « profils » et « flou ».

Le panneau suit les groupes You, Game, Look & sound et System. La recherche filtre les rubriques et les lignes indisponibles. Les sections grisées servent de repères et ne lancent aucune opération. **Library** permet de gérer la source depuis la sélection. **Appearance** offre le changement immédiat de skin et le réglage des numéros. Dans **osu!**, régler la traînée, l’apparition et le retrait des sliders.

- **Input** — cliquer sur la touche de **Hit 1** ou **Hit 2**, puis appuyer sur la touche souhaitée. **Cancel binding** interrompt la capture. Confirmer avec **Apply**. Utiliser deux touches distinctes (Z/X par défaut). Windows distingue notamment les modificateurs gauche/droite et le pavé numérique. Les touches interceptées par Windows ou le matériel et le repli sans Raw Input peuvent limiter la prise en charge. Si Échap ou R est affecté à la frappe, la pause passe à F10 ou le retry à F9, avec F8 en cas de conflit. La sélection indique les touches actives. Ce panneau règle aussi les boutons de souris et la sensibilité. Le stylet passe par le curseur Windows. Pour une tablette en position absolue, commencer à 1×. En dessous de 1×, la sensibilité remonte vers les bords pour garder tout le terrain accessible.
- **Gameplay** règle la taille du curseur, l’assombrissement et le décalage entre −300 et +300 ms. Une valeur positive retarde les objets par rapport au son. Après un changement en pause, recommencer la map pour un essai à décalage constant.
- **Audio** sépare musique et effets. Les samples de map ont priorité sur le skin. Les banques normal, soft et drum, les suffixes, les fichiers personnalisés et les volumes par objet sont pris en charge pour les frappes et les points de slider. Les boucles continues restent à compléter.
- **Input → Key debounce** permet de filtrer les nouveaux appuis trop proches du dernier relâchement de la même touche (1 à 50 ms, désactivé par défaut). Le filtre peut aussi écarter des frappes rapides légitimes. Les clics souris et la lecture des replays existants restent indépendants.
- **Gameplay → HUD** affiche ou masque les indicateurs de jeu. Dans **osu!**, choisir les animations de jugement et la bordure du terrain.
- **Graphics → Renderer** propose Automatic et, sous Windows, Vulkan ou DirectX 12 via wgpu. Appliquer et redémarrer. Le libellé affiche le backend actif. Le choix reste une préférence en cas d’absence d’adaptateur compatible. DirectX 11 est indisponible.
- **Graphics** propose plein écran et limite de 30 à 1 000 FPS ou illimitée. La synchronisation verticale s’applique au redémarrage. La cadence réelle dépend du GPU et de Windows. Le limiteur vise une période moyenne. Il compense les petits retards sur les images suivantes, avec une réduction maximale de 12,5 % de la période par intervalle. Il abandonne le rattrapage si un intervalle atteint deux périodes. Un intervalle isolé peut donc être plus court que la période visée. À 1 000 FPS sans VSync, **Precise 1000 FPS limiter** réserve jusqu’à 600 µs à la fin de chaque image en partie pour une attente active au lieu de 300 µs. Désactivé par défaut, il peut améliorer la régularité au prix de davantage de temps CPU et de chaleur. Le mode illimité reste inchangé.

### Mesurer les performances

Dans **Graphics → Performance statistics**, choisir **Off** (par défaut), **FPS**, **Basic** ou **Advanced**. **Ctrl + F11** ouvre le graphe puis rétablit le choix précédent. Si Advanced est enregistré, le raccourci masque et réaffiche le graphe. Si Ctrl et F11 sont tous deux affectés aux frappes, ouvrir le graphe avant la partie. Faire les mesures en partie, les menus au repos ralentissent volontairement.

**Basic** affiche les FPS, la durée moyenne d’une image et **Input to UI**, le délai maximal entre l’horodatage d’une entrée native et la préparation de l’interface côté CPU sur la dernière seconde. Un tiret indique qu’aucune entrée native n’a été mesurée. La présentation GPU et l’écran ne sont pas inclus.

**Advanced** ajoute le p99 et le maximum des durées d’image, le temps CPU de mise à jour et de simulation, la file d’entrées, l’attente du limiteur, les fréquences de simulation et d’entrées, le tampon audio estimé et la mémoire des échantillons. Chaque graphe garde cinq secondes de pics par tranches de 50 ms, avec sa propre échelle en ms à droite.

### Enregistrer et analyser une partie

Ouvrir **Settings → Debug → Frame profiler**. Les commandes de capture prennent effet immédiatement, indépendamment de **Apply**. Cocher éventuellement **Sample NVIDIA clocks…** pour suivre le GPU 0 avec le programme local nvidia-smi sous Windows. Ce choix reste en mémoire pour la session. Si le pilote manque, le rapport reste utilisable sans ces données.

Pour comparer les modes, démarrer une seule capture continue, jouer une difficulté à 1 000 FPS avec le limiteur précis puis rejouer en illimité. Garder la même résolution, le même skin et les mêmes compteurs. Le tableau de report.html compare les contextes de jeu ayant le même libellé de map. Les watts et le nombre de relevés à 95 % ou plus concernent le GPU entier.

Le rapport v2 ajoute les appels de dessin et triangles Ritsu et egui par image ainsi que la durée de la passe graphique si le pilote permet les horodatages wgpu. La lecture asynchrone arrive quelques images après le dessin, au plus 100 fois par seconde. Une case vide indique une mesure absente. La mémoire active NVIDIA indique une fraction du temps, pas un débit en Go/s.

- **Capture 30 s** enregistre les intervalles pendant trente secondes.
- **Start continuous recording** suit toute la session, y compris les changements de map et de menu. C’est le mode conseillé pour un changement durable de cadence.
- **Spikes only** garde le détail des intervalles d’au moins 8 ms avec 10 ms de contexte de chaque côté. Le bilan et la chronologie incluent toutes les images mesurées.

Revenir au jeu avec **Back**. **Ctrl + Shift + F11** arrête la capture en cours ou lance une capture de 30 secondes. **Ctrl + F11** conserve son rôle d’affichage. Le mode continu et les pics s’arrêtent aussi à la fermeture normale, après deux heures ou au contrôle de taille des segments (2 Gio, vérifié chaque minute).

Choisir **Stop continuous recording** (ou **Stop and save**), puis **Open profiles folder**. Le bouton ouvre directement la capture courante ou la dernière capture terminée après redémarrage. Sans capture, il ouvre le dossier parent. Les rapports `report.html` se trouvent sous `%LOCALAPPDATA%\RitsuRust\local-001\profiles\frame`. Le rapport local fonctionne hors ligne. Il regroupe les mesures par écran, map, skin et configuration. Survoler le graphique pour lire les valeurs. La première chute durable signalée exige trois secondes consécutives dont le maximum de FPS est inférieur à 75 % du minimum des trois secondes précédentes.

Les fichiers `summary.json`, `timeline.jsonl` et les segments CSV compressés servent à l’analyse. Les métadonnées incluent les noms des maps et des skins. Aucun contenu de touche, envoi réseau ou import dans osu!lazer. Les écritures et la compression sont déportées, les pertes éventuelles signalées. Un bilan intermédiaire est actualisé chaque minute. Les intervalles couvrent la boucle complète entre deux préparations d’image. Le temps CPU exclut le rendu GPU. Les mesures NVIDIA sont approximatives à la seconde et concernent tout le GPU. Les créations de textures comptent les chargements du client, hors atlas des polices et caches internes au pilote.

### Comparer Vulkan et DirectX 12 sous Windows

Dans **Settings → Debug → Renderer benchmark**, choisir la démo ou **Use selected difficulty**. Le second mode lit directement la difficulté sélectionnée, y compris dans le dossier lié. Les entrées sont générées depuis la map. Avec **Use last local replay**, le test utilise le dernier replay Ritsu v2 correspondant. Un replay incompatible ou incomplet interrompt la comparaison. Le skin enregistré est repris. Le test utilise ses propres options de jeu et un profil temporaire, sans écrire de score.

**Compare renderers** lance deux fenêtres successives en plein écran. **Repeat in reverse order** donne Vulkan → DX12 → DX12 → Vulkan. Chaque passage chauffe deux secondes puis reprend au début, sans audio ni fond de map, sans plafond ni VSync. Échap dans la fenêtre de test annule la série. Garder la fenêtre au premier plan. La simulation vérifie les jugements, le score et le combo. Le nombre d’images dessinées varie avec la cadence.

**Open benchmark folder** ouvre le dossier du dernier succès de la session. Le fichier `report.html` se consulte hors ligne. Les JSON et journaux sont conservés dans `%LOCALAPPDATA%\RitsuRust\local-001\profiles\benchmark\Compare-…` pour le profil par défaut. Les relevés facultatifs NVIDIA concernent le GPU 0 entier. Comparer les temps p99 et le 1 % low en tenant compte des fréquences, de la puissance et des limitations thermiques.

```powershell
./ritsu-desktop.exe --compare-renderers ./benchmarks --repeat --nvidia
./ritsu-desktop.exe --compare-renderers ./benchmarks --map "map.osu" --skin "skin.osk"
./ritsu-desktop.exe --compare-renderers ./benchmarks --replay "map.osu" "v2-….json"
```

Le rapport Continuous inclut aussi les dessins, triangles et octets de géométrie par couche du moteur Rust. Les textures et le texte egui sont exclus de ces volumes. Le temps GPU couvre la passe entière.

## Lier osu!lazer sous Windows

Extraire tout le ZIP en gardant le sous-dossier `lazer` à côté de `ritsu-desktop.exe`. Depuis les sources, exécuter `./tools/package-windows.ps1` avec le SDK .NET prenant en charge net8.0 pour produire le paquet et installer le lecteur dans `target/release/lazer`. Le jeu local fonctionne aussi sans lecteur.

### Rangement des builds Windows

- `builds/Ritsu-Windows/` contient le paquet standard, son exécutable, son lecteur et le ZIP. Pour une version séparée, utiliser par exemple `./tools/package-windows.ps1 -SideBySide -Version 3.5-B`. Le résultat se trouve dans `builds/Ritsu-Windows-3.5-B/`.
- La publication numérotée conserve la version produite et la plus récente des autres versions gérées. Une nouvelle publication du même nom remplace le paquet intact. Le script épargne les dossiers sans empreinte `.ritsu-build`, modifiés, liés ou en cours d’utilisation. Ne pas enregistrer de documents dans un paquet. Vérifier la rotation avec `./tools/test-windows-builds.ps1`.
- `references/` conserve les captures et comparaisons locales utiles. Choisir un nouveau sous-dossier à chaque capture de référence. Ces fichiers restent hors Git et hors du nettoyage.
- `target/` est réservé aux compilations et aux sorties temporaires. Après suppression, la prochaine compilation reconstruit les caches. Les profils résident sous `%LOCALAPPDATA%/RitsuRust`.

Dans **Settings → Library**, choisir **Manage Ritsu data source**, sélectionner le dossier proposé ou indiquer la racine contenant `client.realm` et `files`, puis confirmer avec **Link read-only**. Le jeu détecte `%APPDATA%/osu` et consulte le chemin FullPath de storage.ini. **Manage** permet de relire la liste après un import ou de se déconnecter et retrouver sa bibliothèque locale. Un dossier extrait passé en argument au lancement prend temporairement la priorité.

Le lecteur .NET autonome utilise Realm en lecture seule et transmet les métadonnées au client Rust en arrière-plan. Les difficultés standard visibles disposant de leur fichier et de leur audio sont prises en compte. Les fichiers restent dans l’installation partagée. Ritsu Rust n’importe ni comptes, ni scores, ni replays de cette installation. Le profil Rust conserve le chemin dans `lazer.txt` et réutilise ses propres scores pour les fichiers .osu identiques. Une modification côté lazer peut rendre une difficulté indisponible. Actualiser la liste dans ce cas.

## Skin et partie

Dans la sélection de difficulté, ouvrir **Skin** puis **Choose skin folder** pour un dossier extrait ou **Choose .osk archive** pour un fichier .osk ou .zip. Le client lit directement la source sans l’extraire sur disque. Le chemin est mémorisé dans `skin.txt` dans le profil Rust. Garder la source à cet emplacement. **Use built-in Argon** rétablit le rendu intégré. Si le skin devient indisponible au démarrage, le client le signale et revient au rendu intégré.

Les PNG de skin gardent leur canal alpha. Les couleurs des sprites et des miniatures du décor sont prémultipliées dans l’espace de mélange de la fenêtre. Aucun seuil ne supprime le bord des halos.

Le lecteur prend en charge une partie du format legacy standard, notamment les images PNG et @2x, les couleurs de combo, les chiffres, les cercles, les sliders, le curseur et les jugements. Certaines animations ou options peuvent différer. Pour les quatre effets normal-hit*, la map a priorité sur le skin, puis le jeu utilise ses sons intégrés. Certaines retouches C# peuvent être ouvertes explicitement dans l’atelier. La base Realm des skins reste hors du lecteur.

La barre de vie suit la difficulté HP de la map. Les pauses de la map interrompent la perte de vie. Un échec arrête la partie et conserve le meilleur score et le dernier replay terminé. Les anciens replays v2 peuvent encore se lire jusqu’au bout.

Avec un skin legacy, la barre de vie utilise la taille logique de tout l’écran. Le score et la précision se placent en haut à droite, le combo en bas à gauche. Dans **Settings → Gameplay**, **Show circular progress above legacy skin artwork** laisse la jauge ronde visible. Par défaut cette option est désactivée pour donner la priorité au décor de la barre de vie comme dans Ritsu C#. **Beatmap colours** applique les couleurs de combo définies par la map. Désactiver pour revenir à la palette du skin. Le HUD intégré conserve sa propre disposition.

Pour comparer les clients sur une partie entière, suivre le [guide des captures C# et Rust](tools/reference-capture/README.md). Le lecteur local propose côte à côte, superposition, différence et pas image par image.

### Tester le limiteur avec un replay

Depuis la racine du dépôt, ces commandes produisent un fichier JSON par passage en fenêtre, sans audio ni VSync. Employer un nouveau nom de fichier à chaque exécution. La comparaison de moteurs accessible dans les paramètres conserve son fonctionnement illimité en plein écran.

```powershell
./target/release/ritsu-desktop.exe --pacing-worker vulkan target/standard.json 1000 fixtures/turns.osu
./target/release/ritsu-desktop.exe --pacing-worker vulkan target/precise.json 1000 --precise fixtures/turns.osu
```

Accepte `dx12` ou `vulkan`, une cible de 30 à 1 000, `--precise` uniquement à 1 000, puis une map et éventuellement son replay v2. La variable `RITSU_BENCH_SKIN` choisit un skin local. Comparer les mêmes dimensions et les mêmes `replay_id` avec `verified` actif. Examiner les intervalles p01, médian et p99 en plus de la cadence moyenne. Dans chaque seconde du rapport, `pacing.wait_ms` mesure la durée moyenne dans le limiteur, sommeil et réveil tardif compris. `outside_wait_ms` regroupe le reste de l’intervalle, dont la présentation et les délais de planification. `over_budget_frames` compte les intervalles dont cette partie atteint déjà la période cible. Le test mesure les passages du rendu côté application, sans mesure du rafraîchissement physique de l’écran.

### Comparer deux exécutables Windows

Conserver le premier exécutable avant de recompiler. Depuis PowerShell 7, lancer par exemple les trois séries avec un nouveau dossier de sortie.

```powershell
Copy-Item target/release/ritsu-desktop.exe target/before.exe
# Après les modifications
cargo build --release --locked -p ritsu-desktop
./tools/compare-builds.ps1 -Before target/before.exe -After target/release/ritsu-desktop.exe -Output target/mesure-01 -Modes precise,standard,unlimited -Nvidia
```

Le script lance quatre processus successifs par mode, dans l’ordre avant, après, après, avant. Il vérifie la carte, les entrées du replay, les résultats, le backend, le GPU et la taille par mode. Par défaut, il utilise Turns et sa trace parfaite, Argon et Vulkan, en mode précis puis illimité. Les options comprennent `-Map`, `-Replay` (enregistrement v2 de cette map), `-Skin` (chemin), `-Backend dx12`. Le mode standard et le mode précis ciblent 1 000 FPS en fenêtre. L’illimité utilise le plein écran. Comparer les versions **au sein d’un mode**.

Ouvrir `index.html` dans le dossier de sortie. Le rapport fonctionne hors ligne. Choisir la métrique et le passage pour voir les variations par seconde. Les liens du tableau ouvrent les JSON bruts. `runs.json` contient les empreintes des binaires et les relevés matériels. Retirer `-Nvidia` sans nvidia-smi. Cette option échantillonne le GPU 0 entier toutes les 500 ms environ, en parallèle des deux versions. Les horodatages du pilote sont rapprochés du lancement du processus et du début de la mesure. La résolution temporelle ne permet pas d’attribuer un pic à une image donnée. Ajouter `-CheckFocus` pour savoir si la fenêtre du test est au premier plan lors des relevés espacés de 500 ms. Seuls le temps relatif et un booléen sont conservés. Une perte de focus émet un avertissement et le passage reste dans le rapport.

Pour un seul passage avec l’un des deux workers, définir `$env:RITSU_BENCH_NVIDIA='1'` avant son lancement, puis retirer la variable. `timeline[].diagnostics` donne par tranche la préparation CPU, les mesures GPU disponibles, les octets de géométrie écrits par image, le pire intervalle, les FPS du centile lent et un relevé NVIDIA si disponible (Windows, 1 Hz). La comparaison de versions désactive cette collecte interne pendant les essais pour employer la même méthode sur les deux binaires.

### Chargement, reprise et mesure détaillée

La sélection prépare une difficulté après 350 ms de stabilité. Play et la lecture d’un replay déclenchent la préparation immédiatement. Une nouvelle sélection invalide la précédente. Pendant le chargement, Échap annule la demande. Le jeu réutilise la difficulté, les sons et les médias validés pour un retry. Le volume, les touches, l’état de jeu et le score restent propres à la tentative. L’arrivée des premières notes peut précéder le départ audio. Seul l’affichage utilise ce temps négatif. Les événements du replay v2 restent à temps positif ou nul.

Ajouter `-Diagnostics` à `tools/compare-builds.ps1` pour relever par seconde les appels d’acquisition, soumission, présentation et les mises à jour de textures sur les exécutables compatibles. Le rapport distingue les données absentes. Avec `-CheckFocus`, il indique aussi les FPS sur les tranches entières communes dont tous les relevés confirment le premier plan. La comparaison principale garde toutes les tranches.

Pour isoler une optimisation en jeu, donner le même binaire récent à `-Before` et `-After` et ajouter `-DisableAfter active` (parcours des objets), `geometry` (écritures partielles), `slider` (projection) ou `hud` (texte et chiffres). Une option par essai. Pour les deux workers seuls, `RITSU_BENCH_DIAGNOSTICS=1` active les diagnostics sans sonde NVIDIA. Le test de replay est silencieux et commence après le préchauffage. Pour tester le chargement interactif, lancer Continuous depuis Settings avant de changer de difficulté. Les marqueurs du rapport détaillent préparation de la difficulté, décodage, reprise à chaud, premier dessin et démarrage audio. Pour forcer le rechargement au retry, lancer le client avec `RITSU_DISABLE_MEDIA_CACHE=1`, puis retirer cette variable pour la session suivante.

### Skin Workshop et bibliothèque

- **Skin** change la cible de l’édition. **+ Folder** et **+ Archive** ajoutent une source locale sans changer de cible. **Refresh** relit la liste. Les dossiers voisins dans un répertoire nommé `Skins` sont proposés automatiquement. Le lecteur de la bibliothèque de maps lazer ne fournit pas ses skins.
- **Library** ou Tab bascule entre la galerie et l’aperçu. **Gameplay** permet de choisir les éléments du HUD déjà présents. **Circles**, **Sliders**, **Spinners**, **Cursor** et **Elements** proposent douze familles graphiques. Changer d’onglet conserve les retouches en cours. Les miniatures visibles sont chargées en arrière-plan.
- Cliquer sur une vignette copie le composant dans le brouillon. Un clic droit limite la copie à un calque lorsque plusieurs sont disponibles. **Import** remplace un calque par un PNG, **Clear** enlève son remplacement. Les chiffres se copient par jeu de glyphes. Le cadre rose marque le contenu actif. Le survol de la grande vue montre le mouvement du composant, avec une image composite fixe pour les séquences animées.
- Dans **Sounds**, choisir une banque et un échantillon. **Play** ou clic droit écoute la source. Cliquer sur la ligne la copie et l’écoute. **Choose sound** accepte WAV, OGG et MP3. Les sons propres à la map gardent leur priorité.
- Les fichiers copiés sont intégrés dans le profil. Pour les images, la limite est de 16 Mio par famille et 32 Mio par skin. Chaque échantillon est limité à 2 Mio et 524 288 valeurs décodées. Le document complet est limité à 128 Mio. Les copies sauvegardées restent disponibles si le skin donneur est retiré. Le skin de base doit rester accessible.

### Atelier de gameplay

Sélectionner une difficulté, puis **Settings → Appearance → Open workshop**. L’atelier reprend le dernier replay local v2 s’il existe, sinon une visée générée. La lecture reste muette et indépendante de la partie. **Classic / Studio** essaie deux palettes de l’atelier pour la session. Le gameplay reste habillé par le skin.

- **Play** ou Espace lance la lecture. Déplacer le curseur temporel pour s’arrêter à un instant. **Two views** ouvre un deuxième aperçu. **Sync** recale B sur A. Choisir 16:9, 4:3 ou 21:9 pour voir les limites du canevas Legacy. F4 affiche la vue A sur toute la fenêtre. F4 ou Échap ramène aux outils.
- **… → Source report** permet de chercher les ressources résolues, les dimensions, les fournisseurs et les avertissements. Dans **Sources**, **Open layout** accepte un ensemble d’interfaces C#, un document de gameplay ou son fichier active.json. **Prefer skin layout** donne la priorité aux zones définies par le skin. **Open C# edits** lit un fichier de retouches v1 et les médias associés. Les références aux fichiers restent locales. Les graphismes de map se prévisualisent depuis un dossier extrait. Le lien lazer conserve le fond, les données de jeu et les couleurs de la map.
- **Gameplay** permet de cliquer sur un élément de l’aperçu A ou de le choisir dans **Layers**. **Library** ou Tab affiche les éléments présents dans la disposition. L’œil masque un calque, le cadenas protège ses transformations. **Forward / Backward** règlent l’ordre de dessin.
- Ctrl ou Maj + clic sélectionne plusieurs éléments. **Group** (Ctrl+G) crée un groupe enregistré avec le skin. **Ungroup** (Ctrl+Maj+G) le dissout. Cliquer sur l’aperçu reprend le groupe. Cliquer sur une ligne de **Layers** donne accès aux propriétés d’un seul membre.
- Tirer un coin pour redimensionner proportionnellement, la poignée ronde pour tourner. **Snap** aligne les bords et les centres sur l’écran et les autres éléments. Les rotations avancent par pas de 15°. Maintenir Alt pour bouger ou tourner librement. Les flèches déplacent de 1 unité et Maj de 10.
- **Anchor** choisit le point de référence et **Origin** le pivot sur l’élément. Le changement de repère conserve la position à l’écran. **Closest anchor** choisit le point le plus proche. Les champs permettent le réglage précis de la position, de chaque axe d’échelle, de l’angle et de l’opacité.
- **Elements**, avec la bibliothèque fermée, agit sur les morceaux d’un décor fixe `scorebar-bg.png`. **Ungroup** sépare les parties compatibles entre SD et HD. Ctrl ou Maj + clic puis **Group** les réunit. Les déplacer dans l’aperçu A ou la miniature. **Move progress with group** lie la jauge ronde du HUD Legacy par défaut à ce morceau. Elle suit aussi la transformation du calque de vie et reste derrière le décor par défaut. Les dispositions personnalisées conservent leurs propres positions.
- **Ctrl+Z / Ctrl+Y** annule ou rétablit une opération. **F2** réinitialise le composant graphique actif, la banque de retouches sonores, le décor ou les transformations du HUD selon la vue et **F3** montre l’original. **Ctrl+S** ou **Save** active les changements dans ce profil. Les groupes, transformations et liens sont associés à leur skin. La disposition importée est commune au profil. Le document local est `%LOCALAPPDATA%\RitsuRust\local-001\workshop-v1.json`. Les sources restent en lecture seule. La sauvegarde refuse un changement concurrent du document ou des fichiers d’un décor ouvert. Utiliser la version 3.4 ou ultérieure pour rouvrir les nouvelles retouches.
- Dans **Elements**, **… → Export .osk** produit une copie nommée dans le sous-dossier `exports` du profil. **Open exports folder** ouvre ce dossier. Le nom interne vient du champ au-dessus du bouton. La copie inclut les déplacements du décor dans les PNG SD/HD disponibles. Les composants copiés, sons, groupes, transformations du HUD, liens dynamiques, dispositions et retouches C# externes restent propres à Ritsu. Une fois la copie sélectionnée, le client recalcule la position de la jauge selon sa propre disposition.

Pour les morceaux du décor, les déplacements restent entiers dans le canevas original. L’export refuse un chevauchement de pixels visibles, une correspondance SD/HD ambiguë ou un skin.ini sans nom unique dans [General] en UTF-8. La découpe automatique vise les décors fixes, jusqu’à 512 composantes et 4 millions de pixels par image. Une image prévue pour le 16:9 peut déborder en 4:3. Les recherches temporelles reconstruisent l’historique à 120 Hz et peuvent prendre du temps sur une longue difficulté. Limite de l’aperçu, une heure.

Pour reproduire les contrôles GPU dans un profil temporaire, exécuter `./ritsu-desktop.exe --self-test-workshop MAP SKIN NOUVEAU_DOSSIER` et ajouter éventuellement `--dx12`. Le dossier de sortie doit être inexistant. Les captures peuvent contenir des médias privés. Pour inclure les contrôles WhiteCat dans les tests Cargo, définir `RITSU_TEST_WHITECAT` et `RITSU_TEST_SKIN` vers le dossier WhiteCat 2.1 new-lite original.

## État du portage

Le terrain reprend le style Argon avec fonds PNG/JPEG locaux assombris, couleurs de combo, animations des jugements, traînée, indicateurs de précision, sliders et spinners. La musique pilote une horloge interpolée via rodio. Les sons normal-hitnormal, normal-hitwhistle, normal-hitfinish et normal-hitclap du dossier peuvent remplacer les quatre effets intégrés.

Le score standardisé tient compte de la précision pondérée, du combo, des ticks, des fins de sliders et des bonus. Les fichiers v2 utilisent ce barème. Les scores et replays v1 restent intacts et ne sont plus affichés. Sous Windows en partie au premier plan, un thread Raw Input reçoit le clavier et la souris. Les événements sont replacés sur l’horloge audio puis traités dans l’ordre avec une simulation au pas de 1 ms entre les changements. Un thread de simulation traite les entrées natives et lance les effets entre deux images. La boucle graphique et la simulation synchronisent leur accès à la partie. Les replays sont avancés depuis la boucle graphique. Si la capture native est indisponible, le chemin egui conserve une précision à l’image. Le jeu reste en standard sans mods. La parité complète avec le client C#, les PP, les replays .osr, et les archives .osz restent à réaliser.

## Vérifier

~~~powershell
cargo fmt --all -- --check
cargo clippy --release --workspace --all-targets --locked -- -D warnings
cargo test --release --workspace --locked
cargo run --release --locked -p ritsu-desktop -- --self-test
~~~

Ajouter un chemin de skin après `--self-test` pour vérifier son chargement. Utiliser `--self-test-fail` à la place pour laisser passer les notes et vérifier le redémarrage. Le test standard ouvre une fenêtre avec son, utilise un profil temporaire, injecte des entrées, vérifie les dix redémarrages et compare les jugements de Pulse avec la relecture. Il écrit des captures PNG du jeu dans le dossier temporaire du système. Aucun accès aux scores de l’installation classique.

Pour vérifier la liaison avec un profil temporaire, exécuter `./builds/Ritsu-Windows/ritsu-desktop.exe --self-test-lazer "$env:APPDATA/osu"` après la création du paquet. Ce test analyse toutes les difficultés standard référencées, lance un morceau, puis vérifie la mise à jour, la réouverture et la déconnexion.

### Comparaison objet par objet

Depuis le dépôt, avec les DLL de référence compilées (voir docs/status.md), exécuter `./tools/compare.ps1`. Le script teste trois difficultés sur quatre séquences générées. Pour une partie enregistrée dans le profil Rust, utiliser `./tools/compare.ps1 -Map 'chemin/vers/map.osu' -Trace 'chemin/vers/v2-….json'`. Le chemin du fichier sans extension de lazer est accepté. Le contenu de la map doit correspondre au replay v2.

Les deux moteurs reçoivent les mêmes événements. L’adaptateur C# sans fenêtre s’appuie sur les DLL Ritsu pour les trajectoires, fenêtres de frappe, rotations, score et santé. Il simule lui-même le routage des touches et le suivi. Un écart donne l’objet, son sous-index (0 pour une tête, un cercle ou un spinner), le jugement, le temps, la vie et le score. Le script échoue si une différence est détectée. Les limites de cet essai sont détaillées dans le suivi.

`./builds/Ritsu-Windows/ritsu-desktop.exe --self-test-live` vérifie les paramètres et une interruption volontaire du rendu avec un profil temporaire. Garder la fenêtre au premier plan.

[Suivi des vérifications](docs/status.md) · [Plan approuvé](docs/ritsu-rust-mvp.md) · [Plan général](docs/ritsu-rust.md)

### Mesure reproductible sous Windows

Depuis le dossier du jeu, lancer `./ritsu-desktop.exe --bench` pour la démo, ou `./ritsu-desktop.exe --bench "chemin du skin" "$env:APPDATA\osu" "titre difficulté"` dans PowerShell. Le dernier argument filtre une partie du titre et de la difficulté concaténés. Sans filtre, la difficulté de plus forte densité moyenne est choisie.

Le test utilise un profil temporaire, une visée synthétique, une vie rétablie en continu et le son à zéro. Il mesure jusqu’à 20 secondes en plein écran à 1 000 FPS sans VSync. Échap arrête le test. La sortie d’erreur indique par seconde les FPS de la boucle, les intervalles médian et p99, l’attente moyenne du limiteur et le temps moyen du rappel CPU hors présentation. Le test ne mesure ni les images effectivement affichées par la dalle ni la latence physique.

Pour contrôler visuellement un virage et un croisement, lancer `./ritsu-desktop.exe --self-test "chemin du skin" --curve`. Sans skin, utiliser `./ritsu-desktop.exe --self-test --curve`. Le test modifie seulement la copie temporaire de Pulse et écrit ses captures dans le dossier temporaire Windows.

## Crédits

Le logo et le fond Silk proviennent du client C# de Ritsu. [Crédits et licence du menu](crates/client/assets/menu/LICENCE.txt).

Références de conception et règles issues du travail de ppy, osu!framework, du fork Torii et de Ritsu. Voir [la licence de la référence](docs/LICENCE-ppy.txt). Le morceau de démonstration et ses sons sont générés localement. Les dépendances et leurs versions sont répertoriées dans Cargo.lock. Vérifier les licences et mentions de chaque dépendance avant toute distribution publique.
