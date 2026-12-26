# Ritsu Rust

## Contexte partagé

Projet ai-workspace : `ritsu` → lire `$AI_WORKSPACE/projects/ritsu/project.md` et les dernières sessions avant de commencer.

- Le workspace Cargo se trouve à la racine. Lire README.md, docs/status.md et docs/ritsu-rust-mvp.md. Les deux plans proviennent de l’ancienne branche. Les chemins rust/ y désignent désormais la racine.
- Client C# de référence dans le dépôt voisin ritsu, base e38ee37b38. C’est un client à part, avec ses propres versions. Conserver les crédits et licences.
- Pour une interface Rust, utiliser [ritsu-framework](.agents/skills/ritsu-framework/SKILL.md) pour les composants et le routage. Garder [ritsu-ui](.agents/skills/ritsu-ui/SKILL.md) comme référence visuelle et y ajouter ce que Nathan valide. Actualiser le guide Rust quand une API partagée ou un exemple de référence change.
- Préserver le fonctionnement hors ligne, les données sources en lecture seule et les profils Ritsu neufs. Aucune migration implicite, télémétrie, authentification ou soumission.
- Séparer la simulation des entrées/sorties. contracts expose les types communs. core porte les règles, framework gère la plateforme, l’audio et les composants visuels sans donnée de jeu, client construit les écrans et les composants propres au jeu, desktop assemble et persiste.
- Valider les évolutions avec les commandes du README et consigner les limites observées. Ne pas annoncer de parité avec un autre client avant contrôle.
- Tenir [ROADMAP.md](ROADMAP.md) et [CHANGELOG.md](CHANGELOG.md) à jour avec le code, en anglais, sans annoncer ce qui n’est pas fait. Le numéro de version n’est écrit que dans `[workspace.package]` de Cargo.toml. Suivre [changelog-versioning](.agents/skills/changelog-versioning/SKILL.md). Une étape augmente le dernier chiffre, 0.5.0 est la première sortie publique.
