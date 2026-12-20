# Ritsu Rust

Prototype desktop hors ligne, Windows x64. Le nouveau dépôt démarre à la racine du workspace Cargo. Le client C# de référence reste dans [ritsuniverse/ritsu](https://github.com/ritsuniverse/ritsu/tree/e38ee37b38b45aadd377b3f3dcade9ceedd066ae).

## Jouer

Avec Rust stable MSVC et les outils de compilation Visual Studio installés, exécuter `cargo run --locked --release -p ritsu-desktop`. Le binaire Windows se trouve dans `target/release/ritsu-desktop.exe`. Une sortie audio et un pilote graphique compatible wgpu sont nécessaires.

Trois difficultés originales de First Light sont fournies. Warmup propose des cercles, Turns des sliders et Pulse une partie mixte de 16 objets. Sélectionner une ligne et appuyer sur Entrée. Viser à la souris, jouer avec Z et X ou les deux boutons de souris, maintenir sur les sliders et tourner en maintenant sur les spinners. Échap met en pause et R recommence. Watch replay relit la dernière partie terminée.

Open folder lit des fichiers .osu standard extraits et leur audio local MP3, WAV ou Ogg Vorbis. Utiliser un petit dossier de confiance. Analyse synchrone jusqu’à cinq niveaux. Un chemin de dossier peut aussi être passé comme premier argument. Les données propres au prototype sont dans `%LOCALAPPDATA%/RitsuRust/local-001`. Ce profil neuf conserve le dossier choisi, le meilleur score et le dernier replay interne de chaque difficulté. Les fichiers sources restent en lecture seule.

## État du portage

Le terrain reprend le style Argon avec fonds PNG/JPEG locaux assombris, couleurs de combo, animations des jugements, traînée, indicateurs de précision, sliders et spinners. La musique pilote une horloge interpolée via rodio. Les sons normal-hitnormal, normal-hitwhistle, normal-hitfinish et normal-hitclap du dossier peuvent remplacer les quatre effets intégrés.

Le score standardisé tient compte de la précision pondérée, du combo, des ticks, des fins de sliders et des bonus. Les fichiers v2 utilisent ce barème. Les scores et replays v1 restent intacts et ne sont plus affichés. Les entrées restent regroupées par image, la simulation progresse par pas de 1 ms et à chaque changement enregistré. Le jeu reste en standard sans mods, sans santé ni échec. La parité complète avec le client C#, les PP, les replays .osr, les skins importés, les archives .osz et la liaison Realm restent à réaliser.

## Vérifier

~~~powershell
cargo fmt --all -- --check
cargo clippy --release --workspace --all-targets --locked -- -D warnings
cargo test --release --workspace --locked
cargo run --release --locked -p ritsu-desktop -- --self-test
~~~

Le dernier test ouvre une fenêtre avec son, utilise un profil temporaire, injecte des entrées, vérifie les dix redémarrages et compare les jugements de Pulse avec la relecture. Il écrit des captures PNG du jeu dans le dossier temporaire du système. Aucun accès aux scores de l’installation classique.

[Suivi des vérifications](docs/status.md) · [Plan approuvé](docs/ritsu-rust-mvp.md) · [Plan général](docs/ritsu-rust.md)

## Crédits

Références de conception et règles issues du travail de ppy, osu!framework, du fork Torii et de Ritsu. Voir [la licence de la référence](docs/LICENCE-ppy.txt). Le morceau de démonstration et ses sons sont générés localement. Les dépendances et leurs versions sont répertoriées dans Cargo.lock. Vérifier les licences et mentions de chaque dépendance avant toute distribution publique.
