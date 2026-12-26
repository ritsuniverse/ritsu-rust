# Ritsu Rust

Version 0.4.5. [Ce qui a changé](CHANGELOG.md) · [ce qui vient](ROADMAP.md)

Prototype desktop hors ligne, Windows x64. Le nouveau dépôt démarre à la racine du workspace Cargo. Le client C# de référence reste dans [ritsuniverse/ritsu](https://github.com/ritsuniverse/ritsu/tree/e38ee37b38b45aadd377b3f3dcade9ceedd066ae).

## De la map aux résultats

- **Lancement** : la partie part seule. Laisser le pointeur sur les réglages rapides la retient, **Entrée** ou **Espace** la lance, **F1** ouvre les mods.
- **Break** : deux appuis sur **Espace** le passent. Cliquer sur Passer marche aussi.
- **Classement en jeu** : **Tab** le masque ou le remet. Compact, complet ou masqué dans Settings → Screens.
- **Échec** : **F1** enregistre le replay.
- **Résultats** : **A** ouvre l’analyse, **S** les scores, **F1** le replay, **F2** l’enregistre, **N** passe à la map suivante de la file. Cliquer sur une erreur de la frise la montre dans le replay.
- **Settings → Screens** règle ce que chaque écran affiche.
- **Guides** : chaque écran a le sien, ouvert à la première visite. **F7** ou le bouton « ? » le remontre. Forme et arrêt dans Settings → Screens → Menus. Limiter les images par seconde passe sur **Ctrl+F7**.

## Library, collections et téléchargement 4.0

**Library** (L) du menu ou de la barre du haut ouvre les maps installées et les collections. **Get beatmaps** (Ctrl+B) ouvre le catalogue en ligne, sans compte.

- **+** crée une collection. Clic droit sur **+** pour une collection intelligente, qui se remplit seule selon tes conditions : mods, précision, misses, rang, PP, étoiles, statut… Les conditions sont des boutons rangés en blocs : tout un bloc doit être vrai, un seul bloc suffit. Clic pour ajouter ou régler, clic droit pour l’inverse. Celles qui parlent d’une partie doivent être réunies sur une même partie, affichée dans la liste. Dans la recherche : `mod=HR acc>=97 misses<5`, et `|` pour « ou ». Une collection contient des dossiers et des sous-dossiers.
- Glisser une map ou une difficulté sur une collection, un dossier ou le bouton **Queue**. Entre deux collections elle est copiée, avec **Ctrl** elle est déplacée. Dans une même collection elle est déplacée.
- **Collections…** ou clic droit : coche les collections et les dossiers où ranger la sélection. Le bouton Collections de Song Select ouvre celle de la difficulté, son clic droit ouvre ce menu.
- **Ctrl** ou **Maj** en sélectionne plusieurs, **Ctrl+A** tout, **Suppr** retire, **Ctrl+Z** annule, **F2** ou double clic sur le titre renomme, **Ctrl+F** cherche, **Entrée** montre dans Song Select.
- Les mods enregistrés avec une difficulté la suivent dans la file. **Use these mods** les active.
- Dans Get beatmaps, la flèche télécharge, une coche indique une map déjà là, la lecture fait écouter un extrait. **Put downloads in** range les téléchargements dans une collection. Glisser une map fait apparaître les collections.
- Listes, cartes et place des détails : **Edit** en bas, ou **Settings → Screens → Library and collections**. L’import de fichiers reste dans **Settings → Library**.

## Song Select 4.0

Écran du modèle Lazer et de ses copies. Le modèle Stable garde l’ancien écran.

- **Stats** (F9) ouvre la courbe de difficulté et les PP à 95, 98, 99 et 100 %. Fermé, le panneau montre les barres.
- Avec des mods, chaque valeur s’affiche avant et après. **Maj+F9** change cette écriture : avant et après, différence ou couleur seule.
- **Ranking** trie les scores locaux par score, précision, combo, misses, date ou PP. **Selected Mods** ne garde que ceux joués avec les mods choisis. Cliquer sur un score l’ouvre.
- **Details** montre d’où viennent les PP, tes parties dans le temps, l’endroit où elles s’arrêtent, et les tags. Cliquer sur un tag le cherche.
- Clic droit sur une map ou une difficulté : jouer, file, favori, simuler un score, éditeur, collections, masquer.
- **Avancé**, à droite des favoris, ouvre d’autres filtres : intervalle de **PP max**, taille des groupes de PP, calcul des PP pour les mods choisis, maps converties, et touches en osu!mania. Un point rose signale un filtre encore actif quand le panneau est fermé.
- Cliquer sur le titre d’un tri pour l’inverser. Clic droit pour ranger ses choix.
- **Échap** quitte d’abord le texte de la recherche, puis l’écran.
- **Settings → Screens → Song Select** ou l’Interface Workshop (Ctrl+Maj+S) règle la forme des panneaux (Slanted ou Classic), le bouton Stats, l’écriture des mods, le meilleur score affiché et les titres des tris.
- Interface Workshop → **Top bar** : faire glisser Music, Clock, Profile et Notifications pour changer leur ordre à droite de la barre, sur tous les écrans. Alt+flèches au clavier. Un modèle protégé est d’abord copié.

### Choix des mods

**F1** ou le bouton Mods, dans les quatre modes.

- Un clic ajoute ou retire un mod tout de suite. Ceux qu’il remplace sont grisés, et cliquer dessus fait l’échange.
- La bande du bas montre étoiles, BPM, durée, difficulté, PP à 98 % et multiplicateur de score avant et après. Survoler un mod montre ce qu’il changerait. Elle dit aussi si la partie comptera dans les PP locaux, et sinon à cause de quels mods.
- **Clic droit** sur un mod, ou **Customise** : ses réglages. Un point jaune signale un mod réglé. Le nombre se modifie au clavier en cliquant dessus.
- **Tab** va à la recherche, **Entrée** ajoute le mod entouré, ou ferme l’écran quand rien n’est cherché.
- Raccourcis Classic (Q W E, A S D F G, Z X V) ou Sequential (colonne, puis place dans la colonne), au choix.
- **Personal Presets**, en osu! : ajouter les mods en cours, utiliser, renommer, remplacer, supprimer par clic droit.
- **Settings → Screens → Song Select** et l’onglet Mods de l’Interface Workshop règlent la liste (Detailed, Compact ou Tiles), les badges (icône, texte ou les deux), les raccourcis, la recherche active dès l’ouverture et l’affichage des valeurs de difficulté.

Pour capturer cet écran, `--self-test-mods` prend les mêmes arguments que `--self-test-song`, sans `copies`. Les préréglages affichés sont inventés.

Les arrêts de parties sont comptés à partir de cette version, en osu! seulement. Les PP par origine n’existent pas pour Catch et Mania.

### File de lecture

**Tab** ou le bouton Queue dans Song Select, la carte de la file dans le menu principal, ou Ctrl+K. C’est le même panneau partout, et l’écran derrière continue de répondre.

- En haut, la difficulté choisie avec **Add to queue** et **Play next**. Aussi **Ctrl+Q**, **Ctrl+Maj+Q** et le clic droit sur une difficulté. Une difficulté n’est dans la file qu’une fois.
- Chaque difficulté garde les mods actifs au moment de l’ajout, les affiche et se joue avec. Clic droit → **Use the current mods** les remplace. Dans un autre mode de jeu, ce sont les mods actuels de ce mode. Après la file, les mods restent ceux de la dernière map.
- Glisser une ligne la déplace. Un clic la montre dans Song Select. Les boutons au survol et le clic droit la lancent ou la retirent.
- **Start queue** lance la première. Après chaque partie, la suivante est choisie dans Song Select, à lancer soi-même.
- **⋯** enregistre la file sous un nom, puis l’ajoute, la remplace ou la supprime. La file en cours n’est pas gardée à la fermeture du jeu.
- **Twitch requests** : l’interrupteur lit ou non le chat, avec l’état et le nom de la chaîne à côté. L’engrenage ouvre les réglages Twitch, comme l’interrupteur tant qu’aucune chaîne n’est donnée. **Open** ou **Closed** ignore les nouvelles demandes sans quitter le chat. Couper la lecture efface les demandes en attente. Rien ne se télécharge tout seul : **Find** cherche la map dans Get beatmaps.

Pour capturer ce panneau, `--self-test-queue` prend les mêmes arguments que `--self-test-mods`. Les demandes Twitch affichées sont inventées.

### Réglages

**Ctrl+O** ou la roue dentée, au-dessus de n’importe quel écran, pause et échec compris. En anglais et en français.

- Chaque changement s’applique tout de suite et s’enregistre dès que la souris est relâchée ou que le champ est quitté. Il n’y a plus de bouton Apply.
- Écrire n’importe où lance la recherche, en français ou en anglais. **Ctrl+F** y revient, flèche bas passe au premier réglage trouvé. Un réglage qui dépend d’un autre dit duquel.
- Une barre dorée et une flèche signalent un réglage modifié. La flèche, un clic droit, Suppr ou un double clic sur la poignée d’un curseur rétablissent la valeur. **Reset this part** rétablit une partie. **N changed** ne montre que les réglages modifiés et propose de tous les rétablir, après confirmation.
- Cliquer sur le nombre d’un curseur pour l’écrire. Jusqu’à deux décimales pour la tablette.
- **Input → Configure** ouvre les touches : le jeu, chaque mode, chaque commande. Si une touche sert déjà, garder l’ancienne ou échanger les deux.
- L’écran derrière s’éclaircit quand le réglage survolé y est visible.
- Dans **Screens**, chaque partie est repliée. Cliquer sur son titre l’ouvre et affiche derrière l’écran qu’elle change : menu principal, Song Select ou écran des mods. Pendant une partie, elle s’ouvre sans quitter l’écran.
- La liste des skins a sa recherche : écrire suffit, flèches et Entrée pour choisir.
- Garder le clic gauche et tirer fait défiler, ici comme dans les autres listes refaites. Un clic simple garde son effet.
- Échap ferme une chose à la fois : la question, la recherche, les touches, puis les réglages.
- **Still to come**, à la fin de chaque catégorie, nomme les réglages du client C# qui ne sont pas encore portés.

L’Interface Workshop et l’assistant de premier lancement gardent leur ancien rendu à l’intérieur. Le graphique des PP et le rang estimé, visibles seulement dans les anciens réglages, attendent la page de profil.

Pour capturer les guides, `--self-test-guides` prend les mêmes arguments que `--self-test-mods`. Ajouter `guides` après la langue à `--self-test-play` montre ceux des résultats, de l’analyse et du replay.

Pour capturer ce panneau, `--self-test-settings` prend les mêmes arguments que `--self-test-mods`. Les profils affichés sont inventés.

Pour capturer l’écran, exécuter `ritsu-desktop.exe --self-test-song <dossier-lazer> <nouveau-dossier-captures> [largeur hauteur] [langue] [copies]`. Mêmes règles que pour le menu. Les scores affichés sont inventés. `copies` répète la bibliothèque pour essayer une très grande liste : 25 copies de 424 difficultés en donnent 10 600.

## Retours Song Select · 24 décembre 2026

- Le groupe de la difficulté sélectionnée reste ouvert. Settings → Screens → Open every group rétablit l’affichage complet. Le tri ou regroupement par difficulté affiche directement les difficultés. Les cartes Lazer visibles utilisent aussi le cache de miniatures.
- Dans Ranking, Current profile affiche le profil actif et All profiles le meilleur score de chaque profil local. Global reste indisponible hors ligne.
- La recherche de beatmaps reste dans la barre supérieure. Depuis le menu principal, **Create** (C) ouvre l’éditeur de beatmaps (E), Skin Workshop (S ou W), Interface Workshop (I) et Mapperatorinator. Les raccourcis du menu sont dans les infobulles.
- Le changement de mode conserve la piste si le chemin audio reste identique. Pendant le recalcul, les anciennes lignes sont temporairement en lecture seule. Le décodage prend aussi en charge MP4/AAC et FLAC.
- Cliquer sur Skip intro ou utiliser Ctrl+Entrée pour les longs départs. Skip break respecte les préférences de confirmation. Les intervalles vides de 10 s ou plus entre objets complètent les pauses déclarées. Le curseur suit le pointeur pendant la transition vers la simulation.
- Vérification interactive à faire sur les quatre modes. Guide de développement [ritsu-framework](.agents/skills/ritsu-framework/SKILL.md).

## 3.16 · Fin de portage du MVP local

- Settings → Library → Import files accepte plusieurs .osu, .osz, .osk, .osr et .orr. Déposer les fichiers sur la fenêtre fait la même chose. Même file que le glisser-déposer, replays après les autres fichiers. Quitter une lecture pour traiter la suivante.
- Settings → Screens → Show converted beatmaps règle la visibilité initiale des conversions. Les filtres explicites de Song Select et les mods Mania exigeant une conversion restent prioritaires. Dans la palette, `/hide` masque la difficulté sélectionnée pour ce profil et ce mode. `/restore maps` ou Maintenance réaffiche toutes les difficultés du profil. La file, les collections et les fichiers source restent intacts.
- Settings → Gameplay permet de demander une seconde activation de Retry ou Quit dans le menu après 60 secondes de map depuis le premier objet. Fenêtre de 5 secondes. Désactivé par défaut. Les raccourcis directs restent immédiats.
- Durant une pause musicale déclarée, cliquer sur Skip break ou appuyer sur Ctrl + Entrée. Confirmer dans les 2,5 secondes sauf si la confirmation simple est activée. Par défaut, garder deux secondes de reprise adaptées à la vitesse et exiger plus de deux secondes de gain. Le saut direct vise la fin de la pause. Réservé au jeu hors replay, avec un intervalle sans objet et au moins 300 ms avant le prochain objet. La relecture garde le temps original de la map.
- Settings → Local profiles → Playtime counts choisit la longueur jouable ou la durée hors pauses. Profile → Statistics → Calculate playtime vérifie les fichiers accessibles, tient compte de la vitesse constante et signale les scores impossibles à résoudre. Estimation de la durée des maps enregistrées, indépendante du temps réel passé en pause, des retries ou des sauts.

[Inventaire C# et parcours de validation](docs/audit-mvp-316.md)

## 3.15 · Intégrations et ateliers

- Dans la palette, `/recommend` propose des difficultés standard non jouées proches du niveau moyen des parties du profil. Depuis le catalogue, « Look for similar » ouvre BoBERT avec l’identifiant public de la difficulté sélectionnée.
- Le catalogue partage le choix de source, de contenus explicites et de vidéo avec Library. La sélection multiple est limitée à la page. Les téléchargements se suivent, la fermeture ou une erreur interrompt la suite. Les vidéos sont stockées sans lecture.
- Settings → Twitch active la lecture anonyme d’un canal. Tab → Twitch requests permet de valider, écarter ou chercher les demandes. Aucun téléchargement automatique, compte, réponse ou jeton.
- Éditeur → Mapperatorinator propose une installation locale sur demande avec Python 3.10, la génération CPU dans les quatre modes et l’import du résultat OSZ. Le téléchargement de modèles est à autoriser pour la génération concernée. Les dépendances amont sont exécutées sans isolation système ni épinglage des empreintes. GPU et presets locaux restent à porter.
- Maintenance restaure les références de skins masquées et recalcule à la demande les statistiques des quatre modes dans `statistics-report.json` sous le profil. Les scores et les dossiers liés restent intacts.
- Skin Workshop → Sources enregistre et recharge des versions nommées par skin. Elles dépendent des fichiers source. Save applique le brouillon. Interface Workshop → Results permet de positionner, dimensionner ou masquer le titre, les jugements, la précision et les performances. Les actions de navigation restent accessibles.
- Validation hors ligne. Connexion Twitch, téléchargements réels, installation Python, inférence et rendu en jeu restent à vérifier.

## Phase 3.14.5 · Jeu et outils multimodes

- Taiko, Catch et Mania partagent un HUD, la pause, les contrôles de replay et des réglages en pause. Échap suspend la partie. Ctrl + O ouvre le panneau en pause. En replay, les touches virgule et point parcourent les événements.
- Depuis Ctrl + Maj + P, `/bpm 180` utilise le tempo de la section choisie. Dans les trois modes supplémentaires, `/rate 1.17` choisit directement la vitesse de jeu. Le BPM cible arrondit la vitesse au centième entre 0,50× et 2,00×. `--keep-ar` reste réservé au standard. Le menu garde son aperçu musical habituel.
- À vitesse personnalisée, l’export des trois modes supplémentaires utilise le bloc lazer `speed_change`. ORR conserve ce bloc sans évolution de format. Les temps entrants sont arrondis à la milliseconde lors de l’écriture OSR. Tests synthétiques locaux avec DT, HT et NC, dont relecture directe ORR en standard et décompression puis import sur les autres modes. Les mods sans représentation externe comme Swap Taiko restent locaux. Compatibilité externe à contrôler.
- Dans ces modes, `/mods save Entraînement`, `/mods load`, `/mods delete`, `/mods import` et `/mods export` gèrent les presets locaux avec leur vitesse. `/simulate 98 1` détaille les jugements estimés. Un troisième argument fixe le combo en Taiko et Catch. `/nochoke` estime les PP sans miss pour un score terminé dont la difficulté est disponible. `/import replay` permet de choisir un dossier de profil Ritsu et de copier les replays locaux du mode actif après contrôle du format et des doublons. Utiliser une source de confiance.
- Settings propose les règles de profil standard, les options de PP, le transfert JSON des presets standard, la séparation stéréo des frappes et la taille et la position de l’interface sur chaque axe. [Détails et limites](docs/settings-parity.md).

## Phase 3.14.4 · Sessions, commandes et réglages multimodes

Depuis le Song Select, ouvrir la palette avec Ctrl + Maj + P. Les sessions du profil conservent le mode, les mods, les filtres de recherche, le skin, le HUD et l’affichage des touches. Les anciennes sessions standard restent lisibles. Utiliser `/session save Entraînement`, `/session load` ou `/session delete`. Le speedrun vise les PP ou le rang estimé du mode choisi.

En Taiko, Catch et Mania, `/mods HD DT` applique une combinaison, `/mods NM` la retire. `/bpm` utilise une section de la map et les vitesses 0,75×, 1× ou 1,5×. Les vitesses personnalisées et `--keep-ar` restent propres au standard. `/map`, `/strains`, `/simulate 98 1` et les rapports locaux utilisent le mode actif. Les simulations sont des estimations. Les lignes de scores ouvrent le replay au clic et se marquent au clic droit.

Les réglages par mode partagent les touches des écrans avancés. Mania permet de régler le sens, la vitesse et les couleurs rythmiques. Taiko permet de régler l’animation de frappe. Le verrouillage d’Alt + molette en jeu est optionnel. Voir [l’inventaire des réglages](docs/settings-parity.md).

## Phase 3.14.3 · Résultats, scores, replays et DirectX 11

- En taiko, catch et mania, consulter le détail des jugements après la partie, relancer ou revoir la tentative. Les actions de file et collections dépendent de la correspondance entre le mode et la difficulté affichés et ceux de la partie.
- Dans la palette Ctrl+Maj+P, utiliser `/profile`, `/compare profile` ou `/scores manage`. Les historiques sont séparés par mode. Les règles de PP, exclusions et recalculs volontaires sont enregistrés dans le profil sans réécriture des replays.
- Depuis le profil actif et Ranked local, lire ou exporter une tentative compatible en OSR ou ORR. Taiko Swap reste au format local. Les transferts de scores entre profils sont réservés au standard.

## Phase 3.14.2 · Bibliothèque multimode

- Dans Song Select, choisir le mode puis ouvrir la file avec Tab. Une playlist peut mélanger les difficultés natives et les sources standard. Le client sélectionne la prochaine difficulté disponible dans le mode actif après une partie terminée.
- Les collections manuelles conservent leurs entrées hors du mode courant. Les collections intelligentes et la recherche locale acceptent par exemple `mode=mania keys>=4 native=yes` ou `converted=yes`. Le catalogue demande les maps natives du mode actif au fournisseur sélectionné.
- Ctrl+Maj+P propose notamment `/map find`, `/queue add`, `/queue next` et les favoris dans les modes supplémentaires.
- Ranked local regroupe les scores par mode et profil. Ouvrir une difficulté installée pour la retrouver dans Song Select. Pour les replays taiko, catch et mania, utiliser le panneau avancé du mode.
- Les données calculées des modes supplémentaires sont réutilisées par contenu et mods. L’effacement du cache de précalcul couvre aussi ces modes.

## Phase 3.14.1 · Song Select commun

Choisir osu!, taiko, catch ou mania depuis la barre supérieure ou le sélecteur Stable. Les trois modes supplémentaires proposent les difficultés natives et les conversions standard compatibles, avec filtre par origine et par nombre de touches en mania. F1 ouvre les mods du mode. Jouer lance la difficulté directement. Les touches et replays restent accessibles dans le panneau avancé du mode.

Le lecteur lazer Windows fourni avec ce dépôt expose le même schéma par difficulté pour les quatre modes. Republier ce lecteur avec la Release en cas de mise à jour. Les scores restent locaux et les conversions se font en mémoire.

## Phase 3.13 · Profils, speedrun et statistiques

Ouvrir **View and manage local profiles** dans le menu du profil, ou utiliser **Ctrl+Maj+P** avec **/profile**, **/profile compare**, **/scores manage** ou **/speedrun**. Le panneau se trouve aussi dans **Settings → Local profiles**. **Manage profiles** ramène aux réglages de nom, de pays, de création et d’archivage. Les flèches dans **Switch profile** enregistrent l’ordre des profils, indépendamment de leurs noms.

**Change banner** importe une image PNG ou JPEG de 16 Mio maximum. Déplacer l’image et régler le zoom de 1 à 4, puis choisir **Save banner**. Le fichier du profil garde l’image et le cadrage. **Reframe** reprend ce cadrage et **Remove banner** enlève la copie du profil. L’image source reste intacte.

- **New speedrun** crée un profil standard vide avec un objectif entier de PP ou de rang estimé, par exemple `1500` ou `#10000`. Le temps du profil actif est enregistré chaque minute, au changement de profil et à la fermeture normale. Un objectif atteint arrête le chrono. Le rang est une estimation locale basée sur l’échantillon Ritsu du 5 novembre 2026.
- **Statistics and comparisons** regroupe les statistiques, l’activité hebdomadaire et mensuelle en UTC, la maîtrise des mods, les scores et la comparaison avec un second profil. Les modes secondaires utilisent les historiques disponibles, avec des identifiants abrégés pour les difficultés sans titre. Le total pondéré de PP du profil et les speedruns concernent le standard.
- **Scores and PP** filtre les parties standard et gère les exclusions par score, difficulté ou set. Les nouvelles règles de classement sont facultatives. Le recalcul travaille sur les fichiers locaux, présente un aperçu et exige une confirmation. Un historique modifié depuis l’aperçu impose un nouveau calcul. Les résultats incompatibles, les estimations d’une version plus récente et les maps manquantes sont conservés.
- **Transfer score** déplace une entrée d’historique entre profils ordinaires après confirmation. Chaque profil conserve une sauvegarde de son historique avant transfert. Le replay est copié si disponible. Le fichier de replay original et le record local de la map restent sur le profil source. Aucune opération sur les scores de l’installation lazer liée.

## Recherche globale

**Ctrl+K** ou **Ctrl+Maj+P** ouvre la recherche depuis le menu, Song Select ou le champ de la barre du haut. Elle trouve un écran, une beatmap, un réglage ou une commande. Un réglage s’ouvre à sa place, surligné un instant.

| Touche | Effet |
| --- | --- |
| Haut, Bas, Page préc., Page suiv. | Changer de ligne |
| Entrée | Ouvrir ou lancer. Une suppression demande Entrée deux fois |
| Tab, Maj+Tab | Compléter une commande, ou passer au groupe suivant ou précédent |
| Échap | Revenir au texte tapé avant, puis fermer |

- Taper **/** liste les commandes. Une commande indisponible reste visible avec sa raison.
- Les mots se trouvent en français et en anglais, sans accents et avec une faute de frappe.
- Les derniers choix reviennent en tête quand le champ est vide. Ils sont gardés dans le profil.
- Pendant une pause en mode standard, seuls les réglages sont proposés. La pause de Taiko, Catch et Mania n’ouvre pas la recherche.
- Certains messages d’erreur des commandes restent en anglais.

Pour capturer la recherche, exécuter `ritsu-desktop.exe --self-test-find <dossier-lazer> <nouveau-dossier-captures> [largeur hauteur] [langue]`. Mêmes règles que pour le menu. Les scores affichés sont inventés.

## Phase 3.12 · Commandes et sessions locales

Voir aussi « Recherche globale » plus bas pour ouvrir et parcourir la palette. En standard, les sessions reprennent la configuration décrite ici.

- **/session save Entraînement** enregistre les mods, le skin, la visibilité du HUD, les touches affichées et la recherche avec ses filtres dans le profil. **/session load** propose les sessions. **/session delete** demande confirmation. La file de lecture est indépendante.
- **/bpm 180 --keep-ar** affiche la vitesse et l’AR obtenus pendant la saisie. Entrée les applique. La plage est de 0,50× à 2,00×. La conservation de l’AR passe par Difficulty Adjust dans la plage 0–10.
- **/map**, **/simulate**, **/compare score**, **/strains** ouvrent les informations de la difficulté, les PP simulés, les scores locaux et les courbes d’effort. La simulation utilise les mods actuels. Cliquer sur un score dans le comparateur reprend sa précision, son combo et ses misses.
- **/recent**, **/top**, **/history**, **/whatif 250**, **/reach 5000** interrogent les parties locales ou estiment les PP du profil. Clic droit sur un score de la palette pour le retrouver avec **/pinned**. **/recommend** utilise la proximité des étoiles connues localement.
- **/queue add**, **/queue next**, **/queue up**, **/queue down**, **/queue remove** gèrent la file. **/mods** cherche une combinaison de mods, **/mods load** un préréglage. **/profiler continuous** démarre une capture et **/profiler stop** l’arrête.
- **/import replay** reprend l’import de dossier JSON Ritsu. **/watch replay** ouvre un fichier OSR ou ORR. **/map find** recherche un titre ou un identifiant de set dans la bibliothèque.
- Dans la recherche, **Ctrl+Alt gauche** ouvre les suggestions de filtres. Essayer `lastplayed<7d`. Les menus de tri, de groupe et de collection proposent les épingles et l’ordre manuel, alphabétique ou par fréquence.
- **Alt + molette** affiche les quatre volumes à gauche de l’écran : général, musique, effets, hitsounds. Le premier cran les montre seulement, les suivants règlent celui qui est choisi. La molette seule suffit sur le menu principal, en jeu, pendant le chargement d’une map et dans Song Select hors de la liste. Au-dessus du bouton de musique, elle règle le volume général.
- **Alt + haut / bas** fait de même au clavier, **Alt + gauche / droite** change de volume tant qu’ils sont affichés, **Ctrl + F4** coupe le son. Chaque volume a sa sourdine, qui ne change pas sa valeur et n’est pas enregistrée. À la souris, survoler un cadran le choisit et le faire glisser vers le haut l’augmente. Ctrl + molette et AltGr ne changent pas le volume.

## Phase 3.11 · Création locale

Ouvrir **Create → Beatmap editor** depuis le menu principal (C puis E, ou E), ou **Edit beatmap** dans les options de Song Select. **New from audio** crée une difficulté standard. **Copy selected standard map** en copie une avec son audio et son fond dans le profil courant. Les fichiers sources restent intacts. Les storyboards et les sons personnalisés de la map sont exclus.

Utiliser la timeline pour se déplacer et la grille temporelle pour placer les objets. **Ctrl+S** enregistre le brouillon dans `editor` sous le profil actif. **F5** teste l’état courant dans un profil temporaire. Revenir depuis la pause ou les résultats pour poursuivre les modifications. **Export .osz** demande un nouveau nom de fichier. Déposer ensuite le fichier sur Song Select pour l’importer.

Dans **Interface Workshop**, **Layers** sélectionne un composant. Les flèches déplacent de 1 unité ou de 10 avec Maj. Alt suspend l’aimantation aux guides. Ctrl+Z et Ctrl+Y annulent et rétablissent. F3 compare avec la disposition enregistrée et F4 agrandit l’aperçu. Le transfert JSON concerne une disposition à la fois.

## Phase 3.10.3 · osu!mania local

Ouvrir **osu!mania** dans la barre Lazer, le menu des modes Stable ou les options de Song Select. Rechercher une difficulté native ou une conversion standard. La sélection démarre la préécoute. Régler les mods et cliquer sur les touches pour changer l’affectation du profil actif. En 4K, les touches initiales sont **D F J K**. Maintenir les notes longues jusqu’au passage de leur extrémité sur la ligne de jugement.

**Échap** met en pause et reprend la partie. **Back** revient au sélecteur. **Watch** relit un score, avec recherche de cinq secondes par flèche gauche ou droite. Déposer les fichiers .osu, .osz, .osr ou .orr sur le Song Select principal. Le lecteur lazer de cette version doit accompagner l’exécutable dans le sous-dossier `lazer`. Voir [validation, limites et intégration](docs/mania.md).

## Phase 3.9.3 · Replays et dépôt de fichiers

Déposer les fichiers sur la fenêtre du menu ou de Song Select. Pendant une partie, la file attend le retour à la sélection. Les archives sources sont conservées.

- Un skin .osk ou son dossier avec skin.ini devient le skin actif. Conserver la source pour les prochains lancements.
- Une archive .osz est installée localement dans le profil et ouvre la première difficulté disponible. Un .osu est ouvert sur place pour la session. Conserver ses médias à côté.
- Un .osr ou .orr standard est lu si la difficulté exacte est installée. Les maps d’un même dépôt sont traitées avant les replays. F3 propose aussi Open replay. La lecture externe ne modifie aucun record du profil. Les JSON de préréglages restent dans F1.
- Le détail d’un score enregistré et le volet Review proposent Export replay. Donner un nouveau nom en .osr ou .orr. Le même format conserve les octets du replay externe. Le changement de format utilise le codec de ritsu-server. Le flux LZMA peut différer après décompression ORR.
- Review accepte des secondes, m:ss.s ou #numéro. Boucle A/B de 100 ms minimum, sauts entre objets, erreurs et repères de session, tracé du curseur et points de clic.

Les replays locaux restent en v3. Les transferts externes sont limités à 32 Mio et deux millions de frames. Les réglages de mods inconnus sont refusés. L’export des parties Rust arrondit les temps à la milliseconde. Échanges avec les autres clients à vérifier. Le protocole réseau du serveur reste inchangé.

## Phase 3.9.2 · Entraînement et variantes standard

Dans **F1**, les touches Z et V permettent de sélectionner Relax et de parcourir Autoplay et Cinema. Entrée applique la sélection, Retour arrière réinitialise le brouillon. Avec Relax, viser et tourner. Avec Autopilot, appuyer et maintenir au rythme des objets. Les quatre assistances RX, AP, AT et CN ne sauvegardent ni score ni replay. Cinema montre le fond fixe.

Classic propose le verrouillage des notes, le jugement des sliders selon les parties touchées, le son de fin et le fondu anticipé. La vie et le calcul des points restent ceux du moteur Rust. Blinds, One Eye et No Scope affectent la visibilité. Random (RD) utilise une graine distincte du choix de version RDV2. Circle Generation (CG) construit un exercice en mémoire. Les configurations prennent part au transfert de préréglages sur le sous-ensemble supporté.

## Phase 3.9.1 · Mods et préréglages

- **F1** dans Song Select ouvre le sélecteur commun. Sélectionner les mods, ajuster les paramètres puis appliquer. DT, NC, HT et Daycore acceptent une vitesse personnalisée. Flashlight, Spun Out, Traceable, Strict Tracking, Alternate, Single Tap, Grow, Deflate et les défis de précision et de misses sont jouables.
- Difficulty Adjust, Mirror, Streamline, Reversed Sliders, No Sliding, Spacing Adjust, Spacing Overtime et Random V2 transforment la map en mémoire. La graine de Random V2 est conservée. Le tracé est propre à Rust, ses motifs et son générateur diffèrent du C#.
- Les préréglages sont locaux au profil. Import JSON explicite, entrées incompatibles ou en double comptées et ignorées, export vers un nouveau fichier. Le format vise le sous-ensemble C# pris en charge.
- **Use mods** dans le détail du score restaure la configuration. Les étoiles restent indicatives pour les transformations géométriques. Les configurations non couvertes par le calculateur restent dans l’historique sans PP. Le Ranked local applique en plus ses propres exclusions.

## Phase 3.8 · Imports et données de partie

- Dans Song Select, **F3 → Import .osz** ou **Settings → Library → Import files** installe une archive standard dans le dossier downloads du profil. Les sources lazer restent en lecture seule. La cloche affiche le résultat. Une archive de 256 Mio maximum peut contenir ses maps à la racine ou dans un dossier commun. Les sets identiques sont détectés sur le contenu des difficultés jouables. Une map lazer jamais sélectionnée peut ne pas avoir encore d’identifiant local.
- Cliquer dans la recherche pour rappeler une requête, enregistrer une épingle avec ses filtres ou vider les recherches récentes. L’étoile gère les favoris. Le profil conserve 30 recherches après 1,5 s de stabilité. **F3 → Reverse sort order** inverse le tri dans les groupes.
- Dans **Library**, créer une collection intelligente avec un clic droit sur **+**. Elle conserve une copie du texte, indépendante des filtres visuels et de l’épingle. La sélection multiple utilise Ctrl, Maj ou Ctrl+A. Ctrl+Z annule jusqu’à 16 modifications pendant la session. Le bouton Collections des résultats permet de classer la difficulté dans les collections manuelles.
- Les nouveaux replays v3 enregistrent les modes source et joué, les mods et la version de transformation. Depuis la 3.9.1, les paramètres et la graine sont aussi enregistrés. La lecture refuse les configurations inconnues. Les v2 restent en place, le v3 est prioritaire pour la même difficulté.

## Phase 3.6 · Bibliothèque et profils

Playlists, Collections et Get beatmaps s’ouvrent depuis le lecteur musical (F6) et les options de Song Select.

- **Collections** : voir Library, collections et téléchargement 4.0.
- **Playlists** ouvre la file de jeu (Tab depuis Solo). Ajouter à la fin ou placer en tête, glisser, mélanger, lancer, arrêter ou enregistrer une liste. L’enregistrement est explicite. La file courante est temporaire. Le retour depuis les résultats sélectionne la prochaine difficulté disponible, à lancer manuellement. La préécoute musicale conserve sa boucle.
- **Get beatmaps** interroge Torii ou Hinai à l’ouverture de l’écran, sans compte. Auto essaie Torii puis Hinai. Les téléchargements standard sans vidéo sont extraits dans le dossier downloads du profil, y compris si lazer est lié. Les fichiers d’origine restent intacts. Une fois la map prête, cliquer sur Show in Song Select. Seuls les fichiers pris en charge à la racine d’une archive sont extraits.
- **Ctrl+P → View and manage local profiles** ou **Settings → Local profiles**. Chaque profil garde ses scores, réglages, collections et listes. Historique des nouvelles parties standard réussies avec ou sans mods. Meilleure performance par difficulté, pondération de 95 %, bonus, exclusions et évolution des PP. Le rang estimé utilise la courbe historique de septembre 2026 du client C#, sans classement en ligne. Aucun import de scores depuis un autre client. L’archivage conserve les données des profils supplémentaires inactifs.

Le contrôle visuel local utilise la variante **--services** de la commande de capture ci-dessous avec un profil temporaire. Le test Rust live_catalogue est désactivé par défaut et contacte les deux fournisseurs pour vérifier recherche, pagination et téléchargement dans un dossier temporaire.

## Interfaces 3.5

Depuis Song Select, ouvrir **Settings → Appearance → Interface Workshop**. Choisir Lazer ou Stable dans la liste. L’écran derrière le panneau suit chaque changement, enregistré tout de suite pour ce profil. Compare with before (F3) montre l’interface d’avant l’ouverture des réglages. Le menu principal conserve sa propre présentation.

Entrer un nom puis cliquer sur **Create copy** pour éditer l’un des deux modèles protégés. Dans la miniature, cliquer ou glisser un élément. Utiliser aussi la liste sous la miniature pour retrouver un élément masqué. Régler la position, la taille et la visibilité. Le glisser peut suivre une grille de 8 unités sur la base de 1366 × 768. Les réglages numériques permettent de sortir de la grille. Le bouton Reset du panneau réactive Lazer et conserve les copies. L’historique Undo/Redo dure tant que le panneau est ouvert.

Les neuf éléments sont la recherche, la liste, les informations de la map, le classement, les mods, le pied de page, le retour, la barre haute et le bouton de jeu. Les raccourcis restent disponibles lorsque leurs contrôles sont cachés. Échap permet de revenir au menu. La barre haute reste contrainte à l’écran pour préserver ses commandes. Les autres éléments peuvent se chevaucher ou sortir du cadre. Reset component restaure l’élément sélectionné.

Le modèle Stable utilise par défaut `menu-button-background` du skin. Sur une copie de chaque modèle, cette priorité est réglable. Les images absentes utilisent le dessin natif. La présentation Stable reste provisoire, notamment la recherche à droite et les boutons du bas. L’éditeur concerne la sélection musicale. Il ne modifie ni le HUD ni le dossier du skin.

Pour reproduire le contrôle Windows avec un profil temporaire, exécuter `ritsu-desktop.exe --self-test-select <dossier-lazer> <nouveau-dossier-captures> --interfaces [chemin-skin] [titre] [difficulté] [largeur hauteur]`. Le test ouvre le menu et la sélection, change le modèle, crée une copie temporaire, ouvre l’éditeur puis revient à Lazer. Il vérifie la sélection et l’état de préécoute, sans mesurer la continuité sonore. La taille est exprimée en pixels physiques, par défaut 1280 × 720. La fenêtre doit tenir sur le bureau. Vérifier le titre sur les captures, car le test utilise une autre map lisible si la difficulté demandée manque.

En sélection Stable, les skins composites gardent le bandeau en haut et les commandes en bas. Au-delà du format 1366 × 768, la zone interactive reste centrée sur le fond. Les fenêtres très étroites passent à des commandes natives empilées. F3 propose les actions de la difficulté sélectionnée et les raccourcis de réglages. Le lecteur garde les 64 dernières pistes de la session pour le bouton Previous. Un changement de bibliothèque réinitialise cet historique.

Le lecteur du menu et de Song Select boucle sur la piste courante. L’extrait ou le déplacement dans la piste détermine le premier départ. Les passages suivants reprennent à zéro. **Previous** et **Next** restent manuels. **Maj+F2** revient sur les tirages de F2 encore visibles dans la recherche. Cet historique de 64 tirages est distinct de celui du lecteur.

Sous Stable, la carte du profil ouvre le même volet que la barre haute. **More** donne accès aux étoiles et aux filtres de collection. **Clear filters** les réinitialise en conservant la recherche, le tri et le regroupement. Quand le skin contient déjà le libellé More, la zone reste transparente et un trait bleu signale les filtres actifs. Les autres skins utilisent un bouton natif.

**Menu animations** contrôle notamment le glissement des lignes et l’écartement de leurs voisines, le fondu des pochettes, l’arrivée des scores et le mouvement des commandes de sélection Stable.

Pour vérifier les boutons sans toucher au profil, remplacer `--interfaces` par `--hover` dans le test ci-dessus. Donner un dossier ou une archive de skin, ou `-` pour le rendu natif. Le test enregistre le survol des boutons, trois étapes du mouvement du carrousel et l’ouverture puis la fermeture de More sur le bandeau Stable. Sur une disposition différente, certains de ces points peuvent tomber à côté du bouton.

### Sélection et sons de jeu

Le bouton de mode à gauche des mods ouvre le choix de mode Stable. Seul osu! standard est jouable. Le point d’exclamation bascule entre les informations et le classement. Les deux extrémités de la liste de maps gardent une marge de défilement. Le clic éclaire la ligne avec Menu animations.

La préécoute attend 45 ms de sélection stable avant la préparation. Elle lit PreviewTime dans la map, ou démarre à 40 % si le repère est absent ou invalide. Changer de difficulté avec le même fichier audio conserve la lecture. Le temps de décodage reste dépendant du fichier.

Dans Gameplay, **Slider tick sounds** réactive les sons intermédiaires. Le départ, les retours et la fin conservent leurs sons. **Always play first combo break sound** joue le son de la première rupture même pour un combo court. Les autres ruptures sont audibles au-delà de 20. Un miss à combo nul ne joue aucun son.

## Assistant de configuration

L’assistant se relance dans **Settings → General → Quick actions → Run the setup wizard**. Les cinq étapes sont Library, Display, Beatmaps, Skins et Behaviour. Garder la bibliothèque en cours avec Keep library and continue, ou choisir explicitement une autre source. Le lien avec osu!lazer lit les maps dans leur dossier d’origine. Les scores du profil restent locaux.

À l’étape **Skins**, vérifier le chemin détecté ou choisir l’installation osu!stable ou son dossier Skins. **Add skins now** enregistre les chemins des skins pour le profil, sans copie et sans changer de skin actif. Les skins du dossier osu!lazer lié sont listés sans rien faire. Dans **Appearance → Current skin**, choisir le skin puis **Apply**. Garder les dossiers d’origine accessibles.

Les changements de source et les ajouts de skins sont immédiats, même en quittant l’assistant. Les autres préférences sont enregistrées à la fin de l’assistant. Pour contrôler le parcours sans importer, utiliser `--setup` au lieu de `--interfaces` dans le test de capture. Avec `--pause-settings`, le test ouvre Input au-dessus de la pause puis de l’échec et contrôle le retour par Échap dans un profil temporaire.

## Réglages par domaine

- **Input → Tablet**. Chercher `tablette`. Activer Windows Ink pour ajuster la zone, la rotation et la pression. Les dimensions sont relatives à la surface que Windows expose. Un pilote qui émule uniquement une souris continue à utiliser le chemin souris.
- **Audio**. Chercher `sortie audio`. Choisir la sortie et un tampon pilote ou 128 à 2048 échantillons par puissances de deux. Une sortie absente reste mémorisée, avec repli sur une sortie disponible. Le temps affiché estime le tampon, sans mesurer la latence totale.
- **Graphics → Playfield**. Réduire l’échelle de 100 % à 50 % au minimum pour déplacer le terrain. Le ratio 4:3 reste fixe. Ces réglages ne redimensionnent ni le HUD ni la fenêtre.

## Jouer

Avec Rust stable MSVC et les outils de compilation Visual Studio installés, exécuter `cargo run --locked --release -p ritsu-desktop`. Le binaire Windows se trouve dans `target/release/ritsu-desktop.exe`. Une sortie audio et un pilote graphique compatible wgpu sont nécessaires.

Sans argument, le client ouvre l’accueil. Le logo est seul au départ. Un clic ou n’importe quelle touche montre les boutons, puis **Play** (P), le logo ou Entrée ouvre la sélection et **Settings** (O) les réglages. **Settings → Appearance → Skin Workshop** ouvre l’atelier de la difficulté sélectionnée. Échap remonte d’un niveau et revient de la sélection à l’accueil. Sans action pendant six secondes, le logo reste seul. Si aucune map n’est disponible, choisir un dossier ou lier lazer dans la sélection. Un chemin de dossier passé au démarrage ouvre directement la sélection.

Sous les boutons, **Continue** (R) relance la dernière partie du profil avec ses mods, même ratée ou quittée. **Play queue** lance la file. Un clic droit propose les autres actions. Les parties des autres modes que standard n’y figurent pas. Sans autre map que celles fournies, deux boutons proposent d’en trouver ou de lier osu!lazer.

Pour fermer Ritsu, cliquer sur **Exit** ou garder Échap appuyé depuis le logo seul. Q ou un appui bref demandent confirmation, comme un téléchargement en cours. **Settings → Screens → Menus** règle la durée de l’appui, la disposition des boutons (Side by side ou Stacked), les astuces et l’animation du fond. La parallaxe est dans **Appearance → Motion**.

Pour capturer la barre du haut et ses panneaux, exécuter `ritsu-desktop.exe --self-test-bar <dossier-lazer> <nouveau-dossier-captures> [largeur hauteur] [langue]`. Mêmes règles que pour le menu ci-dessous. Aucun accès au réseau, le téléchargement affiché est simulé.

Pour capturer les états du menu dans un profil temporaire, exécuter `ritsu-desktop.exe --self-test-menu <dossier-lazer> <nouveau-dossier-captures> [largeur hauteur]`. Le dossier lazer est lu sans modification et le son est coupé. Garder la fenêtre visible. La taille est en pixels physiques, par défaut 1920 × 1080.

La barre commune à l’accueil, à la sélection et à l’atelier permet de revenir à l’accueil ou à la bibliothèque, d’ouvrir les paramètres (Ctrl+O) et de consulter la piste sélectionnée (F6) ou le profil hors ligne (Ctrl+P). Le bouton de l’horloge change le format de l’heure. Les autres modes de jeu et les services de compte ne sont pas disponibles.

Trois difficultés originales de First Light sont fournies. Warmup propose des cercles, Turns des sliders et Pulse une partie mixte de 16 objets. Sélectionner une ligne et appuyer sur Entrée. Viser à la souris, jouer avec Z et X ou les deux boutons de souris, maintenir sur les sliders et tourner en maintenant sur les spinners. Échap met en pause et R recommence. Watch replay relit la dernière partie terminée.

### Sélection musicale

- Sous l’artiste figure le statut du set. La fiche de gauche montre celui de la difficulté. Survoler son badge pour lire les deux valeurs d’origine. Les filtres `status=ranked`, `status:loved` et `status!=approved` utilisent le libellé local de la difficulté. Le mode local Ritsu affiche Approved pour les valeurs None, Unranked ou Blacklisted. Un fichier sans métadonnées de classement reste sans badge.
- Ctrl+F place le curseur dans la recherche. Combiner du texte et des filtres, par exemple `mapper:helloisuck stars>=5 bpm<210 length<3:00`. Glisser les deux bornes de la plage d’étoiles, clic droit pour réinitialiser. Les comparaisons utilisent la valeur non arrondie. Les valeurs en attente sont exclues des filtres numériques correspondants.
- **Sort → Max PP** ou **Farmability** classe les difficultés par potentiel décroissant. Les recherches `pp>=200` et `farm>90` ignorent les valeurs absentes. Le calcul utilise un jeu parfait lazer et les mods actifs pris en charge. La farmabilité est égale à 1 000 × PP maximum / durée en secondes à la vitesse choisie / étoiles².
- **Settings → Maintenance → Max PP** propose la configuration active seule, 8 combinaisons automatiques par défaut ou 36 combinaisons. Choisir Auto pour utiliser un quart des processeurs logiques, arrondi au supérieur, ou sélectionner de 1 à 16 threads dans la limite de la machine.  Les variables de grille et de threads sont réservées au benchmark.
- Le lancement ponctuel de la grille complète, la pause, la reprise et la suppression confirmée du cache agissent immédiatement. La progression compte les difficultés traitées. Les mods actifs restent calculés pendant une pause et peuvent donc réécrire des entrées après un effacement. En quittant le menu pour jouer, la file est annulée. Les calculs déjà entrés dans une grille peuvent terminer leur calcul en cours. Les entrées enregistrées sont réutilisées au retour.
- La bibliothèque locale contient le cache `ratings-ritsu-20261109-v1` par contenu et configuration. Le client relit le fichier pour contrôler son contenu et retrouve les scores séparément. Le cache renouvelle chacun de ses 64 fichiers à 4 096 résultats. La grille optimisée utilise le calculateur Ritsu 20261109. Les nouvelles estimations des parties enregistrées portent le champ pp_version. Les anciens scores conservent leurs estimations, le profil peut donc agréger plusieurs versions. Voir les [comparaisons et benchmarks](tools/ratings-parity/README.md).
- Pour mesurer les workers en release, définir `RITSU_RATINGS_FILES` avec le chemin d’un manifeste UTF-8 contenant un chemin absolu de difficulté osu!standard par ligne et lancer `cargo test --release --locked -p ritsu-desktop benchmark_local_ratings -- --ignored --nocapture`. Le test utilise un cache temporaire et compare la première passe à deux relectures.
- Trier et grouper la liste dans **Sort** et **Group**. **Collection** filtre les favoris et les scores locaux positifs. Le cœur ou le clic droit modifie les favoris dans `favorites.json` du profil Rust, indexés par chemin de difficulté.
- Naviguer avec les flèches, Page précédente/suivante, Début et Fin. Cliquer sur la difficulté active, sur le logo ou presser Entrée pour jouer. **Mute** coupe la préécoute. **Ranking** présente le meilleur score local. **Watch replay** relit la dernière partie enregistrée.
- La sélection F1 inclut les mods classiques. No Fail, Easy, Hidden, Hard Rock, Sudden Death, Double Time, Half Time, Nightcore et Perfect sont combinables avec gestion des incompatibilités. Easy autorise deux récupérations de vie. Nightcore change la hauteur sans ajouter de percussions. Perfect utilise l’écran d’échec.
- Dans Song Select, ouvrir **Options → Ranked · Local** pour comparer les profils de ce PC. Le total additionne le meilleur score admissible de chaque difficulté. Les PP du profil sont calculés séparément. Aucune soumission en ligne.
- En fin de partie, consulter les jugements, le timing, les PP disponibles et le classement personnel. Ouvrir une tentative depuis le profil ou le record de la difficulté pour consulter les autres scores et choisir un replay. L’historique antérieur ne contient pas nécessairement les jugements ou les entrées. L’export ne reprend que le dernier replay de chaque difficulté.
- F2 choisit une difficulté parmi les résultats. F3 ouvre les options et le choix du skin. La gestion de la bibliothèque se trouve dans **Settings → Library**.

**Options → Open folder** lit des fichiers .osu standard extraits et leur audio local MP3, WAV ou Ogg Vorbis. Utiliser un petit dossier de confiance. Analyse synchrone jusqu’à cinq niveaux. Un chemin de dossier peut aussi être passé comme premier argument. Les données propres au prototype sont dans `%LOCALAPPDATA%/RitsuRust/local-001`. Ce profil neuf conserve le dossier choisi, le meilleur score et le dernier replay interne de chaque difficulté. Les fichiers sources restent en lecture seule.

### Lancement et pause

Le lancement d’une map affiche sa bannière, sa difficulté, son auteur et trois panneaux à droite. Les réglages visuels permettent de prévisualiser le fond en survolant leur panneau. Une interaction avec les contrôles suspend le départ (« Loading paused… »). Quitter le panneau ou laisser la souris immobile pendant 1,5 s pour reprendre. Le jeu attend que le chargement soit prêt et que la fenêtre soit active. **Back** ou Échap annule le départ.

L’assombrissement, le flou, les couleurs de la map, la normalisation des couleurs de combo, les hitsounds de la map, leur volume et les clics souris sont communs avec les paramètres du profil. Les changements sont enregistrés au départ, au retour ou à l’ouverture des réglages. L’offset de la difficulté s’ajoute à l’offset général. Il est conservé dans `offset-<hash>.txt` du profil, entre −300 et +300 ms. La clé de contenu dépend du type de bibliothèque. Le dossier lazer reste en lecture seule. La vidéo, le storyboard et le skin intégré à la map ne sont pas pris en charge.

En pause, utiliser les flèches et Entrée ou cliquer sur Continue, Retry, Quit ou Settings. La reprise garde la simulation et l’audio suspendus pendant 350 ms. En cas d’échec, R relance et Échap quitte avec les touches par défaut. La dernière partie terminée reste intacte. La sauvegarde d’un replay d’échec reste indisponible.

### Revoir une partie

Choisir **Watch replay** sur la difficulté ou dans les résultats. Le client relit la dernière partie terminée et enregistrée localement au format Ritsu Rust v2 ou v3, avec les mods de la partie enregistrée. Le lancement reprend les réglages de la map. Une interaction suspend le départ. Un replay peut démarrer et continuer en arrière-plan.

| Commande | Effet |
| --- | --- |
| Espace ou clic molette | Pause et reprise |
| ← ou → | Reculer ou avancer de cinq secondes multipliées par la vitesse |
| Virgule ou point | Mettre en pause et rejoindre l’entrée précédente ou suivante |
| ↑ ou ↓ | Ajuster la vitesse de 0,10× |
| Maj maintenue | Doubler temporairement la vitesse, jusqu’à 2× |
| Début ou R, Fin | Revenir au début ou rejoindre la fin |
| Ctrl+H | Afficher ou masquer les contrôles du replay |
| Échap | Revenir à la sélection |

La barre de lecture accepte le glisser-déposer, les sauts de 1 et 10 secondes et les vitesses de 0,05× à 2×. Cliquer sur le multiplicateur pour revenir à 1×. La hauteur du son suit la vitesse. Approcher la souris du bord droit pour ouvrir les réglages visuels et audio temporaires du replay. Les réglages du lancement restent ceux du profil et de la difficulté.

**Watch again** rouvre le lancement. **Retry** lance une nouvelle partie jouable. La lecture seule ne remplace aucun score. Le retour arrière reconstruit la partie depuis le début et peut prendre davantage de temps sur les longues maps.

## Régler le jeu

Ouvrir **Settings** avec **Ctrl+O** ou la roue dentée. Le volet se superpose au menu, à la sélection, au Workshop, au lancement ou à la pause. Tout est enregistré au fur et à mesure dans `settings.json` du profil Rust. Voir [Réglages](#réglages).

- **Local profiles** crée ou active un profil séparé. Le premier conserve son dossier `local-001`. Les autres ont un identifiant interne indépendant du nom. Le profil actif est mémorisé dans `%LOCALAPPDATA%\RitsuRust\active-profile.txt`. Un profil neuf démarre sans scores et sans liaison. Pour reprendre la même bibliothèque, choisir la source dans **Library**. Les profils ne fusionnent pas leurs scores.
- **Replays** permet un import explicite des fichiers v2 ou v3 au format JSON d’un dossier, sans écraser d’enregistrement existant. Le contrôle de format ne certifie pas les scores. La vérification contre la map a lieu à la lecture. L’export prend toutes les dernières parties par difficulté ou les 50 meilleurs scores parmi celles-ci, sans classement PP.
- **General** écrit un diagnostic local sans identifiants. **Screens** contrôle l’animation du fond, les conseils, la barre automatique, le flou de sélection et le tirage aléatoire par difficulté ou set.
- **Maintenance** relance le calcul des difficultés. Après confirmation, la réinitialisation des offsets déplace les fichiers du profil dans une sauvegarde locale. Le dossier lié reste en lecture seule.
- L’interface a ses propres sons, créés pour Ritsu : survol, clics, ouverture des panneaux, choix du mode, notifications, saisie. Ils suivent le volume **Effects** et se taisent pendant une partie.
- **Audio** propose volume général, volume hors focus et aperçu des morceaux. Les volumes s’entendent pendant le réglage. Un nouveau profil commence à 60 % pour chacun et à 25 % quand la fenêtre est inactive, comme le client C#. Les profils existants gardent leurs valeurs. **Graphics** propose l’échelle de l’interface et la résolution de fenêtre. La disponibilité du confinement du curseur dépend de la plateforme.

Voir [l’inventaire par rapport au C#](docs/settings-parity.md) pour les limites. La recherche reconnaît aussi quelques termes français, dont « touches », « écran », « profils » et « flou ».

Le panneau suit les groupes You, Game, Look & sound et System. **Library** permet de gérer la source depuis la sélection. **Appearance** offre le changement immédiat de skin et le réglage des numéros. Dans **Game modes**, régler la traînée, l’apparition et le retrait des sliders.

- **Input** — ouvrir **Configure**, puis **osu!**. Cliquer sur la touche de **Hit 1** ou **Hit 2** et appuyer sur la touche souhaitée. Échap interrompt la capture. Utiliser deux touches distinctes (Z/X par défaut). Windows distingue notamment les modificateurs gauche/droite et le pavé numérique. Les touches interceptées par Windows ou le matériel et le repli sans Raw Input peuvent limiter la prise en charge. Si Échap ou R est affecté à la frappe, la pause passe à F10 ou le retry à F9, avec F8 en cas de conflit. La sélection indique les touches actives. Ce panneau règle aussi les boutons de souris et la sensibilité. Le stylet passe par le curseur Windows. Pour une tablette en position absolue, commencer à 1×. En dessous de 1×, la sensibilité remonte vers les bords pour garder tout le terrain accessible.
- **Gameplay** règle la taille du curseur et l’assombrissement, **Audio → Offset** le décalage entre −300 et +300 ms. Une valeur positive retarde les objets par rapport au son. Après un changement en pause, recommencer la map pour un essai à décalage constant.
- **Audio** sépare musique et effets. Les samples de map ont priorité sur le skin. Les banques normal, soft et drum, les suffixes, les fichiers personnalisés et les volumes par objet sont pris en charge pour les frappes et les points de slider. Les boucles continues restent à compléter.
- **Input → Key debounce** permet de filtrer les nouveaux appuis trop proches du dernier relâchement de la même touche (1 à 50 ms, désactivé par défaut). Le filtre peut aussi écarter des frappes rapides légitimes. Les clics souris et la lecture des replays existants restent indépendants.
- **Screens → Gameplay HUD** affiche ou masque les indicateurs de jeu. Dans **Game modes**, choisir les animations de jugement et la bordure du terrain.
- **Graphics → Renderer** propose Automatic, Vulkan et DirectX 12 avec wgpu sous Windows. **DirectX 11 (native · experimental)** est un moteur indépendant sur Windows MSVC. Appliquer et redémarrer. En cas de problème, définir `$env:RITSU_RENDERER='auto'` dans PowerShell puis lancer le client depuis cette console et rétablir Automatic. La variable force le choix au démarrage sans modifier le profil.
- **Graphics** propose plein écran et limite de 30 à 1 000 FPS ou illimitée. La synchronisation verticale s’applique au redémarrage. La cadence réelle dépend du GPU et de Windows. Le limiteur vise une période moyenne. Il compense les petits retards sur les images suivantes, avec une réduction maximale de 12,5 % de la période par intervalle. Il abandonne le rattrapage si un intervalle atteint deux périodes. Un intervalle isolé peut donc être plus court que la période visée. À 1 000 FPS sans VSync, **Precise 1000 FPS limiter** réserve jusqu’à 600 µs à la fin de chaque image en partie pour une attente active au lieu de 300 µs. Désactivé par défaut, il peut améliorer la régularité au prix de davantage de temps CPU et de chaleur. Le mode illimité reste inchangé.

### Mesurer les performances

Dans **Graphics → Performance statistics**, choisir **Off** (par défaut), **FPS**, **Basic** ou **Advanced**. **Ctrl + F11** ouvre le graphe puis rétablit le choix précédent. Si Advanced est enregistré, le raccourci masque et réaffiche le graphe. Si Ctrl et F11 sont tous deux affectés aux frappes, ouvrir le graphe avant la partie. Faire les mesures en partie, les menus au repos ralentissent volontairement.

**Basic** affiche les FPS, la durée moyenne d’une image et **Input to UI**, le délai maximal entre l’horodatage d’une entrée native et la préparation de l’interface côté CPU sur la dernière seconde. Un tiret indique qu’aucune entrée native n’a été mesurée. La présentation GPU et l’écran ne sont pas inclus.

**Advanced** ajoute le p99 et le maximum des durées d’image, le temps CPU de mise à jour et de simulation, la file d’entrées, l’attente du limiteur, les fréquences de simulation et d’entrées, le tampon audio estimé et la mémoire des échantillons. Chaque graphe garde cinq secondes de pics par tranches de 50 ms, avec sa propre échelle en ms à droite.

### Enregistrer et analyser une partie

Ouvrir **Settings → Debug → Frame profiler**. Choisir Record, 30 s ou Spikes. Cocher éventuellement **Also read the graphics card** pour suivre le GPU 0 avec le programme local nvidia-smi sous Windows. Ce choix reste en mémoire pour la session. Si le pilote manque, le rapport reste utilisable sans ces données.

Pour comparer les modes, démarrer une seule capture continue, jouer une difficulté à 1 000 FPS avec le limiteur précis puis rejouer en illimité. Garder la même résolution, le même skin et les mêmes compteurs. Le tableau de report.html compare les contextes de jeu ayant le même libellé de map. Les watts et le nombre de relevés à 95 % ou plus concernent le GPU entier.

Le rapport v2 ajoute les appels de dessin et triangles Ritsu et egui par image ainsi que la durée de la passe graphique si le pilote permet les horodatages wgpu. La lecture asynchrone arrive quelques images après le dessin, au plus 100 fois par seconde. Une case vide indique une mesure absente. La mémoire active NVIDIA indique une fraction du temps, pas un débit en Go/s.

- **Capture 30 s** enregistre les intervalles pendant trente secondes.
- **Start continuous recording** suit toute la session, y compris les changements de map et de menu. C’est le mode conseillé pour un changement durable de cadence.
- **Spikes only** garde le détail des intervalles d’au moins 8 ms avec 10 ms de contexte de chaque côté. Le bilan et la chronologie incluent toutes les images mesurées.

Revenir au jeu avec **Back**. **Ctrl + Shift + F11** arrête la capture en cours ou lance une capture de 30 secondes. **Ctrl + F11** conserve son rôle d’affichage. Le mode continu et les pics s’arrêtent aussi à la fermeture normale, après deux heures ou au contrôle de taille des segments (2 Gio, vérifié chaque minute).

Choisir **Stop continuous recording** (ou **Stop and save**), puis **Open profiles folder**. Le bouton ouvre directement la capture courante ou la dernière capture terminée après redémarrage. Sans capture, il ouvre le dossier parent. Les rapports `report.html` se trouvent sous `%LOCALAPPDATA%\RitsuRust\local-001\profiles\frame`. Le rapport local fonctionne hors ligne. Il regroupe les mesures par écran, map, skin et configuration. Survoler le graphique pour lire les valeurs. La première chute durable signalée exige trois secondes consécutives dont le maximum de FPS est inférieur à 75 % du minimum des trois secondes précédentes.

Les fichiers `summary.json`, `timeline.jsonl` et les segments CSV compressés servent à l’analyse. Les métadonnées incluent les noms des maps et des skins. Aucun contenu de touche, envoi réseau ou import dans osu!lazer. Les écritures et la compression sont déportées, les pertes éventuelles signalées. Un bilan intermédiaire est actualisé chaque minute. Les intervalles couvrent la boucle complète entre deux préparations d’image. Le temps CPU exclut le rendu GPU. Les mesures NVIDIA sont approximatives à la seconde et concernent tout le GPU. Les créations de textures comptent les chargements du client, hors atlas des polices et caches internes au pilote.

### Comparer Vulkan, DirectX 12 et DirectX 11 sous Windows

Dans **Settings → Debug → Renderer benchmark**, choisir la démo ou **On the selected difficulty**. Le second mode lit directement la difficulté sélectionnée, y compris dans le dossier lié. Les entrées sont générées depuis la map. Avec **With your last replay**, le test utilise le dernier replay Ritsu v2 ou v3 correspondant. Un replay incompatible ou incomplet interrompt la comparaison. Le skin enregistré est repris. Le test utilise ses propres options de jeu et un profil temporaire, sans écrire de score.

**Compare renderers** lance Vulkan, DX12 puis DX11 en plein écran sous Windows MSVC. **Repeat in reverse order** ajoute les trois passages inverses. En ligne de commande, ajouter `--dx11` pour inclure le troisième moteur. Chaque passage chauffe deux secondes puis reprend au début, sans audio ni fond de map, sans plafond ni VSync. Échap dans la fenêtre de test annule la série. Garder la fenêtre au premier plan. La simulation vérifie les jugements, le score et le combo. Le nombre d’images dessinées varie avec la cadence.

**Open benchmark folder** ouvre le dossier du dernier succès de la session. Le fichier `report.html` se consulte hors ligne. Les JSON et journaux sont conservés dans `%LOCALAPPDATA%\RitsuRust\local-001\profiles\benchmark\Compare-…` pour le profil par défaut. Les relevés facultatifs NVIDIA concernent le GPU 0 entier. Comparer les temps p99 et le 1 % low en tenant compte des fréquences, de la puissance et des limitations thermiques.

```powershell
./ritsu-desktop.exe --compare-renderers ./benchmarks --dx11 --repeat --nvidia
./ritsu-desktop.exe --compare-renderers ./benchmarks --map "map.osu" --skin "skin.osk"
./ritsu-desktop.exe --compare-renderers ./benchmarks --replay "map.osu" "v2-….json"
```

Le rapport Continuous inclut aussi les dessins, triangles et octets de géométrie par couche du moteur Rust. Les textures et le texte egui sont exclus de ces volumes. Le temps GPU couvre la passe entière.

## Lier osu!lazer sous Windows

Extraire tout le ZIP en gardant le sous-dossier `lazer` à côté de `ritsu-desktop.exe`. Depuis les sources, exécuter `./tools/package-windows.ps1` avec le SDK .NET prenant en charge net8.0 pour produire le paquet et installer le lecteur dans `target/release/lazer`. Le jeu local fonctionne aussi sans lecteur.

### Rangement des builds Windows

- `builds/Ritsu-Windows/` contient le paquet standard, son exécutable, son lecteur et le ZIP. Pour une version séparée, utiliser par exemple `./tools/package-windows.ps1 -SideBySide -Version 3.5-B`. Le résultat se trouve dans `builds/Ritsu-Windows-3.5-B/`.
- La publication numérotée conserve la version produite et la plus récente des autres versions gérées. Une nouvelle publication du même nom remplace le paquet intact. Le script épargne les dossiers sans empreinte `.ritsu-build`, modifiés, liés ou en cours d’utilisation. Ne pas enregistrer de documents dans un paquet. Vérifier la rotation avec `./tools/test-windows-builds.ps1`.
- `references/` conserve les captures et comparaisons locales utiles. Choisir un nouveau sous-dossier à chaque capture de référence. Ces fichiers restent hors Git et hors du nettoyage.
- `target/` est réservé aux compilations et aux sorties temporaires. Après suppression, la prochaine compilation reconstruit les caches. Les profils résident sous `%LOCALAPPDATA%/RitsuRust`.

Dans **Settings → Library**, choisir **Manage the data source**, sélectionner le dossier proposé ou indiquer la racine contenant `client.realm` et `files`, puis confirmer avec **Link read-only**. Le jeu détecte `%APPDATA%/osu` et consulte le chemin FullPath de storage.ini. **Manage** permet de relire la liste après un import ou de se déconnecter et retrouver sa bibliothèque locale. Un dossier extrait passé en argument au lancement prend temporairement la priorité.

Le lecteur .NET autonome utilise Realm en lecture seule et transmet les métadonnées au client Rust en arrière-plan. Les difficultés standard visibles disposant de leur fichier et de leur audio sont prises en compte. Les fichiers restent dans l’installation partagée. Ritsu Rust n’importe ni comptes, ni scores, ni replays de cette installation. Le profil Rust conserve le chemin dans `lazer.txt` et réutilise ses propres scores pour les fichiers .osu identiques. Une modification côté lazer peut rendre une difficulté indisponible. Actualiser la liste dans ce cas.

## Skin et partie

Dans la sélection de difficulté, ouvrir **Skin** puis **Choose skin folder** pour un dossier extrait ou **Choose .osk archive** pour un fichier .osk ou .zip. Le client lit directement la source sans l’extraire sur disque. Le chemin est mémorisé dans `skin.txt` dans le profil Rust. Garder la source à cet emplacement. **Use built-in Argon** rétablit le rendu intégré. Si le skin devient indisponible au démarrage, le client le signale et revient au rendu intégré.

Quand un dossier osu!lazer est lié, ses skins importés apparaissent dans **Settings → Appearance → Current skin** avec la mention « osu!lazer ». Les fichiers restent dans osu!lazer, en lecture seule. Le profil garde une fiche par skin dans `lazer-skins/`, avec le nom et l’emplacement des fichiers, relue à chaque démarrage et avec **Manage**. Le skin en cours reste listé même après sa suppression dans osu!lazer. Les skins intégrés d’osu!lazer, leurs copies retouchées et les skins sans image ni son ne sont pas listés.

Les PNG de skin gardent leur canal alpha. Les couleurs des sprites et des miniatures du décor sont prémultipliées dans l’espace de mélange de la fenêtre. Aucun seuil ne supprime le bord des halos.

Le lecteur prend en charge une partie du format legacy standard, notamment les images PNG et @2x, les couleurs de combo, les chiffres, les cercles, les sliders, le curseur et les jugements. Certaines animations ou options peuvent différer. Pour les quatre effets normal-hit*, la map a priorité sur le skin, puis le jeu utilise ses sons intégrés. Certaines retouches C# peuvent être ouvertes explicitement dans l’atelier. La base Realm des skins reste hors du lecteur.

La barre de vie suit la difficulté HP de la map. Les pauses de la map interrompent la perte de vie. Un échec arrête la partie et conserve le meilleur score et le dernier replay terminé. Les anciens replays v2 peuvent encore se lire jusqu’au bout.

Avec un skin legacy, la barre de vie utilise la taille logique de tout l’écran. Le score et la précision se placent en haut à droite, le combo en bas à gauche. Dans **Settings → Screens → Gameplay HUD**, **Circular progress above the skin** laisse la jauge ronde visible. Par défaut cette option est désactivée pour donner la priorité au décor de la barre de vie comme dans Ritsu C#. **Beatmap colours** applique les couleurs de combo définies par la map. Désactiver pour revenir à la palette du skin. Le HUD intégré conserve sa propre disposition.

Pour comparer les clients sur une partie entière, suivre le [guide des captures C# et Rust](tools/reference-capture/README.md). Le lecteur local propose côte à côte, superposition, différence et pas image par image.

### Tester le limiteur avec un replay

Depuis la racine du dépôt, ces commandes produisent un fichier JSON par passage en fenêtre, sans audio ni VSync. Employer un nouveau nom de fichier à chaque exécution. La comparaison de moteurs accessible dans les paramètres conserve son fonctionnement illimité en plein écran.

```powershell
./target/release/ritsu-desktop.exe --pacing-worker vulkan target/standard.json 1000 fixtures/turns.osu
./target/release/ritsu-desktop.exe --pacing-worker vulkan target/precise.json 1000 --precise fixtures/turns.osu
```

Accepte `dx12` ou `vulkan`, une cible de 30 à 1 000, `--precise` uniquement à 1 000, puis une map et éventuellement son replay v2 ou v3. La variable `RITSU_BENCH_SKIN` choisit un skin local. Comparer les mêmes dimensions et les mêmes `replay_id` avec `verified` actif. Examiner les intervalles p01, médian et p99 en plus de la cadence moyenne. Dans chaque seconde du rapport, `pacing.wait_ms` mesure la durée moyenne dans le limiteur, sommeil et réveil tardif compris. `outside_wait_ms` regroupe le reste de l’intervalle, dont la présentation et les délais de planification. `over_budget_frames` compte les intervalles dont cette partie atteint déjà la période cible. Le test mesure les passages du rendu côté application, sans mesure du rafraîchissement physique de l’écran.

### Comparer deux exécutables Windows

Conserver le premier exécutable avant de recompiler. Depuis PowerShell 7, lancer par exemple les trois séries avec un nouveau dossier de sortie.

```powershell
Copy-Item target/release/ritsu-desktop.exe target/before.exe
# Après les modifications
cargo build --release --locked -p ritsu-desktop
./tools/compare-builds.ps1 -Before target/before.exe -After target/release/ritsu-desktop.exe -Output target/mesure-01 -Modes precise,standard,unlimited -Nvidia
```

Le script lance quatre processus successifs par mode, dans l’ordre avant, après, après, avant. Il vérifie la carte, les entrées du replay, les résultats, le backend, le GPU et la taille par mode. Par défaut, il utilise Turns et sa trace parfaite, Argon et Vulkan, en mode précis puis illimité. Les options comprennent `-Map`, `-Replay` (enregistrement v2 ou v3 de cette map), `-Skin` (chemin), `-Backend dx12`. Le mode standard et le mode précis ciblent 1 000 FPS en fenêtre. L’illimité utilise le plein écran. Comparer les versions **au sein d’un mode**.

Ouvrir `index.html` dans le dossier de sortie. Le rapport fonctionne hors ligne. Choisir la métrique et le passage pour voir les variations par seconde. Les liens du tableau ouvrent les JSON bruts. `runs.json` contient les empreintes des binaires et les relevés matériels. Retirer `-Nvidia` sans nvidia-smi. Cette option échantillonne le GPU 0 entier toutes les 500 ms environ, en parallèle des deux versions. Les horodatages du pilote sont rapprochés du lancement du processus et du début de la mesure. La résolution temporelle ne permet pas d’attribuer un pic à une image donnée. Ajouter `-CheckFocus` pour savoir si la fenêtre du test est au premier plan lors des relevés espacés de 500 ms. Seuls le temps relatif et un booléen sont conservés. Une perte de focus émet un avertissement et le passage reste dans le rapport.

Pour un seul passage avec l’un des deux workers, définir `$env:RITSU_BENCH_NVIDIA='1'` avant son lancement, puis retirer la variable. `timeline[].diagnostics` donne par tranche la préparation CPU, les mesures GPU disponibles, les octets de géométrie écrits par image, le pire intervalle, les FPS du centile lent et un relevé NVIDIA si disponible (Windows, 1 Hz). La comparaison de versions désactive cette collecte interne pendant les essais pour employer la même méthode sur les deux binaires.

### Chargement, reprise et mesure détaillée

La sélection prépare une difficulté après 350 ms de stabilité. Play et la lecture d’un replay déclenchent la préparation immédiatement. Une nouvelle sélection invalide la précédente. Pendant le chargement, Échap annule la demande. Le jeu réutilise la difficulté, les sons et les médias validés pour un retry. Le volume, les touches, l’état de jeu et le score restent propres à la tentative. L’arrivée des premières notes peut précéder le départ audio. Seul l’affichage utilise ce temps négatif. Les événements du replay v2 restent à temps positif ou nul.

Ajouter `-Diagnostics` à `tools/compare-builds.ps1` pour relever par seconde les appels d’acquisition, soumission, présentation et les mises à jour de textures sur les exécutables compatibles. Le rapport distingue les données absentes. Avec `-CheckFocus`, il indique aussi les FPS sur les tranches entières communes dont tous les relevés confirment le premier plan. La comparaison principale garde toutes les tranches.

Pour isoler une optimisation en jeu, donner le même binaire récent à `-Before` et `-After` et ajouter `-DisableAfter active` (parcours des objets), `geometry` (écritures partielles), `slider` (projection) ou `hud` (texte et chiffres). Une option par essai. Pour les deux workers seuls, `RITSU_BENCH_DIAGNOSTICS=1` active les diagnostics sans sonde NVIDIA. Le test de replay est silencieux et commence après le préchauffage. Pour tester le chargement interactif, lancer Continuous depuis Settings avant de changer de difficulté. Les marqueurs du rapport détaillent préparation de la difficulté, décodage, reprise à chaud, premier dessin et démarrage audio. Pour forcer le rechargement au retry, lancer le client avec `RITSU_DISABLE_MEDIA_CACHE=1`, puis retirer cette variable pour la session suivante.

### Skin Workshop et bibliothèque

- **Skin** change la cible de l’édition. **+ Folder** et **+ Archive** ajoutent une source locale sans changer de cible. **Refresh** relit la liste. Les dossiers voisins dans un répertoire nommé `Skins` sont proposés automatiquement. Les skins du dossier osu!lazer lié y figurent aussi.
- **Library** ou Tab bascule entre la galerie et l’aperçu. **Gameplay** permet de choisir les éléments du HUD déjà présents. **Circles**, **Sliders**, **Spinners**, **Cursor** et **Elements** proposent douze familles graphiques. Changer d’onglet conserve les retouches en cours. Les miniatures visibles sont chargées en arrière-plan.
- Cliquer sur une vignette copie le composant dans le brouillon. Un clic droit limite la copie à un calque lorsque plusieurs sont disponibles. **Import** remplace un calque par un PNG, **Clear** enlève son remplacement. Les chiffres se copient par jeu de glyphes. Le cadre rose marque le contenu actif. Le survol de la grande vue montre le mouvement du composant, avec une image composite fixe pour les séquences animées.
- Dans **Sounds**, choisir une banque et un échantillon. **Play** ou clic droit écoute la source. Cliquer sur la ligne la copie et l’écoute. **Choose sound** accepte WAV, OGG et MP3. Les sons propres à la map gardent leur priorité.
- Les fichiers copiés sont intégrés dans le profil. Pour les images, la limite est de 16 Mio par famille et 32 Mio par skin. Chaque échantillon est limité à 2 Mio et 524 288 valeurs décodées. Le document complet est limité à 128 Mio. Les copies sauvegardées restent disponibles si le skin donneur est retiré. Le skin de base doit rester accessible.

### Atelier de gameplay

Sélectionner une difficulté, puis **Settings → Appearance → Skin Workshop**. L’atelier reprend le dernier replay local v2 ou v3 s’il existe, sinon une visée générée. La lecture reste muette et indépendante de la partie. **Classic / Studio** essaie deux palettes de l’atelier pour la session. Le gameplay reste habillé par le skin.

- **Play** ou Espace lance la lecture. Déplacer le curseur temporel pour s’arrêter à un instant. **Two views** ouvre un deuxième aperçu. **Sync** recale B sur A. Choisir 16:9, 4:3 ou 21:9 pour voir les limites du canevas Legacy. F4 affiche la vue A sur toute la fenêtre. F4 ou Échap ramène aux outils.
- **… → Source report** permet de chercher les ressources résolues, les dimensions, les fournisseurs et les avertissements. Dans **Sources**, **Open layout** accepte un ensemble d’interfaces C#, un document de gameplay ou son fichier active.json. **Prefer skin layout** donne la priorité aux zones définies par le skin. **Open C# edits** lit un fichier de retouches v1 et les médias associés. Les références aux fichiers restent locales. Les graphismes de map se prévisualisent depuis un dossier extrait. Le lien lazer conserve le fond, les données de jeu et les couleurs de la map.
- **Gameplay** permet de cliquer sur un élément de l’aperçu A ou de le choisir dans **Layers**. **Library** ou Tab affiche les éléments présents dans la disposition. L’œil masque un calque, le cadenas protège ses transformations. **Forward / Backward** règlent l’ordre de dessin.
- Ctrl ou Maj + clic sélectionne plusieurs éléments. **Group** (Ctrl+G) crée un groupe enregistré avec le skin. **Ungroup** (Ctrl+Maj+G) le dissout. Cliquer sur l’aperçu reprend le groupe. Cliquer sur une ligne de **Layers** donne accès aux propriétés d’un seul membre.
- Tirer un coin pour redimensionner proportionnellement, la poignée ronde pour tourner. **Snap** aligne les bords et les centres sur l’écran et les autres éléments. Les rotations avancent par pas de 15°. Maintenir Alt pour bouger ou tourner librement. Les flèches déplacent de 1 unité et Maj de 10.
- **Anchor** choisit le point de référence et **Origin** le pivot sur l’élément. Le changement de repère conserve la position à l’écran. **Closest anchor** choisit le point le plus proche. Les champs permettent le réglage précis de la position, de chaque axe d’échelle, de l’angle et de l’opacité.
- **Elements**, avec la bibliothèque fermée, agit sur les morceaux d’un décor fixe `scorebar-bg.png`. **Ungroup** sépare les parties compatibles entre SD et HD. Ctrl ou Maj + clic puis **Group** les réunit. Les déplacer dans l’aperçu A ou la miniature. **Move progress with group** lie la jauge ronde du HUD Legacy par défaut à ce morceau. Elle suit aussi la transformation du calque de vie et reste derrière le décor par défaut. Les dispositions personnalisées conservent leurs propres positions.
- **Ctrl+Z / Ctrl+Y** annule ou rétablit une opération. **F2** réinitialise le composant graphique actif, la banque de retouches sonores, le décor ou les transformations du HUD selon la vue et **F3** montre l’original. **Ctrl+S** ou **Save** active les changements dans ce profil. Les groupes, transformations et liens sont associés à leur skin. La disposition importée est commune au profil. Le document local est `%LOCALAPPDATA%\RitsuRust\local-001\workshop-v1.json`. Les sources restent en lecture seule. La sauvegarde refuse un changement concurrent du document ou des fichiers d’un décor ouvert. Utiliser la version 3.4 ou ultérieure pour rouvrir les nouvelles retouches.
- **… → Export .osk** crée une archive dans `exports` pour tout skin Legacy ouvert, même sans décor de scorebar. Saisir le nom dans **Elements**. La copie inclut les images et animations du brouillon à la cadence globale du skin, les polices et leur espacement, les sons et les déplacements non masqués du décor. Groupes, transformations du HUD, liens dynamiques, dispositions et retouches C# externes restent propres à Ritsu. Régler l’espacement dans **Numbers** et comparer le son original dans l’inspecteur.

Pour les morceaux du décor, les déplacements restent entiers dans le canevas original. L’export refuse un chevauchement de pixels visibles, une correspondance SD/HD ambiguë ou un skin.ini sans nom unique dans [General] en UTF-8. La découpe automatique vise les décors fixes, jusqu’à 512 composantes et 4 millions de pixels par image. Une image prévue pour le 16:9 peut déborder en 4:3. Les recherches temporelles reconstruisent l’historique à 120 Hz et peuvent prendre du temps sur une longue difficulté. Limite de l’aperçu, une heure.

Pour reproduire les contrôles GPU dans un profil temporaire, exécuter `./ritsu-desktop.exe --self-test-workshop MAP SKIN NOUVEAU_DOSSIER` et ajouter éventuellement `--dx12`. Le dossier de sortie doit être inexistant. Les captures peuvent contenir des médias privés. Pour inclure les contrôles WhiteCat dans les tests Cargo, définir `RITSU_TEST_WHITECAT` et `RITSU_TEST_SKIN` vers le dossier WhiteCat 2.1 new-lite original.

## État du portage

Le terrain reprend le style Argon avec fonds PNG/JPEG locaux assombris, couleurs de combo, animations des jugements, traînée, indicateurs de précision, sliders et spinners. La musique pilote une horloge interpolée via rodio. Les sons normal-hitnormal, normal-hitwhistle, normal-hitfinish et normal-hitclap du dossier peuvent remplacer les quatre effets intégrés.

Le score standardisé tient compte de la précision pondérée, du combo, des ticks, des fins de sliders et des bonus. Les fichiers v2 et v3 utilisent ce barème. Les scores et replays v1 restent intacts et ne sont plus affichés. Sous Windows en partie au premier plan, un thread Raw Input reçoit le clavier et la souris. Les événements sont replacés sur l’horloge audio puis traités dans l’ordre avec une simulation au pas de 1 ms entre les changements. Un thread de simulation traite les entrées natives et lance les effets entre deux images. La boucle graphique et la simulation synchronisent leur accès à la partie. Les replays sont avancés depuis la boucle graphique. Si la capture native est indisponible, le chemin egui conserve une précision à l’image. Seul le mode standard est jouable. La parité complète avec le client C# et la lecture des replays .osr restent à réaliser.

## Vérifier

~~~powershell
cargo fmt --all -- --check
cargo clippy --release --workspace --all-targets --locked -- -D warnings
cargo test --release --workspace --locked
cargo run --release --locked -p ritsu-desktop -- --self-test
~~~

Ajouter un chemin de skin après `--self-test` pour vérifier son chargement. Utiliser `--self-test-fail` à la place pour laisser passer les notes et vérifier le redémarrage. Le test standard ouvre une fenêtre avec son, utilise un profil temporaire, injecte des entrées, vérifie les dix redémarrages et compare les jugements de Pulse avec la relecture. Il écrit des captures PNG du jeu dans le dossier temporaire du système. Aucun accès aux scores de l’installation classique.

Pour vérifier la liaison avec un profil temporaire, exécuter `./builds/Ritsu-Windows/ritsu-desktop.exe --self-test-lazer "$env:APPDATA/osu"` après la création du paquet. Ce test analyse toutes les difficultés standard référencées, lance un morceau, puis vérifie la mise à jour, la réouverture et la déconnexion.

### Comparaison objet par objet

Depuis le dépôt, avec les DLL de référence compilées (voir docs/status.md), exécuter `./tools/compare.ps1`. Le script teste trois difficultés sur quatre séquences générées. Pour une partie enregistrée dans le profil Rust, utiliser `./tools/compare.ps1 -Map 'chemin/vers/map.osu' -Trace 'chemin/vers/v2-….json'`. Le chemin du fichier sans extension de lazer est accepté. Le contenu de la map doit correspondre au replay v2 ou v3.

Les deux moteurs reçoivent les mêmes événements. L’adaptateur C# sans fenêtre s’appuie sur les DLL Ritsu pour les trajectoires, fenêtres de frappe, rotations, score et santé. Il simule lui-même le routage des touches et le suivi. Un écart donne l’objet, son sous-index (0 pour une tête, un cercle ou un spinner), le jugement, le temps, la vie et le score. Le script échoue si une différence est détectée. Les limites de cet essai sont détaillées dans le suivi.

`./builds/Ritsu-Windows/ritsu-desktop.exe --self-test-live` vérifie les paramètres et une interruption volontaire du rendu avec un profil temporaire. Garder la fenêtre au premier plan.

[Suivi des vérifications](docs/status.md) · [Plan approuvé](docs/ritsu-rust-mvp.md) · [Plan général](docs/ritsu-rust.md)

### Mesure reproductible sous Windows

Depuis le dossier du jeu, lancer `./ritsu-desktop.exe --bench` pour la démo, ou `./ritsu-desktop.exe --bench "chemin du skin" "$env:APPDATA\osu" "titre difficulté"` dans PowerShell. Le dernier argument filtre une partie du titre et de la difficulté concaténés. Sans filtre, la difficulté de plus forte densité moyenne est choisie.

Le test utilise un profil temporaire, une visée synthétique, une vie rétablie en continu et le son à zéro. Il mesure jusqu’à 20 secondes en plein écran à 1 000 FPS sans VSync. Échap arrête le test. La sortie d’erreur indique par seconde les FPS de la boucle, les intervalles médian et p99, l’attente moyenne du limiteur et le temps moyen du rappel CPU hors présentation. Le test ne mesure ni les images effectivement affichées par la dalle ni la latence physique.

Pour contrôler visuellement un virage et un croisement, lancer `./ritsu-desktop.exe --self-test "chemin du skin" --curve`. Sans skin, utiliser `./ritsu-desktop.exe --self-test --curve`. Le test modifie seulement la copie temporaire de Pulse et écrit ses captures dans le dossier temporaire Windows.

## Crédits

Le logo et le fond Silk proviennent du client C# de Ritsu. [Crédits et licence du menu](crates/client/assets/menu/LICENCE.txt).

Polices : [Nunito](crates/framework/assets/fonts/Nunito-OFL.txt), The Nunito Project Authors, et [Noto Sans JP](crates/framework/assets/fonts/NotoSansJP-OFL.txt), Adobe, sous SIL Open Font License 1.1. Fichiers d’origine de Google Fonts, sans modification.

Icônes des mods : osu-resources, ppy, sous CC BY-NC 4.0, et dessins du client C# de Ritsu. [Crédits et licence des mods](crates/client/assets/mods/LICENCE.txt).

Icônes : tracés de [Lucide](crates/framework/assets/Lucide-ISC.txt) 0.468, licence ISC, remplis et adaptés pour Ritsu.

Références de conception et règles issues du travail de ppy, osu!framework, du fork Torii et de Ritsu. Voir [la licence de la référence](docs/LICENCE-ppy.txt). Le morceau de démonstration et ses sons sont générés localement. Les dépendances et leurs versions sont répertoriées dans Cargo.lock. Vérifier les licences et mentions de chaque dépendance avant toute distribution publique.
