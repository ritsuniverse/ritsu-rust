# Capture de référence C# sous Windows x64

Depuis la racine Rust, avec .NET 11 et les DLL de Ritsu déjà compilées dans le dépôt voisin.

```powershell
dotnet build tools/reference-capture -c Release
dotnet tools/reference-capture/bin/Release/net11.0/ReferenceCapture.dll $osz $osk $sortie $ffmpeg
```

Le projet accepte `-p:RitsuBin=...` pour préciser le dossier des DLL. Utiliser une archive locale contenant une seule difficulté osu! standard, un skin local, un dossier de sortie inexistant et le chemin de ffmpeg avec libx264. Ne pas redimensionner la fenêtre. Chaque exécution conserve ses copies des archives et son profil isolé sous le dossier de sortie. Le framework conserve ses réglages de fenêtre et journaux dans le dossier portable du harnais. Ne lancer qu’une instance à la fois.

Le harnais charge OsuGame directement, reprend le chargement de Ritsu.Validation et génère le replay Autoplay de SoloSongSelect. Il demande une fenêtre de 1280 × 720, coupe le son et masque le fond, les vidéos, les storyboards et les skins de map. Les images proviennent uniquement du rendu du jeu via TakeScreenshotAsync.

- `gameplay.mp4` contient le gameplay muet à 30 images/s dès 0 ms sur l’horloge de jeu. La capture s’arrête au passage aux résultats. FFmpeg redimensionne vers 1280 × 720 si nécessaire.
- `timeline.csv` indique l’indice de chaque image, son temps vidéo et le temps de jeu au moment de la demande de capture. Si la capture a du retard, la nouvelle image remplit également les intervalles manqués (`duplicate=1`). Le temps de demande peut précéder le rendu réel de quelques images. Cette vidéo sert à la comparaison visuelle, pas à une mesure de latence ou de performances.

## Comparer les rendus

Créer une capture C# comme indiqué ci-dessus. Copier son `gameplay.mp4` sous le nom `CSharp.mp4` à côté d’une copie de `compare.html`. Dans le même dossier, générer la seconde vidéo avec le client Rust de cette révision. Utiliser le même fichier .osu que dans le .osz ou le fichier sans extension correspondant de lazer.

```powershell
./target/release/ritsu-desktop.exe --capture-replay $map $osk "$sortie/Rust.mp4" $ffmpeg
```

Ouvrir la copie de `compare.html` dans le navigateur. Les deux sources sont muettes. La capture Rust avance de 1/30 s après chaque lecture de la fenêtre à 1 280 × 720, avec un écran à 100 % de mise à l’échelle. Le profil temporaire ne reçoit aucun score. Échap interrompt la capture et peut laisser un fichier incomplet.

Pour comparer les géométries, utiliser la superposition et le pas image par image. Les deux vidéos partagent la chronologie de la difficulté. Le mouvement d’Autoplay C# et la visée synthétique Rust ne sont pas identiques. Les replays déterministes communs aux deux API Rust relèvent de la commande `--compare-renderers`, qui ne fait aucune capture vidéo.

Conserver les archives, profils, CSV et vidéos localement dans `target/`. Ne diffuser que le code et la documentation.
