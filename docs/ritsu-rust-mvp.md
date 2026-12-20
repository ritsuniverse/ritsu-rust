# Ritsu Rust · plan d’exécution du MVP à trois

> Auteur : codex · 2026-12-20 · Plan validé par Nathan · [État des travaux](status.md)
> Dépôt ritsuniverse/ritsu-rust, branche main · base feat/mod-badges @ e38ee37b38 · [Plan général](ritsu-rust.md)

## Décision proposée

Faire jouer une vraie difficulté locale dès la première intégration interactive. Utiliser le même morceau du premier test jusqu’à la démo finale. Conserver le client C# du worktree comme référence visuelle et fonctionnelle. Porter les concepts de composants et de rendu d’osu!framework, reprendre les idées de synchronisation de Torii et laisser le moteur Rust s’en détacher à mesure que le jeu en a besoin.

Ce plan raccourcit les lots 0 à 2 du plan général. Après accord, il fixe l’ordre d’exécution du MVP. Le premier résultat jouable passe avant le comparatif de deux moteurs graphiques, le lecteur Realm, le menu complet et l’inventaire exhaustif du client.

## La démo à valider

Sur Windows x64, lancer Ritsu Rust hors ligne, choisir un dossier local de beatmaps extraites, sélectionner une difficulté standard NM, jouer avec le curseur et deux touches, mettre en pause, recommencer, terminer, consulter ses résultats puis relire la partie après redémarrage.

| Étape | Inclus | Limite assumée |
| --- | --- | --- |
| Premier test jouable | Petite map .osu originale, audio de test, cercles, approche, deux touches, hit/miss, combo, retry | Sert à intégrer les trois contributions. Insuffisant pour déclarer le MVP terminé |
| MVP à livrer | Sélection locale simplifiée, musique et hitsounds, cercles, sliders avec répétitions et ticks, spinners, HUD, pause, retry, résultats, meilleur score local, replay | Un mode standard NM, skin intégré simplifié, une sortie audio testée, MP3 et WAV prioritaires |
| Suite | .osz, liaison directe lazer, .osr interopérable, skins importés, PP, profils multiples, mods, badges, ateliers, autres modes et catalogue | Conserver ces objectifs dans le plan général |

Le premier profil local démarre à zéro avec un identifiant stable. Le replay MVP est un journal interne versionné. Afficher explicitement tout format ou objet non pris en charge. Ne jamais ignorer un objet pour produire un faux résultat complet. Aucun score de test ne rejoint les données du client classique. Aucun compte, réseau applicatif, envoi ou télémétrie.

## Équipe et propriété des fichiers

Deux sous-agents exactement, chacun **gpt-6.2-sol**, effort **medium**, contexte indépendant et consigne ciblée. Les démarrer uniquement après validation, sans délégation supplémentaire. Garder les mêmes agents pour les corrections. Recréer un rôle avec le même modèle et un résumé de reprise uniquement si nécessaire.

| Responsable | Écrit dans le futur workspace rust/ | Livrables |
| --- | --- | --- |
| Orchestrateur Codex | Cargo.toml, Cargo.lock, crates/core, crates/contracts, crates/desktop, fixtures, tests d’intégration, scripts et suivi | Contrats, parser .osu, simulation et scoring NM, replay déterministe, exécutable, intégration et validation |
| Sol A · Framework | crates/framework, ses exemples et tests | Fenêtre SDL3, entrées horodatées, audio, horloge, rendu wgpu, texte, sprites, tracés, masques et mesures minimales |
| Sol B · Client | crates/client, ses ressources et tests | Sélection de dossier et difficultés, écrans Ritsu, présentation des objets et HUD, commandes, pause, résultats, profil et stockage local |

Les trois travaillent à la racine du dépôt indépendant C:/Users/natha/ritsu-rust. Les chemins rust/ du plan désignent cette racine. Seul l’orchestrateur intègre et commit les chemins relus. Chaque agent possède son manifeste de crate, les dépendances communes passent par l’orchestrateur. Utiliser des dossiers de compilation distincts si Cargo bloque en parallèle. Aucun nettoyage global, aucune édition du client C#, des dépendances Torii ou des 33 chemins déjà signalés par Git. Vérifier la base et la liste des fichiers modifiés au démarrage.

## Contrat qui permet de travailler simultanément

L’orchestrateur publie avant le premier lot un squelette compilable, des types simples et une scène de référence avec valeurs déterministes. Dépendances à sens unique vers contracts. Desktop assemble les trois modules. Aucun type SDL ou wgpu dans le client ou le moteur de règles.

- Framework → desktop fournit événements horodatés et ordonnés, position audio, état de fenêtre et taille réelle. Desktop applique une transformation commune pour le curseur et le terrain logique 512 × 384.
- Core → client fournit métadonnées, état des objets visibles, géométrie des sliders, combo, précision, score, jugements et résultats. Le client ne recalcule aucun jugement.
- Client → desktop envoie les intentions ouvrir, jouer, pause, reprendre, retry, revoir ou quitter. Desktop pilote les changements d’état, les commandes audio et le cycle de vie.
- Client → framework via desktop transmet une liste ordonnée de primitives 2D et des identifiants de ressources. Démarrer avec disque, anneau, quad, texte et trait. Ajouter le reste quand une scène le demande.
- Core produit un journal avec version, empreinte du fichier, temps de map et entrées. Le client sauvegarde et recharge. Une relecture ne crée aucun nouveau score.

A peut dessiner la scène de référence sans parser. B peut construire les écrans sur un instantané simulé et inspecter les commandes sans GPU. L’orchestrateur peut exécuter la partie sans fenêtre. Toute extension de contrat passe par un exemple et un test, puis les deux agents reçoivent le même changement.

## Déroulement par intégrations courtes

| Lot | Orchestrateur | Sol A · Framework | Sol B · Client | Sortie obligatoire |
| --- | --- | --- | --- | --- |
| 0 · Amorçage | Vérifier outils et référence C#, créer workspace, contrats, fausse horloge, map et audio de test | Examiner le GameHost Torii, valider SDL3 + surface wgpu | Relever le parcours C# et lire le skill ritsu-ui avant tout écran | Build commun, même scène consommable par les deux agents |
| 1 · Première note | Parser timing et cercles, gérer appui, relâchement, miss, combo | Fenêtre, curseur, texte, audio et événements datés | Terrain, approche, HUD minimal, retry | Une note jouée à la main avec son et retour visuel, puis une partie courte |
| 2 · Partie complète | Courbes, ticks, répétitions, spinners, précision et trace de score | Tracés, hitsounds, pause, reprise et perte de focus | Liste locale, sélection, rendu de chaque objet, pause et résultats | Une difficulté mixte jouée du début à la fin, retour à la liste |
| 3 · Rejouer | Sérialisation du journal, comparaison de jugements, test de retry | Mesures d’attente et dérive, correction des saccades | Profil local, historique minimal, meilleure partie et lecture | Après redémarrage, même replay, mêmes jugements, même score |
| 4 · Livraison | Build release, validation croisée, paquet local, bilan des écarts | Corriger les défauts de rendu et d’entrée | Corriger navigation et fidélité, vérifier les états d’erreur | Exécutable testable, commandes, preuves et limites explicites |

Ne pas faire attendre les deux agents pendant le lot 0. Envoyer leurs lectures ciblées dès l’accord pendant la création du squelette. Dès qu’un lot est intégré, poursuivre le suivant sans nouvelle validation sauf modification du périmètre, blocage nécessitant Nathan ou risque sur les données. Réestimer la suite après la première note et la première map mixte.

## Instructions à transmettre aux agents

**A · Framework.** Lis AGENTS.md, ce plan, les contrats et le GameHost du framework Torii épinglé par dependencies.json. Livre une fenêtre avec scène test et entrées horodatées avant les composants avancés. Garde le callback audio sans disque ni verrou bloquant. Sépare l’instantané CPU de la file GPU. Vérifie le redimensionnement, l’ordre des entrées, le focus et la reprise. Documente tout blocage natif avec un cas minimal. Reste dans crates/framework.

**B · Client.** Lis AGENTS.md, le skill ritsu-ui, ce plan et les contrats. Compare les écrans de sélection, de jeu et de résultats de la base. Crée une première scène pilotée par les fixtures. Privilégie la lisibilité et la réutilisation des ressources autorisées avec crédits. Aucun calcul de règles ni accès direct au GPU. Conserve les fichiers sources en lecture seule et stocke les résultats dans les données propres au prototype. Reste dans crates/client.

Les deux agents reçoivent les chemins absolus, la révision, le lot en cours, les tests attendus et les contraintes de projet dans leur message de lancement. Aucun push individuel.

## Retours, incidents et arbitrages

Chaque agent rend à chaque lot un résumé comprenant les fichiers touchés, ce qui fonctionne, les commandes exécutées et leur résultat, la preuve visuelle ou trace, les écarts et la prochaine tâche. Un blocage de contrat est remonté immédiatement avec l’exemple minimal. Pendant sa résolution, l’agent poursuit les tests indépendants.

L’orchestrateur lit les diffs, teste le binaire assemblé, renvoie les défauts reproductibles au propriétaire, puis consigne le résultat. Un seul tableau de suivi dans le dépôt après validation, avec lot, responsable, état, preuve et blocage. Nathan reçoit une synthèse par jalon avec ce qu’il peut lancer, les différences visibles, les mesures disponibles et le prochain objectif.

- **Bloquant** — perte de données, crash, input perdu, résultat divergent sur le corpus accepté. Corriger avant de fermer le lot.
- **Important** — saccade, audio décalé, pause ou navigation incorrecte. Reproduire sur la démo et corriger avant livraison.
- **Différable** — décoration, API générique, nouveaux formats, comparaison exhaustive. Ranger dans le plan général.

Si le cœur devient le chemin critique, A prend les tests de géométrie visuelle et B prépare les cas de sélection et les fixtures d’écran. L’orchestrateur reste propriétaire des règles. Si wgpu bloque sur une machine cible, isoler la panne avant d’évaluer SDL_GPU. Si le client C# ne démarre pas, poursuivre les tests synthétiques et indiquer précisément quelles comparaisons restent ouvertes.

## Validation avant de dire « MVP jouable »

- [ ] Un seul lancement documenté depuis rust/ avec cargo run --release -p ritsu-desktop. Le paquet Windows inclut les bibliothèques nécessaires et les crédits.
- [ ] Formatage, lint et tests du workspace réussis. Vérifier le client de référence via Bootstrap.ps1 dans un environnement contrôlé. Distinguer vérifications C# et Rust.
- [ ] Trois difficultés au minimum couvrant les cercles aux bornes, les sliders répétés et une map mixte avec spinner. Comparer les jugements, combo et score au C# sur les cas reproduits. Documenter les écarts sans annoncer une parité générale.
- [ ] Même séquence d’entrées simulée à plusieurs cadences de rendu, avec une image longue injectée. Même ordre de jugements et résultat final. Relâchement pendant pause et retry avec touche maintenue testés.
- [ ] Vérification interactive avec musique, deux touches et souris. Pause, reprise, dix retries, retour à la sélection, fermeture et relecture après redémarrage. Vérifier l’absence de score dupliqué.
- [ ] Fichier invalide, audio absent et replay incompatible donnent une erreur récupérable. Aucune écriture dans la bibliothèque source. Aucun accès aux profils de l’installation existante.
- [ ] Captures des écrans et mesure locale du p99 des images et du délai de retry en release. Les gains de latence physique et la compatibilité externe restent à vérifier séparément.

**Décision validée** — valider cette répartition, la cible Windows standard NM et le report du second backend GPU et des fonctions avancées. Aucun agent lancé, aucune implémentation engagée au moment de la rédaction.
