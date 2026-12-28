# Porter ou créer un écran 4.0

Modèles validés par Nathan : le menu principal (24 décembre 2026), puis la barre du haut, les icônes, la recherche, Song Select, l’écran des mods, puis le lancement, le HUD, la pause et les résultats (25 décembre 2026), puis les guides (26 décembre 2026), puis les looks (27 décembre 2026), puis la simulation, les animations et les skins en jeu (28 décembre 2026). Lire ce guide avant de commencer un écran, puis ouvrir le fichier voisin du menu ou de la barre quand une étape s’y réfère. Les choix visuels sont dans « Approved: 4.0 main menu », « Approved: 4.0 top bar and icons » et « Approved: 4.0 search » du guide ritsu-ui.

## Ranger le code

Créer dans `client/src` un module `<écran>.rs` et un dossier `<écran>/`. Séparer ce qui se calcule de ce qui se dessine : les deux premiers fichiers se testent sans fenêtre.

| Fichier du menu | Contient | Ne contient pas |
| --- | --- | --- |
| [state.rs](../../../../crates/client/src/menu/state.rs) | Vues (`View`), éléments (`Item`), ordre et déplacement au clavier (`walk`, `tab`) | Aucun rectangle ni dessin |
| [layout.rs](../../../../crates/client/src/menu/layout.rs) | `Frame` : rectangles et tailles pour toute fenêtre | Aucun dessin, aucun état |
| [draw.rs](../../../../crates/client/src/menu/draw.rs) | Dessin d’un bouton ou d’une carte, à partir d’un rectangle et d’une valeur de survol | Aucune décision |
| [menu.rs](../../../../crates/client/src/menu.rs) | État entre deux images, touches, survol, ordre du dessin, `Choice` renvoyé | Aucun fichier ni réseau |
| [tests.rs](../../../../crates/client/src/menu/tests.rs) | `Player`, un joueur simulé | |

Ce que l’écran affiche arrive dans une structure empruntée (`Home`). Ce que le joueur demande sort dans un `Choice`. L’écran n’appelle jamais desktop.

## Exemple complet

Un bouton incliné avec dessin, infobulle, menu au clic droit et Échap. Ses textes sont en dur pour rester court : dans un écran, utiliser `tr`. `ui` couvre l’écran, `active` vaut faux quand une fenêtre est ouverte par-dessus.

```rust
use egui::{Align2, Id, Rect, Ui, vec2};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region,
    colors::*,
    drawing, escape,
    kit::{self, Entry, Menu},
    press,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    None,
    Back,
    Play,
    Remove,
}

/// Où tout se place. Rien n'est dessiné ici, donc testable à toutes les tailles.
struct Frame {
    u: f32,
    play: Rect,
}
impl Frame {
    fn new(screen: Rect) -> Self {
        let u = Grid::new(screen).unit;
        let play = Rect::from_center_size(screen.center(), vec2(36., 9.) * u);
        Self { u, play }
    }
}

fn show(ui: &Ui, active: bool) -> Choice {
    let id = Id::new("example-screen");
    let Frame { u, play } = Frame::new(ui.max_rect());
    // L'écran d'abord : un menu ouvert ensuite prendra Échap avant lui.
    let back = escape(ui.ctx(), id);

    let shape = Panel::new(SURFACE).rounded(u).slanted();
    let hit = press(ui, id.with("play"), &shape, play);
    let p = ui.painter();
    Panel::new(SURFACE.lerp_to_gamma(RAISED, hit.hover))
        .rounded(u)
        .slanted()
        .paint(p, Region::new(play));
    drawing::PLAY.paint(
        p,
        play.left_center() + vec2(5. * u, 0.),
        4. * u,
        TEXT,
        0.,
    );
    let cell = Region::new(play.with_min_x(play.left() + 9. * u)).pad_xy(2. * u, 0.);
    Label::new(2. * u, TEXT)
        .bold()
        .paint(p, cell, Align2::LEFT_CENTER, "Play it again");
    hit.ring(p, shape, play, u);
    kit::tip(ui, &hit, u, "Play it again  R");

    let menu = id.with("menu");
    if hit.secondary {
        Menu::open(
            ui.ctx(),
            menu,
            ui.input(|i| i.pointer.latest_pos())
                .unwrap_or(play.center()),
        );
    }
    // À chaque image, même fermé : il rend l'entrée choisie une seule fois.
    let entries = [
        Entry::new("Play", drawing::PLAY),
        Entry::new("Remove", drawing::TRASH).danger(),
    ];
    match Menu::show(ui, menu, u, &entries) {
        Some(0) => return Choice::Play,
        Some(_) => return Choice::Remove,
        None => {}
    }
    if !active || Menu::is_open(ui.ctx()) {
        Choice::None
    } else if back {
        Choice::Back
    } else if hit.clicked {
        Choice::Play
    } else {
        Choice::None
    }
}
```

## Outils ajoutés avec le menu

| Besoin | Appel | À savoir |
| --- | --- | --- |
| Icône | `drawing::GEAR.paint(p, centre, taille, TEXT, angle)` | Voir « Icônes » plus bas |
| Actions au clic droit | `Menu::open`, puis `Menu::show` à chaque image | Un seul menu à la fois. `danger()` : rouge, sous un trait. Tester `Menu::is_open` avant de lire les touches de l’écran |
| Suivre le rythme | `Chart::beat(ms)` renvoie `Beat { index, phase, length_ms, kiai }` | Règle dans [pulse.rs](../../../../crates/core/src/pulse.rs). `None` sans tempo utilisable |
| Volume par bande | `PreviewPlayer::levels(&mut [f32])`, de 0 à 1, du grave à l’aigu | Zéro en pause. Desktop le lit, l’écran le reçoit |
| Ranger la barre du haut | `topbar::tuck(ctx, bool)` | L’appeler à chaque image. La barre reste visible si l’une de ses fenêtres est ouverte |
| Molette = volume sur un écran | `let_wheel_set_volume(ctx, Wheel::Volume)` à chaque image | Seulement là où rien ne défile sous le pointeur. Tester `wheel_now` : la barre a pu demander le volume général avant |
| Étouffer la musique tant que quelque chose est ouvert | `audio.hold_duck("nom", ouvert.then_some(Duck::DIALOG))` à chaque image | `duck_for` pour un moment. Sans effet si le volume des effets est à zéro |
| Jouer un son | `hit_*` pour une frappe, `jingle` pour un son du skin | Passer le volume propre au son, jamais ceux des paramètres : le mélangeur les applique, même en cours de lecture |
| Son d’un composant | Rien à faire : survol et clic sont automatiques. `cue::voice(ctx, id, Voice::BUTTON)` pour un bouton peint à la main, `Voice(survol, clic)` pour d’autres sons | À appeler à chaque image, le premier appel gagne. Ce qui se glisse ou couvre l’écran reste muet et se dit avec `play` |
| Son d’un écran | `cue::play(ctx, Cue::Set)` une seule fois, au moment de l’action | Un son qui répond au clic remplace le clic habituel. Nouveau panneau ou écran : ajouter son bit dans [cues.rs](../../../../crates/client/src/cues.rs) |
| Nouveau son | Une entrée dans `Cue` et `ALL`, sa recette dans `voices.rs`, avec des notes de `step` | Fréquent = discret (−20 à −28 dB). Aucun fichier audio, aucun échantillon d’osu! |
| Changer de morceau | `preview_music(musique, ms, Entrance::Change)` | Lâcher l’ancien `PreviewPlayer` le fait sortir en fondu. `cut` l’arrête net |
| Afficher ce qui tient | `fit` dans [draw.rs](../../../../crates/client/src/menu/draw.rs) | Compter le reste avec « +n », ne jamais déborder. Propre au menu : le sortir dans un module partagé dès qu’un second écran en a besoin |

Couleurs, étoiles et mods : reprendre `star_color`, `star_ink`, `map_panel::pill` et les couleurs de mods de `mods`.

## Icônes

Toutes les icônes sont dans [drawing.rs](../../../../crates/framework/src/ui/drawing.rs), tracées dans un carré de 24 et dessinées comme des lettres. Y ajouter la nouvelle plutôt que dans l’écran, et jamais en image.

| Forme | Déclaration | Exemple |
| --- | --- | --- |
| Remplie, le cas courant | `Drawing::full("M…Z")` | `FOLDER` |
| Au trait, quand le vide porte le sens | `Drawing::line("M…")` | `CIRCLED_ONE` : cercle et 1 du bouton Play |
| Creux dans une forme remplie | `Drawing::full("M…Z").cut("M…")` | `GEAR` |

- Partir d’un tracé Lucide et garder son crédit (`assets/Lucide-ISC.txt`). Commandes lues : M L H V C S A Z, en majuscules et minuscules. Pas de Q ni T.
- Ajouter la constante à `ALL` : les tests vérifient alors son tracé.
- Mettre les traits droits sur les coordonnées du carré, le dessin les cale sur des pixels entiers. Regarder l’icône à sa taille réelle dans une capture, agrandie sans lissage.
- Pour un blanc transparent, ne pas utiliser `Color32::from_white_alpha`, qui éclaircit trop. Prendre `white` dans [topbar/draw.rs](../../../../crates/client/src/topbar/draw.rs) ou `TEXT.gamma_multiply`.

## Barre du haut, panneaux et notifications

| Besoin | Appel | À savoir |
| --- | --- | --- |
| Hauteur prise par la barre | `topbar::height(ctx)` | Laisser cette place en haut de l’écran |
| Barre sur un écran à part | `topbar::show(ctx, Destination::…, enabled)` | Sans musique ni notifications. Les autres écrans passent par `top_bar` de `Client` |
| Nouvelle destination | `Destination` dans [topbar.rs](../../../../crates/client/src/topbar.rs), puis sa résolution dans [lib.rs](../../../../crates/client/src/lib.rs) | Tester dans `every_button_leads_where_it_says` |
| Savoir si un panneau couvre l’écran | `topbar::is_open(ctx)` | Ne lire aucune touche de l’écran tant que c’est vrai |
| Rien ne réagit derrière un panneau | `shield` dans topbar.rs | Un clic dehors ferme le panneau et ne fait que ça |
| Ordre de la partie droite | `BarPart` et `InterfaceSettings::bar` dans [interface.rs](../../../../crates/contracts/src/interface.rs) | Passer par `Frame`, ne jamais supposer qui est à droite de qui |
| Place selon la largeur | `Level` dans [layout.rs](../../../../crates/client/src/topbar/layout.rs) | Cacher des textes dans un ordre fixe, jamais un bouton |
| Dire quelque chose au joueur | `Client::notify`, `warn` pour un problème, `note` sans carte, `say` pour un message qui ne reste pas dans la liste | Pendant une partie, les cartes attendent la fin |

Un message d’erreur nomme l’objet, dit ce qui s’est passé et ce que le jeu fait à la place. Ne pas montrer tel quel le texte de Windows quand la cause est connue : « X.osk is no longer in Downloads. Using Argon until you choose another skin. »

Pour les captures de la barre et de ses panneaux : `--self-test-bar`, avec les mêmes arguments que `--self-test-menu`, d’après [bar_check.rs](../../../../crates/desktop/src/bar_check.rs).

## Écrire les textes

Aucun texte affiché ne s’écrit dans le code d’un écran 4.0. Chaque langue a un fichier dans [crates/lang/texts](../../../../crates/lang/texts), et l’anglais (`en.json`) est la référence. Un texte absent d’une autre langue s’affiche en anglais.

| Texte | Appel | Dans le fichier |
| --- | --- | --- |
| Fixe | `tr("menu.play")` | `"play": "jouer"` |
| Avec une valeur | `fill("queue.next", &[("title", &map.title)])` | `"next": "Ensuite : {title}"` |
| Selon un nombre | `count("queue.beatmaps", n)` | `"beatmaps": { "one": "{n} beatmap", "other": "{n} beatmaps" }` |

- Ranger les clés par écran ou par objet (`menu`, `queue`, `tip`). Écrire la phrase entière dans le fichier, jamais des morceaux à coller : l’ordre des mots change d’une langue à l’autre.
- Écrire la clé en toutes lettres dans l’appel : le test `every_text_asked_by_the_code_exists` la cherche dans le code.
- Demander le texte à chaque image. Un texte gardé en mémoire reste dans l’ancienne langue.
- Ne pas dériver un `Id` egui d’un texte traduit. Mettre une majuscule avec `chars()`, « é » occupe deux octets.
- En français, tutoyer le joueur (« ta dernière partie », « Dépose… »), choix de Nathan du 24 décembre 2026. Cela vaut pour tous les écrans et les guides. Le test `french_speaks_to_the_player_as_tu` le vérifie. Mettre une espace insécable avant « ? », « : » et « % ».
- Garder en anglais les noms des mods, pp, combo et les noms d’écrans pas encore traduits.
- Vérifier que chaque langue tient, comme `every_language_fits_on_the_buttons`, et que rien ne passe sous un élément voisin, comme `no_name_goes_behind_the_logo`. Regarder aussi une capture en français : c’est elle qui a révélé ce second cas. Dans un test, choisir la langue avec `ritsu_lang::with("fr", || …)` et jamais avec `set`, qui changerait les tests voisins.
- Un nouveau texte s’écrit dans les onze langues. Un oubli s’affiche en anglais, sans erreur. Une forme par ligne de pluriel : `one`, `few`, `many` en polonais et en russe, une seule en japonais, coréen et chinois.
- Boucler sur `ritsu_lang::all()` dans les tests de place, et rassembler tous les textes coupés avant d’échouer : [`painted`](../../../../crates/framework/src/ui/label.rs) donne `cut` pour chacun. Exemple : `the_menu_that_orders_a_list_says_everything_in_every_language`. Donner la vraie largeur du menu, sinon le test passe à tort.
- Raccourcir la traduction plutôt que la taille du texte. Une note se coupe en lignes avec `Label::lines`.
- Pour une nouvelle langue, déposer `texts/<code>.json` avec `language.name` et `language.plural` (`one`, `zero-one`, `none`, `east-slavic`, `polish` ou `czech`). Elle apparaît seule dans Settings → General → Language. Une langue dont les pluriels suivent une autre règle demande une ligne dans `form`.

## Brancher une action

Pour Continue, dans l’ordre :

1. `Choice::Continue(Resume)` renvoyé par l’écran.
2. `Client` le transforme en `Action::Continue` dans [lib.rs](../../../../crates/client/src/lib.rs). Une simple navigation s’arrête là.
3. `App::command` dans [main.rs](../../../../crates/desktop/src/main.rs) appelle `continue_play` de [home.rs](../../../../crates/desktop/src/home.rs).
4. `home_frame` prépare les données et les donne à `Client` avec `set_home` et `set_music`.

Garder en cache ce qui parcourt la bibliothèque ou l’historique, avec une clé qui change quand la source change (`last_play`). Un fichier de profil abîmé est ignoré et laissé en place.

Pour une touche, ajouter une `Command` dans [shortcuts.rs](../../../../crates/client/src/settings/shortcuts.rs) et la lire avec `consume`. Une touche déjà choisie par le joueur garde la priorité. Afficher `Command::active(ctx).label()` dans l’infobulle, pour qu’elle suive la touche du joueur.

## Pièges rencontrés

- `slanted()` peint dans le rectangle donné. Pour des boutons qui se touchent, élargir le rectangle peint avec `layout::slanted` et utiliser ce même rectangle pour `Panel::contains`.
- Demander une nouvelle image tant que quelque chose bouge. Pour une attente, utiliser `request_repaint_after`, comme le retour au logo seul après six secondes.
- Au niveau « Aucune », ne pas seulement figer : vider aussi les particules et ignorer le rythme.
- Les crates client, framework et lang sont en édition 2024, contracts, core et desktop en 2021 : pas de `if let … && let …` dans ces trois-là.
- Ne pas redimensionner une texture par à-coups pour un petit logo : prévoir une petite image (`small_circle`).

- Un calcul lancé par la recherche Ctrl+K continue après sa fermeture : le relever au début de `commands_frame`, avant le premier `return`.
- `popup_below_widget` prend le rectangle de la réponse. Pour un champ sans cadre, lui donner celui de la boîte entière, comme la recherche de [panel.rs](../../../../crates/client/src/library/panel.rs).

## Animer

Validé par Nathan le 28 décembre 2026. `follow` dans [lib.rs](../../../../crates/client/src/lib.rs) donne le niveau du joueur à chaque image. Les fonctions de [motion.rs](../../../../crates/framework/src/ui/motion.rs) en tiennent compte : leur donner les durées d’osu!lazer, sans les adapter.

| Besoin | Appel | À savoir |
| --- | --- | --- |
| Quelque chose arrive | `come(ctx, id, of, délai, fondu, trajet)` | Repart si `of` change, ou après une image sans lui. Rend `Come { shown, left }` |
| Une fenêtre s’ouvre | `pop(ctx, id, of)` | Grandit avec un petit rebond |
| Déplacer ce qui est dessiné | `mark` avant le dessin, puis `place(ctx, calque, repère, come.slide(..))` ou `come.zoom(..)` | Les clics sont déjà à la place finale : dessiner le rectangle à sa place, jamais décalé |
| Bouton tenu | `squash(ctx, id, tenu, survol)` | Déjà dans `kit::Button` et footer.rs |
| Nombre qui compte | `count(ctx, id)`, de 0 à 1 | Une seule fois par `id`. Pas pour une valeur que le joueur change |
| Aller et retour | `toggle`, `animate` | `pace` pour une durée calculée ailleurs |

- `left` passe sous zéro en Vivant, à cause du rebond. Prendre `left.max(0.)` quand un panneau collé au bord laisserait un vide.
- Comparer les quatre niveaux sur des captures prises **pendant** l’arrivée : une fois finis, ils se ressemblent tous. `--self-test-play` donne `come-light`, `come-normal` et `come-lively` pour cela.

## Nombre qu’on tape sur place

`Typed` se pose sur un nombre déjà dessiné. Lui donner le rectangle du texte, `usual` pour le clic droit, `max` et `decimals`. Il rend la nouvelle valeur, l’écran la demande et ne l’applique pas lui-même.

Pour des valeurs liées entre elles, suivre `Simulation` : `set` garde ce qui vient d’être tapé et ajuste le reste. Une règle nouvelle va là, avec un test sur toutes les valeurs (`a_typed_value_stays_and_the_play_is_possible`), jamais dans l’écran. Une valeur qui demande un calcul, comme les pp, reçoit le calcul en paramètre (`aim_pp`) : contracts ne connaît pas le calculateur.

## Skin : échange et chiffres

- `install_visuals` remplace tout. Pendant une partie, prendre `change_visuals`, qui garde le fond et ce que la partie sait déjà (`extras`, `player`).
- Ordre d’un échange : lire images et sons sur un fil à part, appeler `warm` à chaque image jusqu’à ce qu’il rende vrai, puis tout changer en une fois. `Audio::set_effects` change les sons sans toucher à la musique.
- Un compteur de plus dans `NumberSlot` prend des places après les autres. Ne pas déplacer celles des cercles.
- Placer un élément d’un skin d’après le code d’osu!lazer, échelles comprises : un fond de touches sans son étirement de 1,05 se décale un peu plus à chaque touche. Vérifier avec plusieurs vrais skins, Argon ne montre pas ces erreurs.

## Raccourci de plus

1. Une ligne dans `commands!` de [shortcuts.rs](../../../../crates/client/src/settings/shortcuts.rs) : portée (somme des écrans, voir le commentaire au-dessus), touche, modificateurs (1 Ctrl, 2 Maj, 4 Alt).
2. L’ajouter à la liste de `default_for` : un profil existant garde ainsi une touche qu’il utilise déjà.
3. Son nom, `keys.<Commande>`, dans les onze langues.
4. Ne pas le lire quand les réglages attendent une touche (`Client::keys_open`).

Dans un test, envoyer aussi le relâchement de la touche. Sinon le deuxième appui compte comme une répétition.

## Setup : ajouter une étape

1. Une ligne dans `STEPS` de [setup.rs](../../../../crates/client/src/settings/setup.rs), et sa page dans `Wizard::show`. Les pages y sont repérées par leur numéro : décaler les suivantes, et `leaves_alone` si besoin.
2. Le setup garde une copie des réglages (`draft`) et l’enregistre à la fin. Une étape qui change les réglages du jeu pendant ce temps passe par `follow_import`, sinon la copie les écrase. Les champs `#[serde(skip)]` de `Settings`, comme `native_keys`, s’y copient à la main.
3. Une commande donnée pendant une image bloque le passage à la page suivante de cette image : ne l’envoyer qu’une fois (`looked`).
4. Trois tests comptent les étapes : `every_page_fits_its_card`, `setup_keeps_source_and_skin_until_explicit_user_actions` et `setup_from_general_returns_to_appearance_and_preserves_selection` (desktop). Les captures sont dans `STAGES` de [settings_check.rs](../../../../crates/desktop/src/settings_check.rs).

Une question sur une carte qui appelle `move_to_top` à chaque image passe derrière elle la deuxième fois. L’attacher avec `ctx.set_sublayer(carte, question)`, et tester une deuxième ouverture au clic.

## Erreurs et cartes hors norme

- `Guard::frame` rattrape une panique du dessin. Il ne rattrape ni la mémoire pleine, ni le pilote graphique, ni une boucle sans fin : borner avant de calculer ce qui vient d’un fichier, comme `within_reason` dans [catch.rs](../../../../crates/core/src/catch.rs).
- Un écran qui garde un état ouvert doit pouvoir le quitter depuis `App::recover`.

## Tester et capturer

Écrire d’abord le test qui échoue. `Player` dans [tests.rs](../../../../crates/client/src/menu/tests.rs) avance de 20 ms par image avec un vrai `Context` : `press`, `click`, `move_to`, `wait`. Il active `reduce_motion`, donc une seule image suffit pour voir la position finale. À couvrir pour tout écran :

- chaque élément au clic et au clavier, dans chaque disposition ;
- tout dans la fenêtre, de la plus étroite à la plus large (`every_button_and_card_stays_in_the_window`) ;
- les mesures de l’aperçu en 1920 × 1080 (`full_hd_matches_the_approved_measures`) ;
- écran vide, texte trop long, saisie en cours ailleurs, fenêtre ouverte par-dessus.

Pour les captures, suivre [menu_check.rs](../../../../crates/desktop/src/menu_check.rs) : profil temporaire, son coupé, souris et clavier du joueur ignorés, arrêt après 55 s. Le dossier de sortie doit être nouveau. La langue suit la taille, anglais par défaut.

```powershell
.\target\release\ritsu-desktop.exe --self-test-menu "$env:APPDATA\osu" .\target\menu 1920 1080 fr
```

`ritsu-desktop.exe --first-run` ouvre le jeu comme au tout premier démarrage, dans un dossier temporaire supprimé en quittant.

Faire une passe en Vulkan, une avec `RITSU_RENDERER=dx11` et une en 1024 × 768, puis comparer chaque image avec l’aperçu. Pour le menu, la préparation d’une image reste sous 2 ms en médiane. Les captures ne vérifient ni le son, ni la souris, ni la fermeture : le dire à Nathan.

## Recherche Ctrl+K

| Besoin | Où | À savoir |
| --- | --- | --- |
| Nouveau réglage | `PAGES` dans [settings/find.rs](../../../../crates/client/src/settings/find.rs) | Un test échoue tant qu’un réglage affiché manque dans la table |
| Réglage dessiné à la main | `overlay::reach` avant la ligne, `reach_pair` si le contrôle est sous le nom, `reached` si la ligne peint son propre fond | Sinon la recherche ouvre la page sans aller au réglage |
| Nouvelle commande | `COMMANDS` dans [commands/list.rs](../../../../crates/desktop/src/commands/list.rs), texte `command.*`, puis `answer` ou `invoke` | `Takes` dit ce qui suit le nom : rien, un choix, une valeur ou une map |
| Commande impossible maintenant | `unavailable` dans le même fichier | La ligne reste visible avec la raison |
| Réponse | `Report` : lignes, titre, courbes | Une ligne sans icône prend celle de la commande |
| Nouvel écran | `Deed` dans [finder/index.rs](../../../../crates/client/src/finder/index.rs), puis `run_found` dans lib.rs | |

- `Field::bare()` retire le cadre quand le panneau est lui-même le champ. `Field` place le curseur d’après `Label::columns` : ne pas dessiner un autre texte par-dessus un `TextEdit`.
- Rien ne s’applique avant Entrée. Une réponse calculée à chaque lettre ne modifie pas l’état.

## Song Select

| Besoin | Où | À savoir |
| --- | --- | --- |
| Place des parties | `frames` et `Heights` dans [geometry.rs](../../../../crates/client/src/song_select/geometry.rs) | L’Interface Workshop s’en sert aussi. Une partie qui s’ouvre ajoute sa hauteur à `Heights`, et ses voisines suivent |
| Choix gardé avec l’écran | champ de `Look` dans [song_select.rs](../../../../crates/contracts/src/song_select.rs), puis `Action::SongSelect` | Enregistré sans message. Un champ ajouté a une valeur par défaut |
| Filtre de plus | `Filters` et `accepts` dans [search.rs](../../../../crates/client/src/library/search.rs), contrôle dans [advanced.rs](../../../../crates/client/src/library/advanced.rs) | L’ajouter à `show_all`, au nom des recherches gardées, à `prepare_session_search` et à `narrowed` pour le point rose |
| Contrôles de largeurs différentes sur une ligne | `flow` dans advanced.rs | Remplit chaque ligne et passe à la suivante quand la fenêtre est étroite |
| Groupe de plus | `Group` dans search.rs, `group_name` dans [carousel/modern.rs](../../../../crates/client/src/carousel/modern.rs) | La clé sert au tri : des zéros devant les nombres, retirés à l’affichage |
| Bouton du bas | `Module` dans [footer.rs](../../../../crates/client/src/song_select/modern/footer.rs) | Clic droit pour l’action inverse, dite dans l’infobulle |
| Captures | `--self-test-song`, étapes dans [song_check.rs](../../../../crates/desktop/src/song_check.rs) | Un dernier nombre répète la bibliothèque pour essayer une très grande liste |

- Ne rien dessiner d’un volet fermé : ses contrôles resteraient accessibles avec Tab.
- `library_revision` : les 32 bits du bas changent avec la bibliothèque et ramènent la liste à la map choisie. Ceux du haut signalent seulement des valeurs arrivées après.
- Dans un test en français, régler `settings.language` **dans** `ritsu_lang::with("fr", || …)` : `client.show` choisit la langue d’après ce réglage, et hors de `with` il la change pour tous les tests qui tournent à côté.

## Écran posé sur un autre : mods

| Besoin | Où | À savoir |
| --- | --- | --- |
| Donner et recevoir | `Facts` et `Answer` dans [mods.rs](../../../../crates/client/src/mods.rs) | L’écran lit une structure empruntée et rend ce que le joueur demande. L’hôte applique |
| Un choix de mods, quel que soit le mode | `Picked` dans [picked.rs](../../../../crates/contracts/src/picked.rs) | Ne pas tester le mode de jeu dans l’écran |
| Montrer l’effet avant le clic | `mods_asked` et `set_mods_insight` | L’écran dit ce qu’il veut savoir, desktop calcule dans un fil à part et répond plus tard. Court délai au survol |
| Valeur qu’on fait glisser | `draft` dans mods.rs | Affichée tout de suite, appliquée au relâchement |
| Colonne inclinée qui défile | `Scroll::leaning` | Passer le rectangle droit, sur son bord inférieur |
| Tirer une liste avec le clic gauche | `Scroll`, rien à ajouter | Un contrôle avec son propre glissement (`Sense::drag`) le garde. Un fond en `click_and_drag` l’empêche : utiliser `Sense::click` |
| Liste déroulante longue | `Select::new(..).search(indice, texte si vide)` | |
| Icône d’un mod | [icons.rs](../../../../crates/client/src/mods/icons.rs), `chips.rs` pour la pastille | Suivre `mod_badges` : icône, texte ou les deux |
| Masquer entièrement l’écran dessous | `risen` dans mods.rs | Une fois l’ouverture finie, ne plus le dessiner |

Un choix répété pendant qu’une liste se recalcule doit compter à chaque fois : garder la demande (`hold`), ne pas la perdre.

## Panneau qui laisse l’écran répondre : file

[queue.rs](../../../../crates/client/src/queue.rs), pour tout panneau posé sur un côté.

- Le dessiner **avant** l’écran, dans une `Area` en `Order::Middle` avec `Sense::click()` : il prend d’abord ses touches, et un clic dans un vide ne traverse pas.
- Ne pas passer par `underlay`, qui coupe toutes les entrées de l’écran.
- La molette règle le volume partout où rien ne défile : ajouter le panneau au test, comme `over_queue`.
- Il s’ouvre avec Tab : egui a aussi déplacé le clavier sur un contrôle. Le lui retirer à la fin de l’image, sinon Entrée actionne ce contrôle.
- Une seule Échap pour tout le panneau. Elle annule d’abord ce qui est en cours (`Look::cancel`), puis ferme.
- Ligne qu’on déplace : garder le geste dans l’état de l’écran, comme `Drag` dans [rows.rs](../../../../crates/client/src/queue/rows.rs). Une ligne sortie de la vue n’existe plus pour egui. Déplacer aussi la copie locale au relâchement, desktop répond une image plus tard.
- Un nouveau menu ne se voit qu’à la deuxième image, egui le mesure d’abord. En tenir compte dans un test.
- Pour capturer un geste, `mouse` dans [screen_check.rs](../../../../crates/desktop/src/screen_check.rs) donne un événement par image. `send` ne suffit pas pour un bouton de souris tenu.
- Interrupteur dans une ligne qui dit déjà son nom : `Switch::bare()`, dans un rectangle de 4,8 × 2,2 unités.
- Dans une capture, ne rien connecter : `twitch.staged` coupe le chat et montre des demandes inventées.

## Autour d’une partie : lancement, HUD, pause, résultats

| Besoin | Où | À savoir |
| --- | --- | --- |
| Donnée d’une partie en cours ou finie | `Run`, `Live`, `Review` dans [run.rs](../../../../crates/contracts/src/run.rs) | desktop les remplit dans son [run.rs](../../../../crates/desktop/src/run.rs), l’écran ne fait que lire |
| Erreurs d’un replay | [review.rs](../../../../crates/core/src/review.rs) | Calculées sur un fil à part. Tant qu’elles manquent, l’écran le dit, il n’invente rien |
| Dessiner par-dessus le HUD | `Extras` dans [extras.rs](../../../../crates/client/src/gameplay/extras.rs) | Reste sous le curseur du skin. Un calque egui passerait au-dessus |
| Faire bouger le curseur quand le temps est arrêté | `Extras::back` et `App::pointed` | Passer par `live::convert`, sinon la sensibilité est oubliée. Pas de traînée, elle ne s’effacerait pas |
| Réglage changé pendant une pause | `Action::Quick` | Appliqué tout de suite, écrit sur le disque hors d’une partie |
| Boutons du bas | [footer.rs](../../../../crates/client/src/footer.rs) | `strong` pour la suite, `open` pour un panneau ouvert |
| Capturer toute la chaîne | `--self-test-play` | Une machine joue avec des erreurs. La pause sans le focus y est coupée |

## Looks : Ritsu, Lazer et Stable

Validés par Nathan le 27 décembre 2026. Un look ne change que la place et le dessin. Les valeurs, les mods, les scores et les actions sont les mêmes.

| Besoin | Où | À savoir |
| --- | --- | --- |
| Choix propre à chaque look | `Results`, `Loading` dans [run.rs](../../../../crates/contracts/src/run.rs), `Looks` dans [looks.rs](../../../../crates/contracts/src/interface/looks.rs) | Garder `None` tant que le joueur n’a rien choisi : le look en cours décide, et un ancien fichier ne crée pas de copie |
| Changer de look | `Settings::choose_interface` | Pas `interface.select`, qui oublie les choix du look. Répond `false` si le look est déjà actif |
| Nouvelle disposition des résultats | [lazer.rs](../../../../crates/client/src/results/lazer.rs) comme modèle court | Lire `cells`, `judgements`, `comparison`, `standing` de [modern.rs](../../../../crates/client/src/results/modern.rs), ne rien recalculer |
| Image du skin hors du jeu | `Part` dans [select.rs](../../../../crates/client/src/skin/select.rs), usage dans [stable.rs](../../../../crates/client/src/results/stable.rs) | Placer d’après le wiki osu!, dans une hauteur de 768. Prévoir un dessin au même endroit quand l’image manque |
| Capturer un look | `--self-test-play <Songs> <sortie> <l> <h> <langue> Stable <skin>` | Va du lancement aux mods. Comparer avec et sans skin, en 1920 × 1080 et en 1024 × 768 |

- Un skin peut dessiner sur toute la hauteur autour de la note : poser les panneaux de texte après elle.
- Song Select Stable écrit avec egui, pas avec `label`. Dans un test, lire aussi les `Shape::Text` de la sortie, `painted` ne les voit pas.

## Liste, arbre et détails : Library

Validé par Nathan le 26 décembre 2026. Code dans [shelf.rs](../../../../crates/client/src/shelf.rs) et `shelf/`.

| Besoin | Où | À savoir |
|---|---|---|
| Très longue liste | `rows.rs` | `lines` donne la hauteur de chaque ligne, seules les visibles sont dessinées. Le tri n’est refait que si `Stamp` change |
| Sélection à plusieurs | `Picked` dans `items.rs` | Ctrl, Maj, Ctrl+A, flèches. Ne garde que ce qui est encore dans la liste |
| Glisser-déposer | `drag.rs` | Chaque cible s’ajoute à `targets` en se dessinant. `fate` dit ce qui arrivera, `drop` le fait. Échap annule |
| Menu long, avec niveaux et coches | `Menu::titled`, `Entry::level`, `checked` | Défile seul après 12 entrées |
| Demander au réseau | `shop.rs`, puis `discover.rs` côté desktop | Le client dit ce qu’il veut (`due`, `take_wanted`, `listens`), desktop répond. Jamais de réseau dans le client |
| Autre vue du même écran | `Place` | Installées, collection ou catalogue : mêmes lignes, mêmes détails |

- Une demande qui change la liste (`go`) ne montre la nouvelle qu’à l’image suivante : ne rien consommer avant que `stamp` soit rempli.
- Dans un test, Ctrl s’écrit `ctrl` et `command` ensemble, comme Windows l’envoie.
- Capture sans réseau : remplir `discover.staged`, comme `library_check.rs`.

## Ateliers

Validés par Nathan le 27 décembre 2026.

| Besoin | Où | À savoir |
|---|---|---|
| Place des colonnes et de la scène | `Room` dans [bench.rs](../../../../crates/client/src/bench.rs) | Lui donner l’écran sous la barre du haut (`topbar::taken`). Elle laisse libre la ligne de temps au-dessus des boutons du bas |
| Rendre une partie déplaçable | `arrange::part`, avec un `Slot` | `watch` avant le dessin, `parts` après, pour savoir où elles sont |
| HUD d’un skin | `Desk` dans [desk.rs](../../../../crates/client/src/settings/atelier/desk.rs), `SkinHud` dans [skins.rs](../../../../crates/contracts/src/interface/skins.rs) | `None` suit la disposition commune du joueur. Ne rien y copier sans changement |
| Garder la barre du haut | `Client::workshop_bar`, puis `take_errand` | L’atelier décide s’il peut partir (`leave_for`), le client y va (`arrive`) |
| Suivre la musique | [song.rs](../../../../crates/client/src/workshop/song.rs) | Une demande au lecteur à la fois, relue à l’image suivante. Ne jamais reculer un peu : la partie serait rejouée depuis le début |
| Montrer un skin déjà chargé | `Client::skin_twin` | Partage ses images. Appeler `prepare` avant |
| Lecture lente | [scorebar.rs](../../../../crates/desktop/src/workshop/scorebar.rs) côté desktop | Sur un fil à part, avec `arrivals(true)` seulement quand le résultat est indispensable |

- Sous un panneau, `underlay` retire les entrées mais doit garder le temps écoulé (`stable_dt`), sinon la scène va trop vite.
- Mesurer avec un vrai skin : Argon n’a pas de fichiers et s’ouvre toujours vite.

## Guides : en ajouter un

Un écran dit seulement où sont ses parties. Le guide fait le reste, dans [guide.rs](../../../../crates/client/src/guide.rs).

1. Pendant le dessin : `spot::mark(ctx, "profile.score", rect, Form::Upright)`. `Leaning` pour un bouton penché, avec le rectangle qui contient sa forme (`slanted`), `Round` pour un cercle. À refaire à chaque image, une partie absente est sautée.
2. Dans [steps.rs](../../../../crates/client/src/guide/steps.rs) : une `Place`, sa liste de `step!`, puis `guide_place` dans guide.rs. `go` est le geste attendu par « à toi d’essayer », une comparaison entre deux `Facts`.
3. Textes `guide.<écran>.<étape>.title`, `text` et `go` dans les deux langues. Un titre court, une ou deux phrases, le geste à l’impératif.
4. Sans barre du haut, donner une place au bouton « ? » dans `button` de [draw.rs](../../../../crates/client/src/guide/draw.rs).

- Ne pas placer une carte à la main (`card`) sans raison, par exemple une partie aussi haute que l’écran : [place.rs](../../../../crates/client/src/guide/place.rs) évite déjà les autres cartes et le bouton du bas.
- Un écran qui se met en veille ou cache sa barre doit attendre le guide : `menu.stay`, `guide_holds_replay`.
- Les guides ne tournent qu’après `start_guides`. Un test ou une capture sans cet appel n’en voit aucun.

## Réglages : ajouter une ligne

Tout part de [tree.rs](../../../../crates/client/src/settings/tree.rs). Une ligne y suffit pour la page, la recherche, Ctrl+K et la remise à zéro.

```rust
part!("cursor", &[
    switch!("trail", trail),
    switch!("skip_once", skip_once).needs("skip", |h| h.now.skip_breaks),
]),
```

1. Ajouter le champ à `Settings`, avec sa valeur par défaut.
2. Ajouter la ligne dans sa partie : `switch!`, `pick!` (choix), `Kind::Number` (curseur), `Kind::List`, `Kind::Ask` (avec question). `.needs` la cache sans son parent, `.there` quand elle n’a pas de sens, `.screen` éclaircit l’écran où elle se voit.
3. Écrire `set.<clé>.name` dans chaque langue, `note` seulement si le nom ne suffit pas, `words` pour les autres mots qu’on chercherait. Les options d’un choix sont `set.<clé>.<option>`.
4. Le test `every_setting_has_its_texts_in_every_language` signale un texte oublié, `everything_draws_at_every_size_and_changes_nothing` un texte coupé.

- `Host.now` porte les valeurs en cours. Les modifier suffit, [keep.rs](../../../../crates/client/src/settings/keep.rs) enregistre. Une action passe par `host.ask(..)`, ou `host.leave(..)` si elle ferme les réglages : elle part après les réglages en attente.
- Couper un texte en lignes à une taille fixe, comme `shape` dans [row.rs](../../../../crates/client/src/settings/row.rs) : l’arrondi des lettres change avec la fenêtre et déplacerait la page.
- Ouvrir une page : `select_settings_category("audio")`, ou `open_setting(ctx, settings, "audio", "offset")` pour un réglage.
- Une page plus haute que l’écran ne dessine que ses lignes proches, sinon Tab s’arrête à la dernière dessinée : garder une marge plus grande que le plus long texte (`BEYOND`).
- Un fond cliquable prend `Sense::CLICK`, pas `Sense::click()`, qui s’ajoute au parcours de Tab.
