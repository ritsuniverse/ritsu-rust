# Ritsu en Rust · plan de reconstruction du client desktop

> Auteur : codex · 2026-12-20 · Proposition de travail
> Référence figée · feat/mod-badges @ e38ee37b38b45aadd377b3f3dcade9ceedd066ae
> Plan initial transféré dans ritsuniverse/ritsu-rust. Voir [le suivi](status.md) pour les choix réalisés.

## 1. Ce que le joueur doit pouvoir constater

Ouvrir Ritsu, retrouver sa sélection dans une grande bibliothèque, lancer un morceau, jouer, recommencer instantanément et comprendre son résultat. Garder ce parcours fluide quand des calculs PP, des téléchargements ou des animations tournent. Le premier jalon visible est une partie locale complète avec replay. La première décision technique dépend de la capacité à reproduire cette partie sans écran.

Construire un second exécutable dans `rust/` à côté de `client/`. Garder le C# jouable et utilisable pour les comparaisons. La branche conserve les sources du jeu de départ. Le futur moteur sera écrit progressivement. Aucun remplacement du client distribué, aucune modification du serveur ou de la chaîne de publication pendant l'exploration.

**Hypothèses proposées** — Windows x64 en premier, osu!standard en premier, clavier et souris puis tablette dès les tests de latence. Conserver une interface portable pour Linux. Pour chaque lot, distinguer comportement reproduit, amélioration volontaire et manque connu. Suivre séparément les changements de feat/mod-badges après le commit de référence.

## 2. Point de départ et risques à lever

- Lire [la roadmap](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/ROADMAP.md), [les versions amont](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/dependencies.json) et [l’inventaire Modosu](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/MODOSU_INVENTORY.md). Construire un tableau par écran, raccourci, format et mode avec scénario C#, attendu, résultat Rust et preuve. Ajouter tout écran hérité, y compris édition et maintenance, avant d'annoncer une parité globale.
- Reprendre [l’audit](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/docs/performance-audit.md) comme liste d’hypothèses. Vérifier sur la branche les coûts du cache PP, des écritures de profils, du catalogue, des textures et du carrousel. Les constats historiques ne quantifient aucun gain Rust.
- Partir de [ModMastery](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/client/osu.Game/LocalPriority/ModMastery.cs), de [ses tests](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/client/osu.Game.Tests/NonVisual/ModMasteryTest.cs) et du [shader des badges](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/client/osu.Game/Shaders/sh_RitsuModBadge.fs) pour séparer calcul, persistance et rendu des paliers.
- Le validateur Rust du 11 décembre est documenté dans le workspace partagé. Son dossier local non suivi `rust-prototype/` est absent ici. Rechercher la fixture originale avant d'attribuer une divergence au moteur. La compression ORR côté serveur ne valide aucun jugement de gameplay.
- Deux risques peuvent changer le projet dès le départ. Prouver la lecture directe d’une bibliothèque lazer sans migration ni copie imposée. Prouver que les événements réels restent calés sur le son même avec un rendu irrégulier. Mener ces essais avant une refonte complète des écrans.

## 3. Architecture proposée et décisions à tester

| Module prévu | Contrat et responsabilité | Essai décisif |
| --- | --- | --- |
| core + rulesets | Horloge de simulation, événements ordonnés, objets, mods, jugements, combo, score et état de fin. Aucune dépendance au GPU, à la base ou au réseau | Un même replay produit la même trace en ligne de commande et en jeu |
| formats | Lecture bornée .osu, .osz, .osr, .osk, skin.ini, conservation des identifiants et versions | Fichiers tronqués, anciens formats, chemins interdits, limites de décompression |
| audio + input | Horodatage monotone à la réception, conversion en temps musical, mixage local, hitsounds, offset, vitesse et pause | Perte de focus, changement de sortie, dérive longue, changement de vitesse |
| render + desktop | Fenêtre, périphériques, présentation, sprites groupés, texte, animations, shaders, accessibilité | Même scène à 60/144/240 Hz et sans limite, redimensionnement, GPU intégré |
| library + profiles | Sources locales et liées, index reconstructible, profils, scores et replays durables, projections PP | Interruption pendant import et après un score, reprise sans doublon |
| services | Adaptateurs réseau facultatifs, annulation et cache, politique explicite des destinations | Toute la boucle locale fonctionne réseau coupé |
| tools | Comparateur de traces, mesures, génération de données synthétiques, rapports locaux | Localiser automatiquement le premier événement divergent |

**Choix de départ à prototyper.** Workspace Cargo, Rust stable épinglé, SDL3 pour la fenêtre et les entrées, wgpu et SDL_GPU à comparer pour le rendu, cpal pour la sortie, Symphonia à évaluer sur les formats réellement utilisés, SQLite via rusqlite pour les données propres. Réserver egui aux outils de diagnostic au départ. Tester le texte multilingue et les écrans haute densité avant de choisir la couche UI finale. Si le coût d'un moteur maison devient dominant, comparer une scène équivalente sous Bevy avec le même cœur et les mêmes mesures. Ne développer qu'un seul client de production.

**Modèle d'exécution.** Le callback audio consomme des buffers préparés, sans disque, allocation courante ni attente de verrou. Les événements portent un temps et un numéro d'ordre. Une transformation versionnée relie temps monotone, position audible estimée et temps de map. Recaler après pause, seek ou changement de sortie. Conserver la précision et les règles d'arrondi observées en C#. Le rendu lit un instantané. Une image sautée ne doit perdre aucun input. Les tâches de fond utilisent des files bornées, des priorités et une annulation par génération. Suspendre les préchargements inutiles pendant une partie.

### Du portage au moteur indépendant

Décision du 20 décembre avec Nathan. Reprendre progressivement les principes utiles d’osu!framework et de son fork Torii dans un framework Rust, puis remplacer les composants lorsque les mesures ou les besoins de Ritsu le justifient. Garder les concepts de composants, transformations et instantanés de rendu. L’API fluide de Container reste une piste. Les écrans produisent des commandes 2D (sprites, glyphes, masques, effets) sans dépendre des types GPU. Préserver l’ordre des transparences. Éviter de reproduire chaque classe C# ou de maintenir deux moteurs complets.

**Essai graphique dès le lot 0.** Prendre Torii au commit 25e68d530 comme référence de conception. Étudier GameHost.updateFrameSyncMode, la publication des DrawNodes et les attentes avant présentation. Distinguer le triple tampon des états CPU de la file des images GPU. Mesurer la référence Ritsu en Vulkan natif puis D3D11 sous Windows si disponibles. Réserver DXVK et Zink aux essais de compatibilité. Reprendre le principe de récupération après échec de démarrage dans la configuration propre du prototype.

Comparer [wgpu](https://docs.rs/wgpu/latest/wgpu/) et [SDL_GPU](https://wiki.libsdl.org/SDL3/CategoryGPU) avec la même fenêtre SDL3, le même lot de commandes et Vulkan sur le même GPU, puis D3D12 sur Windows. Tester une scène de jeu avec curseur, sliders et transparences puis la grille de badges animés avec texte et masques. Comparer les captures et isoler la compilation à froid des mesures à chaud. Tester les réglages de file 1 et 2 quand disponibles, à synchronisation équivalente, en vérifiant le comportement effectif. Mesurer coût CPU de préparation et soumission, temps GPU, p99 des présentations, attente et âge du dernier input affiché. Valider ensuite sur Linux et macOS avant toute promesse multiplateforme.

Retenir wgpu si les écarts sont dans le bruit des répétitions et que les pilotes cibles passent. Préférer SDL_GPU si son avantage est reproductible ou si son intégration simplifie le déploiement malgré la préparation des shaders par backend. Si D3D11 natif devient indispensable, réévaluer [bgfx](https://bkaradzic.github.io/bgfx/overview.html). Évaluer Vulkan direct uniquement après identification d’une limite mesurée. Conserver un seul backend applicatif après cet essai.

## 4. Ordre de livraison

| Lot | Livrable utilisable | Condition de passage |
| --- | --- | --- |
| 0 · Référence | Inventaire, captures locales C#, corpus synthétique, export de traces et essai de liaison lazer | Comparaison C# contre C# reproductible, source liée inchangée, limites documentées |
| 1 · Validateur | CLI Rust lisant une map et une séquence d'inputs puis un .osr, rapport événement par événement | Cercles, sliders, spinners et échecs du périmètre NM identiques, cas non couverts signalés |
| 2 · Partie jouable | Choix d'un .osu local, musique, hitsounds, curseur, HUD minimal, pause, retry, résultats et relecture | Une partie s'enregistre localement, se rejoue après redémarrage et retrouve les mêmes jugements |
| 3 · Bibliothèque | Import .osz, liaison explicite, recherche, aperçu, favoris, historique, file d'attente et collections imbriquées | Même sélection après retour des résultats, scroll stable pendant tri PP, import annulable |
| 4 · Identité | Profils multiples, scores, PP estimés configurables, mods, maîtrise, badges et page profil | Changement de profil sans contamination, tests de seuils et replays associés au bon profil |
| 5 · Expérience Ritsu | Deux présentations de Song Select, résultats, thèmes, réglages, ateliers et analyse de replays | Parcours complets au clavier et à la souris, validation visuelle par Nathan, retouches réversibles |
| 6 · Couverture | Taiko, catch et mania, conversions, mods restants, outils locaux et fonctions héritées inventoriées | Pour chaque mode, corpus dédié, partie réelle, replay et vérification des combinaisons |
| 7 · Distribution | Catalogue facultatif, intégrations autorisées, paquet séparé, diagnostic et retour arrière | Tests réseau coupé, installation côte à côte, récupération après incident et contrôle des licences |

À la fin de chaque lot, livrer une démo reproductible, le tableau des écarts et les mesures brutes locales. Réestimer après les lots 1 et 2 selon le nombre de divergences et les dépendances restantes. La parité complète représente un chantier de plusieurs mois à replanifier, sans date de bascule promise.

## 5. Ce qu'on peut améliorer pendant le portage

### Jeu, entraînement et replays

- Distinguer décalage audio, décalage visuel et réglage par périphérique. Fournir un écran de calibration qui permet d'écouter, tester, comparer puis annuler.
- Précharger le morceau et conserver les ressources pendant un retry. Réinitialiser combo, touches tenues, état des mods et sons actifs. Comparer un retry à un départ à froid.
- Relier chaque miss dans les résultats à un instant du replay. Montrer positions, appuis, relâchements et distribution des erreurs temporelles. Proposer une boucle de pratique avec quelques secondes d'élan. Isoler ces essais des records et de la maîtrise.
- Stocker version des règles, empreinte de la map, paramètres des mods, seed éventuelle et horodatages. Rejeter explicitement une variante non comprise. Tester export puis réimport .osr. La compatibilité avec d'autres clients reste à vérifier par Nathan.

### Bibliothèque et rapidité de navigation

- Afficher d'abord les résultats locaux visibles. Indexer les métadonnées par incréments, réutiliser les lignes et miniatures, interrompre les recherches dépassées. Conserver focus et position quand les étoiles arrivent.
- Ajouter des recherches sauvegardées et une reprise de session avec sélection, filtres, mods et file. Proposer une palette commune aux commandes, à l'aide et aux réglages. Mesurer le nombre d'actions pour retrouver une map puis la rejouer.
- Dédupliquer les calculs PP par contenu, ruleset, version, mods et paramètres. Séparer cache calculé et préférence de profil, marquer les valeurs incomplètes, privilégier la ligne sélectionnée et borner le cache.

### Profils, maîtrise et personnalisation

- Reproduire les parties A ou mieux et les paliers 0/10/25/50/100/250/500/1000. Couvrir exactement DT+HD, NC→DT, Daycore→HT, RX/AP, PF/SD et mods Ritsu. Tester chaque seuil juste avant et après franchissement. Maintenir une liste de mods commune par ruleset, avec les mods Modosu intégrés.
- Expliquer la contribution d'une partie aux PP et au prochain badge. Permettre l'accès au replay depuis l'historique. Faire du badge un rendu indépendant de la logique de calcul, avec version statique pour les animations réduites.
- Préserver les ensembles Lazer, Stable et g0v0, le Skin Workshop et l'Interface Workshop. Prévisualiser les changements, annuler, restaurer par élément et conserver les fichiers originaux. Appliquer le skill ritsu-ui lors de la conception des écrans.

## 6. Données et fonctionnement hors ligne

1. **Stockage propre.** Identifiant interne stable par nouveau profil, départ à zéro, aucune association automatique des scores Modosu. Séparer index jetable et données durables. Écrire le replay dans un fichier temporaire, vérifier, finaliser puis enregistrer le score et sa référence dans une transaction. Simuler une coupure à chaque étape et signaler les fichiers orphelins sans les supprimer automatiquement.
2. **Liaison lazer.** Détecter le dossier puis expliquer le partage avant activation. Examiner le schéma Realm, le verrouillage et les versions sur une bibliothèque de test. Comparer accès direct et petit lecteur C# local conservant les dépendances existantes si Rust seul ne suffit pas. Le lecteur ne doit déclencher aucune migration. Indexer les métadonnées dans Ritsu et lire les médias sur place. Si la version est inconnue, refuser proprement la liaison. Aucune copie imposée.
3. **Écritures partagées.** Commencer la preuve en lecture seule. La parité exige de traiter séparément les opérations modifiant l'installation source, avec choix explicite, contrôle de concurrence et tests sur données sacrifiables. Aucune migration ou suppression automatique. Conserver l'option locale indépendante.
4. **Réseau.** Aucun compte Ritsu, envoi de score, télémétrie ou service de classement activé. Catalogue Torii et miroir hinai sans compte, politique de liens du dépôt. Plus tard, Twitch sur action explicite et désactivé par défaut, lecture anonyme ou autorisations limitées du projet. Traiter BoBERT, Mapperatorinator et mises à jour signées séparément selon AGENTS.md. Aucun téléchargement implicite au lancement du prototype.
5. **Retour arrière.** Noms d'exécutables, dossier de configuration et canal de test distincts. Aucune reprise d'association de fichiers ou de mise à jour du client C#. Documenter les données propres au prototype avant toute transition.

## 7. Comment décider si Rust apporte quelque chose

Comparer des builds optimisés sur le même PC, mêmes maps, replay, résolution, skin, paramètres audio, limites de FPS et alimentation. Alterner C# et Rust sur cinq passages minimum, distinguer cache froid et chaud, publier médiane, p95, p99 et pires pics selon la métrique. Utiliser [le profileur actuel](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/docs/frame-profiling.md) et [son analyseur](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38/tools/Analyze-FrameCapture.py). Documenter les différences d'instrumentation. Ne comparer que des scènes de complexité équivalente.

| Scénario | Mesure | Cible initiale à réviser après le lot 0 |
| --- | --- | --- |
| Replay dense de 3 min, puis import et PP en fond | Intervalles de présentation p99, images > 2 budgets, CPU/GPU | À 144 Hz, p99 ≤ 8 ms sur machine cible et moins de pics que C# |
| 30 min de jeu, pause et reprise | Dérive audio, underruns, délai entrée → simulation | Aucun underrun, dérive supplémentaire < 2 ms sur sortie stable |
| Recherche sur 10 000 puis 100 000 difficultés | Frappe → première liste correcte puis stabilisation, p95 sur 100 requêtes | Première liste < 50 ms à chaud sur 100 000, aucun résultat périmé |
| Ouverture et retry | Processus → menu interactif, retry → première frame jouable hors délai musical | Viser 20 % de réduction au démarrage et retry à chaud < 150 ms |
| 20 pages du catalogue, 50 changements de skin | RAM, VRAM, ressources encore référencées après retour | Plateau après chauffe, sans croissance continue au second cycle |
| Replays et profils | Première divergence, scores et badges après redémarrage | Zéro divergence inexpliquée sur le corpus déclaré pris en charge |

Les temps logiciels ne mesurent pas la latence physique clic → son ou clic → pixel. Utiliser une mesure externe pour ces affirmations. Si la parité est correcte mais le gain faible, isoler le coût réel avant d'étendre le portage. Si l'horloge ou la liaison reste bloquée, garder le client actuel et livrer le validateur ou l'indexeur séparément.

## 8. Premier cycle de travail

- [ ] **01** Reproduire le build C# de référence avec Bootstrap.ps1, noter dépendances et environnement, capturer sélection, jeu, retry et profil. Vérifier que le scénario peut tourner hors ligne.
- [ ] **02** Créer un jeu de données redistribuable avec cercles aux bornes de jugement, slider avec ticks et répétitions, spinner, deux touches, pause et échec. Aucun replay personnel dans Git.
- [ ] **03** Définir une trace versionnée contenant objet et sous-objet, temps, ordre, action, jugement, combo, score et état final. Exporter deux fois le même scénario C# et comparer. Vérifier qu'une erreur injectée identifie le premier objet divergent.
- [ ] **04** Créer le workspace Cargo minimal avec core, formats et CLI. Automatiser formatage, lint, tests hors écran et comparaison en CI. Conserver Cargo.lock et les crédits des dépendances.
- [ ] **05** Porter les cercles NM puis le slider. Retrouver le cas historique de 16 événements, combo 10, 538 105 points, fin réussie à 35 ms et ratée à 37 ms de relâchement. Tester séparément second bouton maintenu et appui simultané. Sans fichier original, documenter le cas comme non reproduit et créer une fixture indépendante.
- [ ] **06** Tester la lecture directe lazer et une sortie audio avec entrées horodatées. Mesurer le comportement en présence de frames longues. Consigner ce qui impose éventuellement un composant C#.
- [ ] **07** Démontrer le parcours local complet du lot 2, puis décider du passage à la bibliothèque sur la base des traces, du ressenti et des mesures.

**Critère de poursuite.** Lancer deux fois la même partie depuis un replay puis jouer à la main. Montrer où le moteur diverge, combien coûte une frame lente et ce qui est écrit sur disque. Ces trois réponses déterminent le lot suivant.
