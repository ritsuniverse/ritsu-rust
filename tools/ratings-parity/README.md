# Max PP · Contrôle du calcul et du précalcul

> Auteur : codex · 2026-12-23

## Phase 3.9.6 · Un miss et un sliderbreak

Sur 359 difficultés × 36 variantes, à la moitié du combo maximal arrondie vers le bas, les 12 888 valeurs finies avec un miss concordent (écart maximal 4,55 × 10⁻¹³ PP). Une difficulté à deux cercles produit 36 NaN des deux côtés. Le contrôle strict les refuse. Avec l’option explicite ci-dessous, le rapport les liste séparément et refuse toute divergence.

Le second scénario manque un grand tick et réussit les fins de sliders. Il couvre 12 348 variantes avec ticks (écart maximal 5,46 × 10⁻¹² PP sur la grille). Les 576 autres reprennent le score parfait. Ces états synthétiques vérifient le calcul des PP indépendamment des jugements en jeu. Ils ne mesurent ni les fins ratées ni les ruptures multiples.

Après génération des exports C# et desktop ci-dessous, lancer cette comparaison.

```powershell
python tools/ratings-parity/compare.py "$out/reference.tsv" "$out/batch.tsv" --breaks --allow-undefined-miss --tolerance 1e-6
```

## Phase 3.9.5 · Ritsu 20261109

Le calculateur osu!standard local suit le client C# e38ee37b38. Le numéro 4.0.1 désigne la base du fork. Les calculs ont changé depuis cette version publiée. La première commande Python de la section de reproduction permet de mesurer le changement de formule. La seconde valide la parité avec Ritsu C# à 10⁻⁶ en valeur absolue, avec égalité exacte des combos.

### Résultats sur 359 difficultés

Les 36 combinaisons par difficulté couvrent les trois vitesses, les trois variantes de statistiques et quatre états de visibilité. Pour chaque couple, le jeu parfait et une partie avec un seul jugement à 100 gardent tous les ticks, toutes les fins de sliders et le combo complet. La précision du second cas utilise les poids lazer de 300, 150 et 30 pour les objets, fins de sliders et grands ticks.

| Mesure | Dans la tolérance | Écart maximal absolu |
|---|---:|---:|
| Étoiles | 12 924 / 12 924 | 3,56 × 10⁻¹⁵ |
| Combo maximum | 12 924 / 12 924 | 0 |
| PP maximum | 12 924 / 12 924 | 9,10 × 10⁻¹³ |
| PP avec un jugement à 100 | 12 924 / 12 924 | 1,82 × 10⁻¹² |

Les valeurs individuelles d’Aim, Speed, Reading et Flashlight et les composantes PP exportées passent également. Les attributs Rust individuels et groupés sont identiques sur les 12 924 cas. Ce contrôle ne couvre pas les scores avec misses, les sliderbreaks, les transformations Modosu, les autres modes ou les PP officiels en ligne.

### Temps de calcul

Médianes de trois passages sur i7-11800H avec quatre threads et rotation de l’ordre des exécutables. Les temps en ms comprennent les workers, les fichiers de difficulté et le cache RDC. Les fichiers sources sont lus avant le chronométrage pour établir les identifiants. Le premier calcul part d’un cache RDC vide. La relecture est la deuxième réouverture du même cache. Ce test ne mesure ni les FPS ni le temps de démarrage du client.

| Variantes | 3.9.4 | 3.9.5 individuelle | 3.9.5 groupée | Relecture 3.9.4 | Relecture 3.9.5 |
|---|---:|---:|---:|---:|---:|
| NM | 228,52 | 307,35 | — | 57,42 | 61,36 |
| 8 | 462,64 | 1 814,80 | 1 007,96 | 58,74 | 55,70 |
| 36 | 1 003,03 | 7 820,69 | 2 091,59 | 61,00 | 60,04 |

Les nouvelles formules augmentent le temps de construction. À formule identique, la mutualisation accélère la grille de 8 d’un facteur 1,80 et celle de 36 d’un facteur 3,74. Voir [les mesures brutes](measurements-395.csv).

Pour reproduire, conserver hors de target l’exécutable de test de chaque révision indiqué par `cargo test --release --locked -p ritsu-desktop --no-run`. Utiliser le même manifeste, fermer les tâches lourdes puis lancer la commande suivante.

```powershell
./tools/ratings-parity/benchmark.ps1 -Previous $oldTestExe -Current $newTestExe -Manifest $env:RITSU_RATINGS_FILES -Workers 4 -Rounds 3
```

Le mode scalar appartient au banc de test. Il partage le parsing entre variantes mais appelle le calculateur de difficulté séparément pour chacune.

## Reproduire les trois exports

Depuis la racine du dépôt Rust, utiliser un manifeste UTF-8 privé, un chemin absolu de difficulté osu!standard par ligne. Conserver exactement le même ordre et les mêmes fichiers pendant les trois passages. Les identifiants du TSV correspondent aux numéros de ligne à partir de zéro. Ne pas publier le manifeste.

Le projet .NET 11 fait référence au build Debug du client voisin. Pour tester une autre compilation, régler RitsuBin sur le répertoire contenant osu.Game.dll et les autres assemblies de ce client. L'outil C# utilise un score parfait et le calcul individuel de chaque combinaison. Les trois exporteurs refusent d'écraser un TSV existant.

```powershell
$env:RITSU_RATINGS_FILES = (Resolve-Path ./maps.txt).Path
$out = (New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid()))).FullName
dotnet run --project tools/ratings-parity -c Release -- $env:RITSU_RATINGS_FILES "$out/reference.tsv"
$env:RITSU_RATINGS_TSV = "$out/upstream.tsv"
cargo test --release --manifest-path vendor/rosu-pp/Cargo.toml --target-dir "$out/upstream" --test export -- --ignored
$env:RITSU_RATINGS_TSV = "$out/batch.tsv"
cargo test --release --locked -p ritsu-desktop export_rating_grid -- --ignored
python tools/ratings-parity/compare.py "$out/upstream.tsv" "$out/batch.tsv"
python tools/ratings-parity/compare.py "$out/reference.tsv" "$out/batch.tsv" --detailed --tolerance 1e-6
```
