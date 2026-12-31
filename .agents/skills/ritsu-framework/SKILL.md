---
name: ritsu-framework
description: Concevoir, implémenter ou revoir des composants visuels dans Ritsu Rust. Utiliser pour les contrôles egui, les écrans Lazer et Stable, le HUD, les overlays, les animations, le rendu des skins et le branchement des actions. Pour les choix visuels validés, consulter le guide ritsu-ui.
---

# Ritsu Framework

Depuis la racine Cargo, repérer l’écran voisin et lire son appelant. Le guide [ritsu-ui](../ritsu-ui/SKILL.md) fournit les références approuvées. Dessiner leur comportement avec les primitives Rust ci-dessous.

Pour porter ou créer un écran 4.0, lire d’abord [Porter ou créer un écran 4.0](references/ecran-4.0.md) : rangement des fichiers, exemple complet, branchement, pièges et captures, icônes, notifications, d’après le menu principal, la barre du haut et Song Select validés.

## Choisir le bon niveau

| Besoin | Point de départ | Exemple en production |
| --- | --- | --- |
| Espacement, grille, jauge, texte ancré | [Region, Track, Text et colors](../../../crates/framework/src/ui/mod.rs) | [HUD](../../../crates/client/src/gameplay/hud.rs) |
| Texte des écrans 4.0 : graisse, japonais, coupe avec « … », chiffres fixes | [Label](../../../crates/framework/src/ui/label.rs) | [Galerie](../../../crates/client/examples/gallery.rs) |
| Surface droite ou inclinée, dégradé, image, contour, ombre, clic sur la forme | [Panel, Gradient, Picture](../../../crates/framework/src/ui/panel.rs) | [Galerie](../../../crates/client/examples/gallery.rs) |
| Infobulle sur une zone sans focus (Sense::hover) ou une commande accessible au clavier | [kit::hint et kit::tip](../../../crates/framework/src/ui/kit/tip.rs) | [Stats de Song Select](../../../crates/client/src/song_select/modern/info.rs) |
| Bouton, choix visibles, liste déroulante, longue liste, interrupteur, curseur, intervalle, infobulle des écrans 4.0 | [kit](../../../crates/framework/src/ui/kit.rs) | [Galerie](../../../crates/client/examples/gallery.rs) |
| Texte affiché, valeur insérée, pluriel | [ritsu-lang](../../../crates/lang/src/lib.rs) et ses [fichiers par langue](../../../crates/lang/texts) | [Menu](../../../crates/client/src/menu/draw.rs) |
| Icône | [Drawing](../../../crates/framework/src/ui/drawing.rs) | [Boutons du menu](../../../crates/client/src/menu/draw.rs) |
| Champ de texte dans la police de Ritsu | [kit::Field](../../../crates/framework/src/ui/kit/field.rs) | [Recherche](../../../crates/client/src/finder/draw.rs), [playlist](../../../crates/client/src/media/player.rs) |
| Réglages | [settings](../../../crates/client/src/settings.rs) | [desktop](../../../crates/desktop/src/settings.rs) |
| Recherche globale : écrans, maps, réglages, commandes | [finder](../../../crates/client/src/finder.rs) | [desktop](../../../crates/desktop/src/commands.rs) |
| Panneau sur un côté, l’écran répond toujours, lignes à déplacer | [queue](../../../crates/client/src/queue.rs) | [Song Select et menu](../../../crates/client/src/lib.rs) |
| Écran posé sur un autre, effet montré avant le clic | [mods](../../../crates/client/src/mods.rs) | [Song Select](../../../crates/client/src/song_select/modern/mods.rs) |
| Boutons du bas d’un écran, dont celui d’un panneau ouvert (`open`) ou de la suite (`strong`) | [footer](../../../crates/client/src/footer.rs) | [Résultats](../../../crates/client/src/results/modern.rs) |
| Disposition propre à un look (Ritsu, Lazer, Stable), images du skin dans un écran | [looks](../../../crates/contracts/src/interface/looks.rs), [select](../../../crates/client/src/skin/select.rs) | [Résultats Stable](../../../crates/client/src/results/stable.rs) |
| Réglages rapides pendant le lancement ou la pause | [quick](../../../crates/client/src/quick.rs) | [Lancement](../../../crates/client/src/launch.rs) |
| Données d’une partie : essais, pauses, erreurs, clics | [run](../../../crates/contracts/src/run.rs), [review](../../../crates/core/src/review.rs) | [Analyse](../../../crates/client/src/results/analysis.rs), [desktop](../../../crates/desktop/src/run.rs) |
| Forme et texte inclinés d’un angle | [turned](../../../crates/framework/src/ui/label.rs) | [Rangs](../../../crates/client/src/results/ring.rs) |
| Menu d’actions au clic droit | [kit::Menu, Entry](../../../crates/framework/src/ui/kit/menu.rs) | [Cartes du menu](../../../crates/client/src/menu.rs) |
| Petit panneau sous le bouton qui l’ouvre | [kit::Bubble](../../../crates/framework/src/ui/kit/bubble.rs) | [Conditions](../../../crates/client/src/shelf/rule.rs) |
| Longue page à sections, onglets qui suivent le défilement, panneau de réglages, dispositions au choix | [profile](../../../crates/client/src/profile.rs) | [Parties de la page](../../../crates/client/src/profile/), [desktop](../../../crates/desktop/src/page.rs) |
| Chiffres d’un profil, calculés hors de l’écran | [report](../../../crates/contracts/src/profiles/report.rs), [page](../../../crates/contracts/src/profiles/page.rs) | [desktop](../../../crates/desktop/src/page.rs) |
| Atelier : en-tête, colonnes, scène, historique, question avant de partir | [bench](../../../crates/client/src/bench.rs) | [Skin](../../../crates/client/src/workshop.rs), [interface](../../../crates/client/src/settings/atelier.rs) |
| Déplacer les parties d’un écran | [arrange](../../../crates/client/src/arrange.rs) | [Edit](../../../crates/client/src/settings/edit.rs), [HUD d’un skin](../../../crates/client/src/settings/atelier/desk.rs) |
| Menu pour ranger une liste (à la main, A–Z, fréquents, étoile) | [MenuOrder](../../../crates/client/src/commands.rs) | [Tri, groupe, collection](../../../crates/client/src/library/panel.rs) |
| Fenêtre centrée avec un bilan, calculé hors de l’écran | [skill_card](../../../crates/client/src/skill_card.rs) | [desktop](../../../crates/desktop/src/commands/skills.rs) |
| Paliers et progression d’un profil | [achievements](../../../crates/contracts/src/profiles/achievements.rs) | [Section Succès](../../../crates/client/src/profile/achievements.rs) |
| Badge de rang | [map_panel::grade_pill](../../../crates/client/src/map_panel.rs) | [Lignes du profil](../../../crates/client/src/profile/rows.rs) |
| Notification, avec ou sans bouton | [notices](../../../crates/client/src/notices.rs) | [Décalage audio](../../../crates/desktop/src/profiles.rs) |
| Rythme, refrain, volume par bande | [Beat](../../../crates/contracts/src/home.rs), [PreviewPlayer::levels](../../../crates/framework/src/preview.rs) | [Musique du menu](../../../crates/client/src/menu/music.rs), [desktop](../../../crates/desktop/src/home.rs) |
| Impacts de prévisualisation | [Audio::preview_effects](../../../crates/framework/src/lib.rs) | [Skin Workshop](../../../crates/desktop/src/workshop/hits.rs), [test de lecture et de déplacement](../../../crates/desktop/src/workshop/tests.rs) |
| Volumes, sourdines, fondus et filtres de la musique | [mixer](../../../crates/framework/src/mixer.rs), [shape](../../../crates/framework/src/shape.rs) | [Cadrans](../../../crates/client/src/volume.rs), [desktop](../../../crates/desktop/src/volume.rs) |
| Sons de l’interface | [cue](../../../crates/framework/src/ui/cue.rs), [voices](../../../crates/framework/src/voices.rs) | [Écrans](../../../crates/client/src/cues.rs), [desktop](../../../crates/desktop/src/volume.rs) |
| Clic, survol, anneau de focus, Échap | [press](../../../crates/framework/src/ui/press.rs) | [kit](../../../crates/framework/src/ui/kit/button.rs) |
| Set, difficulté et groupe, en Slanted ou Classic | [map_panel](../../../crates/client/src/map_panel.rs) | [Galerie](../../../crates/client/examples/gallery.rs) |
| Animation qui reprend en cours de route | [motion](../../../crates/framework/src/ui/motion.rs) | [Menu](../../../crates/client/src/menu.rs) |
| Arrivée d’un écran, d’une fenêtre ou d’une ligne, bouton qui s’enfonce, nombre qui compte | [motion](../../../crates/framework/src/ui/motion.rs) : `come`, `pop`, `squash`, `count` | [Bilan](../../../crates/client/src/skill_card.rs), [boutons du bas](../../../crates/client/src/footer.rs) |
| Nombre déjà dessiné qu’un clic permet de taper | [kit::Typed](../../../crates/framework/src/ui/kit/number.rs) | [Résultats](../../../crates/client/src/results/modern.rs) |
| Partie inventée dont les valeurs restent possibles | [simulation](../../../crates/contracts/src/simulation.rs) | [Écran](../../../crates/client/src/results/simulate.rs), [desktop](../../../crates/desktop/src/analysis.rs) |
| Photo d’un profil, ou sa première lettre | [faces](../../../crates/client/src/faces.rs) | [Classement en jeu](../../../crates/client/src/gameplay/extras.rs) |
| Chiffres dessinés par un skin | `cached_number`, `NumberSlot` dans [skin.rs](../../../crates/client/src/skin.rs) | [HUD des skins](../../../crates/client/src/gameplay/hud/legacy.rs) |
| Changer de skin sans arrêter la partie | [skin_switch](../../../crates/desktop/src/skin_switch.rs) | `Client::change_visuals` dans [lib.rs](../../../crates/client/src/lib.rs) |
| Question avant une étape, avec ou sans champ | `Question` dans [bench](../../../crates/client/src/bench.rs) | [Setup](../../../crates/client/src/settings/setup.rs) |
| Reprendre les réglages ou les collections d’un autre client | [clients](../../../crates/contracts/src/clients.rs) | [Carte](../../../crates/client/src/settings/setup.rs), [desktop](../../../crates/desktop/src/clients.rs) |
| Erreur pendant une image : retour au menu et compte rendu | [guard](../../../crates/desktop/src/guard.rs) | [Notification](../../../crates/client/src/notices.rs) |
| Shift, Ctrl, Alt et autres touches qu’egui ne donne pas | [keyboard](../../../crates/framework/src/keyboard.rs) : `spare_name`, `modifier` | [Choix d’une touche](../../../crates/client/src/settings/keys.rs) |
| Mêmes besoins dans les écrans d’avant 4.0 | [controls](../../../crates/framework/src/ui/controls.rs) et [paint](../../../crates/framework/src/ui/paint.rs) | [Skin Workshop](../../../crates/client/src/workshop/gallery.rs), [résultats](../../../crates/client/src/results.rs) |
| Fond, texture ou arbre de drawables | [scene](../../../crates/framework/src/scene.rs), adaptateur scene_egui | [Scène du client](../../../crates/client/src/scene.rs) |
| Liste de maps, sélection, regroupement | [Carousel](../../../crates/client/src/carousel.rs), puis [paint](../../../crates/client/src/carousel/paint.rs) | presentation/lazer.rs et presentation/stable.rs dans crates/client/src |
| Navigation, paramètres et actions | [Client](../../../crates/client/src/lib.rs), [contrats](../../../crates/contracts/src/lib.rs) | [Top bar](../../../crates/client/src/topbar.rs), [desktop](../../../crates/desktop/src/main.rs) |

Pour deux couleurs dans une même forme (ligne sous un bouton, case d’icône), peindre un seul Panel avec `Gradient::foot` ou `Gradient::start`. Deux formes superposées laissent un liseré coloré sur les bords.

Un blanc transparent de la démo paraît trop clair avec `from_white_alpha`. Mélanger la couleur du fond et le blanc avec `lerp_to_gamma`, comme `veil` dans [profile](../../../crates/client/src/profile.rs).

Conserver les règles de jeu dans core. Ensuite, une seule question : ce code sait-il ce qu’est une beatmap, un profil, un score ou un skin ?

| Réponse | Place |
| --- | --- |
| Non : forme, texte, couleur, animation, bouton, liste, curseur, fenêtre flottante | framework, sous `ui` |
| Oui, et plusieurs écrans l’utilisent : panneau de map, étoiles, mod, ligne de score, ligne de file | client, composant partagé |
| Oui, un seul écran | client, module de cet écran |
| Fichiers, profil sur disque, réseau | desktop |
| Phrase lue par le joueur | lang, un fichier par langue |

Un composant du framework reçoit des textes, des couleurs et des nombres, jamais `MapInfo` ni `Settings`. Dessiner toute surface avec Panel, sans nouveau maillage dans un écran. `slanted()` donne l’angle de Ritsu, et le rectangle comprend l’inclinaison. Tester le clic avec `Panel::contains`.

Écrire les nouveaux écrans avec `Label` (Nunito, SemiBold par défaut, `bold()` pour les titres et les boutons). `Text` et `paint::text` gardent la police d’egui pour les écrans actuels et disparaîtront avec eux. Donner à `Label::paint` la cellule du texte : un nom trop long se coupe tout seul. Employer `tabular()` pour un nombre qui change sur place.

Règles communes aux contrôles de `kit` :

- Donner un `Id` stable, le rectangle et l’unité de `Grid` (192 × 108). Un réglage se déclare avec `usual(..)` : flèche dorée, Suppr et double clic sur la poignée y reviennent.
- Un nombre se tape en cliquant dessus, ou avec Entrée sur son curseur. Entrée, Tab, haut, bas et un clic ailleurs valident. Échap annule.
- L’anneau lilas n’apparaît qu’au clavier. Après un clic, Entrée et Espace reviennent à l’écran.
- Appeler `escape(ctx, id)` à chaque image pour tout ce qui est ouvert, écran compris. Une pression ferme seulement l’élément ouvert en dernier. Ne pas lire Échap directement dans un nouvel écran.
- Animer avec les fonctions de `motion`, qui suivent les quatre niveaux d’animation. Pour un déplacement calculé à la main, tester `motion::moves` (faux en Léger et Aucune). Pour une animation calculée avec l’heure, tester `motion::reduced`. Voir « Animer » dans [ecran-4.0.md](references/ecran-4.0.md).
- Dans une liste, passer `Sense::CLICK` à `press_with` : les lignes ne deviennent pas des arrêts de Tab.
- Ne pas appeler le contexte egui dans une fermeture `memory_mut`, `data_mut` ou `input_mut` : l’application se bloque. Avant de modifier une valeur par défaut, vérifier ses autres appels. Un habillage spécifique à Stable reste dans sa présentation.

## Composer et brancher

Exemple dans un module client avec un rectangle déjà réservé. Les unités sont des points logiques, space(2) vaut 8. Track::Fr partage la place restante après les pistes fixes et les intervalles.

```rust
use ritsu_framework::ui::{Region, Track, space};
let [details, ranking] = Region::new(rect).pad(space(1))
    .row(space(2), [Track::Fr(1.), Track::Fr(1.)]);
if crate::controls::tab_at(ui, details.rect, "Details", *show_details).clicked() {
    *show_details = true;
}
if crate::controls::tab_at(ui, ranking.rect, "Ranking", !*show_details).clicked() {
    *show_details = false;
}
```

- Ici show_details est un &mut bool détenu par l’écran. Garder l’état au-delà de la frame. Pour les lignes réordonnées, dériver les identifiants egui de la difficulté ou du groupe. Employer le même rectangle transformé pour le rendu et le clic.
- Pour le menu principal, suivre View → Item → Choice dans [menu.rs](../../../crates/client/src/menu.rs), puis Destination ou Action dans Client. Create ouvre l’éditeur, les deux ateliers et Mapperatorinator. La recherche de maps appartient à la barre supérieure (Destination dans topbar.rs). Tester clic, raccourcis et retour de Create.
- Dans presentation/lazer.rs, utiliser star_ink pour le cercle de la difficulté et le texte du badge. star_color sert au fond et à la bordure. Vérifier une difficulté claire et une autre au-dessus de 10 étoiles.
- Pour une action de navigation, vérifier la résolution dans Client. Si elle touche les données, suivre Action jusqu’au dispatcher desktop et vérifier aussi mode_browser.rs. Préserver les raccourcis et le retour Échap. Un overlay doit capter l’entrée avant l’écran de fond. Voir underlay dans client/src/lib.rs.
- Pour une préférence persistante, vérifier Settings et ses valeurs par défaut dans contracts, sa ligne dans [tree.rs](../../../crates/client/src/settings/tree.rs), ses textes `set.<clé>` et le consommateur effectif. Voir « Réglages » dans [ecran-4.0.md](references/ecran-4.0.md). Tester le chargement d’un ancien profil.
- Pour une image de liste, suivre carousel/thumbnails.rs. Limiter le travail aux lignes visibles, réutiliser les textures, ignorer les résultats périmés et prévoir le rendu sans image. Pour un élément de skin, vérifier le repli sans asset et la position avec des valeurs de largeur différente. Conserver les données de layout non reconnues.
- Pour une transition, examiner menu.rs avant d’ajouter une animation. Vérifier la reprise en cours de mouvement, la réduction des animations et le survol dans les dimensions finales. Changer de présentation ou de filtre ne doit pas redémarrer une piste inchangée.

## Vérifier et enrichir

Comparer un composant avec l’aperçu 4.0 dans la galerie : `cargo run --release -p ritsu-client --example gallery`. Ajouter un chemin PNG enregistre la page et quitte. Ajouter ensuite `list`, `typing` ou `focus` ouvre cet état avant la capture. `RITSU_RENDERER=auto` ou `dx11` choisit le moteur : vérifier les deux.

Tester le composant puis son usage. Pour le carrousel, commencer par `cargo test --release --locked -p ritsu-client carousel`. Pour un changement de routage, vérifier également ritsu-desktop. Faire `cargo fmt --all -- --check` et suivre les contrôles du README. Distinguer tests automatisés et observation en jeu. Selon la surface touchée, contrôler fenêtre étroite et plein écran, clavier et souris, liste vide et chargée, Stable et Lazer, skin intégré et skin importé.

Quand une API commune change ou qu’un motif est réutilisé, corriger la ligne correspondante avec son appel réel et son test. Retirer les exemples obsolètes. Reporter les décisions visuelles dans ritsu-ui après validation de Nathan. Garder l’historique des sessions dans ai-workspace.
