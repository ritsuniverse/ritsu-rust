# Ritsu Rust · 3.10.3 osu!mania

> Auteur · codex · 2026-12-23 · branche locale feat/mania

## Parcours et données

Depuis Song Select, utiliser l’icône des colonnes de la barre Lazer, la première ligne du menu des modes Stable ou le bouton osu!mania des options. La recherche combine les mots du titre, de l’artiste et de la difficulté. « Native » et « Convert » permettent aussi de filtrer la liste. La sélection charge la musique en arrière-plan et lance la préécoute au temps indiqué par la map.

- Une bibliothèque lazer liée reste en lecture seule. Le lecteur interroge le schéma Realm en mode dynamique avec `--mania` et résout les médias par leur hash. Le dossier local et les archives déposées sur le sélecteur principal utilisent le même contrôle du mode. Un .osu est ouvert sur place pour la session. Un .osz est extrait dans les téléchargements du profil. Une source exclusivement native laisse la démo disponible en standard.
- Les affectations sont conservées dans `mania-keys.json` par profil et nombre total de touches. Cliquer sur une touche puis appuyer sur sa remplaçante, ou utiliser **Reset this layout**. Échap est réservé. Les dispositions courantes suivent les générateurs de variantes du C#. Les deux scènes de Dual Stages partagent le réglage de la disposition simple de même largeur totale. Au-delà de dix touches natives, les deux groupes sont égaux, avec troncature des nombres impairs. Limite de 18 colonnes jouables.
- **Play** démarre avec un décompte audio. Échap et la perte de focus mettent en pause. Les touches sont relâchées dans la simulation, ce qui peut rompre une tenue. Réappuyer après la reprise. **Retry** recommence, **Back** quitte. Les entrées Windows sont capturées indépendamment du rendu et datées par interpolation sur l’horloge audio. Le traitement et les sons sont déclenchés lors du rendu suivant. Le repli egui est dépendant de la cadence.
- Mods NF, EZ, HR, HD, FI, FL, SD, PF, DT, HT, NC et MR. Sur les conversions, sélection automatique ou 1K à 9K, avec DS facultatif. HD, FI et FL sont des approximations visuelles. Le rendu utilise des barres, une vitesse de défilement fixe et des sons simples. NC change la vitesse et la hauteur du son. Pas de reproduction complète des skins ou des sons par objet.
- Chaque fin de partie locale crée un fichier .rmn dans `mania-v1/<BLAKE3 de la difficulté>/` du profil, échecs compris. Le fichier contient les résultats, le nombre de touches, les mods et les transitions horodatées en f64 avec masque u32. Les PP locaux de rosu-pp sont réservés aux parties réussies. Aucun ajout aux statistiques standard ni au Ranked.
- **Watch** et **Watch replay** relisent sans écrire. Les flèches déplacent de cinq secondes, avec reconstruction depuis le début. Sur la difficulté choisie, **Open .osr / .orr** lit un replay et **Export** crée un nouveau fichier. Le dépôt sur le sélecteur principal recherche le MD5. OSR et ORR transportent les masques par MouseX, arrondissent les temps à la milliseconde et déduisent le nombre de touches de la map et des mods. Une frontière de jugement peut donc changer. Les réglages de mods personnalisés ne sont pas pris en charge.

## Validation du 23 décembre

- Compilation Release du client et publication du lecteur autonome Windows x64 dans `target/release/lazer`. Le workspace Release compte 482 tests réussis, 11 ignorés par défaut. Les tests incluent un dossier uniquement Mania, un OSZ natif, les médias par hash, le masque 18K, l’historique isolé, OSR et ORR, la pause et la perte de focus. Un test egui à 640 × 360 utilise une horloge silencieuse, un accord et une tenue, atteint les résultats, puis vérifie qu’une relecture après recherche ne double pas le score.
- Test ignoré `mania_local_corpus` exécuté séparément sur un profil temporaire. Les 13 difficultés liées ont livré 4 012 accords simultanés et 3 004 tenues, comptés une fois sans mods. Audio décodé pour chaque difficulté. Les 169 parcours synthétiques (13 configurations par carte) terminent sans échec. Après écriture, lecture et recherche à mi-parcours, les six jugements, le score, le combo maximal, la précision, les PP et le statut sont identiques.
- Formatage du workspace et contrôle du diff réussis. Clippy Release sur toutes les cibles termine avec sept avertissements dans trois fichiers inchangés, `difficulty/cache.rs`, `difficulty.rs` et `taiko_scores.rs`. Le contrôle strict avec `-D warnings` reste donc bloqué. Aucun avertissement Mania après correction.
- Test graphique Windows DX12 de la capture 18K, deux cycles avec rétablissement des enregistrements Winit. Aucun essai de jeu au clavier physique, de latence, d’écoute en situation réelle ou de replay tiers. Le cas d’un Realm exclusivement Mania reste à vérifier sur installation réelle.
- Comparaison manuelle des formules de `ManiaHitWindows.cs`, `ManiaScoreProcessor.cs`, `ScoreProcessor.cs` et `ManiaScoreMultiplierCalculator.cs`. À OD 5, les écarts 0, 30, 60, 90, 120 et 150 ms donnent un de chaque jugement, 52,18579235 %, combo maximal 5, score 176 180. Les tests Rust vérifient également les fenêtres Perfect et Great pour NM, HR, EZ, DT et HT. Le client C# n’a pas été exécuté. La récupération de vie utilise un multiplicateur fixe de 1 au lieu du calcul de LegacyDrainingHealthProcessor. La parité des conversions, des tenues superposées, de la vie, des étoiles et des PP reste à établir.

### Reproduire sous PowerShell

```powershell
$env:CARGO_TARGET_DIR = "$PWD/target"
New-Item -ItemType Directory -Force target/tmp | Out-Null
$env:TEMP = $env:TMP = "$PWD/target/tmp"
dotnet publish tools/lazer/Ritsu.Lazer.csproj -c Release -r win-x64 --self-contained true -o target/release/lazer
cargo build --release --locked -p ritsu-desktop
cargo test --release --locked --workspace
$env:RITSU_MANIA_ROOT = "$env:APPDATA/osu"
cargo test --release --locked -p ritsu-desktop mania_local_corpus -- --ignored --nocapture
$env:WGPU_BACKEND = "dx12"
cargo run --release --locked -p ritsu-framework --example input_capture
```

## Historique de la préparation de la fusion avec Catch

Intégration locale effectuée en phase 3.11. Les étapes ci-dessous décrivent la branche avant intégration.

La copie a un historique indépendant. Base locale `74f08bd9bc7577ca2542c0cd70cfcb2dad634c7a`. Utiliser le diff depuis cette base pour identifier les ajouts. Aucun changement dans le dépôt Catch.

1. Reprendre les modules dédiés `crates/core/src/mania.rs`, `crates/contracts/src/mania_keys.rs`, `crates/desktop/src/mania_*.rs` et `crates/desktop/src/osr/mania.rs`. Conserver les changements du fork dans `vendor/rosu-pp/src/mania/{mod.rs,convert/mod.rs,convert/pattern.rs}` pour les notes, DS et le masque élargi.
2. Réunir les variantes de modes dans les `lib.rs` de core et contracts, puis les actions dans `client/src/{lib.rs,song_select.rs,topbar.rs,topbar/icons.rs}`. Vérifier l’ordre des boutons et l’espace disponible en fenêtre étroite.
3. Dans `desktop/src`, harmoniser `main.rs`, `loading.rs`, `files.rs`, `osr.rs`, `catalogue.rs`, `lazer.rs`, `library.rs` et `tools/lazer/Program.cs`. L’index commun `native_maps.rs` remplace le corps de `taiko_maps.rs`. Préserver le filtrage par mode, les archives mixtes et les dossiers natifs seuls. `taiko.rs` partage le dialogue d’ouverture.
4. Dans `framework/src`, conserver le masque u32 dans `input.rs`, `input/windows.rs`, les réglages dans `keyboard.rs` et la capture exclusive dans `lib.rs`. Le standard réduit le masque dans `desktop/src/live.rs`. Relancer `framework/examples/input_capture.rs`, republier le lecteur, vérifier les modes précédents et réunir README et docs/status.md.
