# Ritsu Rust

Prototype desktop hors ligne, Windows x64. Le nouveau dépôt démarre à la racine du workspace Cargo. Le client C# de référence reste dans [ritsuniverse/ritsu](https://github.com/ritsuniverse/ritsu/tree/e38ee37b38b45aadd377b3f3dcade9ceedd066ae).

## Jouer

Avec Rust stable MSVC et les outils de compilation Visual Studio installés, exécuter `cargo run --locked --release -p ritsu-desktop`. Le binaire Windows se trouve dans `target/release/ritsu-desktop.exe`. Une sortie audio et un pilote graphique compatible wgpu sont nécessaires.

Trois difficultés originales de First Light sont fournies. Warmup propose des cercles, Turns des sliders et Pulse une partie mixte de 16 objets. Sélectionner une ligne et appuyer sur Entrée. Viser à la souris, jouer avec Z et X ou les deux boutons de souris, maintenir sur les sliders et tourner en maintenant sur les spinners. Échap met en pause et R recommence. Watch replay relit la dernière partie terminée.

Open folder lit des fichiers .osu standard extraits et leur audio local MP3, WAV ou Ogg Vorbis. Utiliser un petit dossier de confiance. Analyse synchrone jusqu’à cinq niveaux. Un chemin de dossier peut aussi être passé comme premier argument. Les données propres au prototype sont dans `%LOCALAPPDATA%/RitsuRust/local-001`. Ce profil neuf conserve le dossier choisi, le meilleur score et le dernier replay interne de chaque difficulté. Les fichiers sources restent en lecture seule.

## Lier osu!lazer sous Windows

Extraire tout le ZIP en gardant le sous-dossier `lazer` à côté de `ritsu-desktop.exe`. Depuis les sources, exécuter `./tools/package-windows.ps1` avec le SDK .NET prenant en charge net8.0 pour produire le paquet et installer le lecteur dans `target/release/lazer`. Le jeu local fonctionne aussi sans lecteur.

Dans Song select, choisir **Link osu!lazer**, sélectionner le dossier proposé ou indiquer la racine contenant `client.realm` et `files`, puis confirmer avec **Link read-only**. Le jeu détecte `%APPDATA%/osu` et consulte le chemin FullPath de storage.ini. **Manage** permet de relire la liste après un import ou de se déconnecter et retrouver sa bibliothèque locale. Un dossier extrait passé en argument au lancement prend temporairement la priorité.

Le lecteur .NET autonome utilise Realm en lecture seule et transmet les métadonnées au client Rust en arrière-plan. Les difficultés standard visibles disposant de leur fichier et de leur audio sont prises en compte. Les fichiers restent dans l’installation partagée. Ritsu Rust n’importe ni comptes, ni scores, ni replays de cette installation. Le profil Rust conserve le chemin dans `lazer.txt` et réutilise ses propres scores pour les fichiers .osu identiques. Une modification côté lazer peut rendre une difficulté indisponible. Actualiser la liste dans ce cas.

## Skin et partie

Dans la sélection de difficulté, ouvrir **Skin** puis **Choose skin folder** pour un dossier extrait ou **Choose .osk archive** pour un fichier .osk ou .zip. Le client lit directement la source sans l’extraire sur disque. Le chemin est mémorisé dans `skin.txt` dans le profil Rust. Garder la source à cet emplacement. **Use built-in Argon** rétablit le rendu intégré. Si le skin devient indisponible au démarrage, le client le signale et revient au rendu intégré.

Le lecteur prend en charge une partie du format legacy standard, notamment les images PNG et @2x, les couleurs de combo, les chiffres, les cercles, les sliders, le curseur et les jugements. Certaines animations ou options peuvent différer. Pour les quatre effets normal-hit*, la map a priorité sur le skin, puis le jeu utilise ses sons intégrés. Les réglages de l’atelier Ritsu et la base Realm ne sont pas importés.

La barre de vie suit la difficulté HP de la map. Les pauses de la map interrompent la perte de vie. Un échec arrête la partie et conserve le meilleur score et le dernier replay terminé. Les anciens replays v2 peuvent encore se lire jusqu’au bout.

## État du portage

Le terrain reprend le style Argon avec fonds PNG/JPEG locaux assombris, couleurs de combo, animations des jugements, traînée, indicateurs de précision, sliders et spinners. La musique pilote une horloge interpolée via rodio. Les sons normal-hitnormal, normal-hitwhistle, normal-hitfinish et normal-hitclap du dossier peuvent remplacer les quatre effets intégrés.

Le score standardisé tient compte de la précision pondérée, du combo, des ticks, des fins de sliders et des bonus. Les fichiers v2 utilisent ce barème. Les scores et replays v1 restent intacts et ne sont plus affichés. Sous Windows en partie au premier plan, un thread Raw Input reçoit le clavier et la souris. Les événements sont replacés sur l’horloge audio puis traités dans l’ordre avec une simulation au pas de 1 ms entre les changements. Le rendu et le déclenchement audio des jugements restent liés aux mises à jour de la fenêtre. Si la capture native est indisponible, le chemin egui conserve une précision à l’image. Le jeu reste en standard sans mods. La parité complète avec le client C#, les PP, les replays .osr, et les archives .osz restent à réaliser.

## Vérifier

~~~powershell
cargo fmt --all -- --check
cargo clippy --release --workspace --all-targets --locked -- -D warnings
cargo test --release --workspace --locked
cargo run --release --locked -p ritsu-desktop -- --self-test
~~~

Ajouter un chemin de skin après `--self-test` pour vérifier son chargement. Utiliser `--self-test-fail` à la place pour laisser passer les notes et vérifier le redémarrage. Le test standard ouvre une fenêtre avec son, utilise un profil temporaire, injecte des entrées, vérifie les dix redémarrages et compare les jugements de Pulse avec la relecture. Il écrit des captures PNG du jeu dans le dossier temporaire du système. Aucun accès aux scores de l’installation classique.

Pour vérifier la liaison avec un profil temporaire, exécuter `./target/Ritsu-Windows/ritsu-desktop.exe --self-test-lazer "$env:APPDATA/osu"` après la création du paquet. Ce test analyse toutes les difficultés standard référencées, lance un morceau, puis vérifie la mise à jour, la réouverture et la déconnexion.

[Suivi des vérifications](docs/status.md) · [Plan approuvé](docs/ritsu-rust-mvp.md) · [Plan général](docs/ritsu-rust.md)

## Crédits

Références de conception et règles issues du travail de ppy, osu!framework, du fork Torii et de Ritsu. Voir [la licence de la référence](docs/LICENCE-ppy.txt). Le morceau de démonstration et ses sons sont générés localement. Les dépendances et leurs versions sont répertoriées dans Cargo.lock. Vérifier les licences et mentions de chaque dépendance avant toute distribution publique.
