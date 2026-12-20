# Portage Rust · suivi

> Auteur : codex · 2026-12-20

Le plan à trois a été validé. Le dépôt indépendant remplace l’ancienne branche codex/ritsu-rust. Source C# e38ee37b38, framework Torii 25e68d530, ressources 2a516e45b. Bootstrap.ps1 a confirmé les révisions. Le build Rust est autonome.

| Lot | Responsable | Résultat observé |
| --- | --- | --- |
| Socle et simulation | Codex | Workspace, parsing, jugement, replay et sauvegarde locale. Tests des bornes OD5, second bouton, erreur de lecture et relecture à plusieurs cadences |
| Framework | Sol 6.2 medium | wgpu via eframe/winit, audio WAV et MP3. Exemple MP3 de 120 images, p99 des intervalles de mise à jour 16,22 ms sur cette machine |
| Client | Sol 6.2 medium | Sélection, rendu de jeu, pause et résultats. Deux tests egui, dont les quatre écrans |
| Intégration | Codex | Release Windows, formatage, lint et cinq tests validés. Test graphique automatisé, pause, reprise, dix retries puis 16 jugements à 300, combo 16 et 6 240 points. Mêmes jugements et score après reconstruction du profil et relecture |

La démo automatisée emploie la souris simulée et recrée l'application dans le même processus. Le p99 de l’exemple ne mesure ni la latence physique ni le coût d’une partie complète. Les captures n'ont pas valeur de validation du design par Nathan.

## À vérifier ensuite

- Contrôler les entrées physiques, le sélecteur de dossier natif, la perte de focus et la relance complète sur plusieurs bibliothèques et sorties audio.
- Construire le comparateur de traces C# pour les trois difficultés et les cas limites de sliders. Établir la parité des sous-jugements et du score avant toute comparaison inter-clients.
- Mesurer la dérive de l’horloge et l’attente GPU. Comparer SDL3 à la solution de départ et sortir les scans de bibliothèque du thread de rendu.
- Élargir le corpus de replays et contrôler les licences de distribution avant de publier une version.
