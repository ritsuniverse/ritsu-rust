# Contrôle des transformations Modosu

> Auteur : codex · 2026-12-23

La référence provient de Ritsu C# e38ee37b38, via FlatWorkingBeatmap.GetPlayableBeatmap et les mods du client. La difficulté synthétique sample.osu contient un changement de tempo, un stream avec changement de combo et quatre sliders dont une courbe et deux à répétitions. Aucun audio requis.

La référence contient 169 objets pour huit variantes. HST utilise une longueur minimale de six, NL ses trois conversions, RSL inverse les sliders simples, SA multiplie les espacements par 1,5, SOT passe de 0,8 à 1,2 et CG utilise les valeurs par défaut. Chaque ligne donne la variante, le type, le début et la fin en ms, les coordonnées de la tête après empilement et le numéro dans le combo.

Le test compare le type, le nombre, l’ordre et la numérotation des objets. La tolérance absolue sur les temps et coordonnées est de 0,001. Les points intermédiaires, les samples, les scores, les PP, les options avancées de CG et les motifs aléatoires restent hors de ce contrôle.

La transformation Rust v2 oriente le saut suivant un slider depuis sa fin déplacée pour SA et SOT. Elle évite aussi de décaler les carrés de CG par empilement. Trois positions historiques contrôlent la lecture v1.

Depuis la racine Rust, lancer le test autonome avec Cargo. Pour régénérer expected.txt, utiliser .NET 11 et le build Debug du dépôt C# voisin, ou définir RitsuBin vers le dossier des assemblies.

```powershell
cargo test --release --locked -p ritsu-core --test modosu
Push-Location tools/modosu-parity
dotnet run -c Release
Pop-Location
git diff -- tools/modosu-parity/expected.txt
cargo test --release --locked -p ritsu-core --test modosu
```
