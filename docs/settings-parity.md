# Réglages du client Ritsu

> Auteur : codex · 2026-12-23

## 3.14.4 · 24 décembre 2026

Les sous-sections de référence sont OsuSettingsSubsection, TaikoSettingsSubsection et ManiaSettingsSubsection dans le dépôt C#. Catch dispose de ses propres touches dans Rust. Les claviers Taiko et Catch et les dispositions Mania de 1 à 18 colonnes utilisent les fichiers de touches existants du profil. La lecture ne les réécrit pas.

| Mode | Réglages jouables | Écart connu |
|---|---|---|
| Standard | Serpentins, animations, traînée, ondulations, bordure | Vérifier le résultat avec plusieurs skins |
| Taiko | Touches, animation et compensation de vitesse | Anneau de frappe simplifié, schéma tactile absent |
| Catch | Déplacements et dash | Vérifier les touches sur les conversions en jeu |
| Mania | Touches par disposition, vitesse 1–40, défilement ascendant, couleurs selon le rythme | Overlay tactile et disposition mobile absents |

## 3.14.5 · 24 décembre 2026

- **Profils locaux.** En standard, les règles de changement de profil sont facultatives et ordonnées. La première correspondance gagne. La difficulté doit exister chez la cible, avec un cache si elle utilise lazer. Retour manuel, files et speedruns exclus. La précision totale et le grisage des scores exclus ne sont pas généralisés à tous les écrans et modes.
- **Maintenance.** Import et export JSON des presets standard. Les presets retirés individuellement à partir de cette version peuvent être restaurés. Les suppressions en masse restent désactivées.
- **Audio.** La séparation stéréo des frappes va de 0 à 100 %, avec 20 % par défaut comme PositionalHitsoundsLevel en C#. Les sons sans localisation restent centrés.
- **Affichage.** Taille du cadre d’interface indépendante sur chaque axe, 50 à 100 %, ancrages de 0 à 100 %, avec le même calcul de rectangle pour wgpu et Direct3D 11. Configuration désactivée par défaut. À tester sur plusieurs résolutions, DPI et skins.
- **Jeu.** HUD commun et réglages rapides en pause pour les trois modes supplémentaires. La présentation des jugements et les superpositions des skins doivent encore être comparées au C#. Le tactile et les réglages spécifiques aux pilotes restent ouverts.

## 3.15 · 24 décembre 2026

Twitch anonyme, options du catalogue et maintenance du profil sont accessibles dans Settings. Les commandes et limites sont détaillées dans [le suivi](status.md).

## 3.16 · 24 décembre 2026

[Inventaire et limites](audit-mvp-316.md). Les réglages de saut, confirmation, conversions, temps de jeu, import de fichiers et restauration des difficultés ont quitté les lignes désactivées.

### Lignes encore grisées

Depuis la 4.3 bis, ces lignes ne sont plus affichées une par une : chaque catégorie les nomme dans « Still to come ». Les pages ci-dessous sont celles de l’ancien écran. Menus s’appelle maintenant Screens.

Le catalogue Rust contient 64 lignes désactivées depuis l’écran des mods, 67 après le tri du 25 décembre 2026, contre 96 en 3.16 et 104 en 3.15. Chaque libellé est compté une fois par emplacement. Cet inventaire couvre aussi des choix de plateforme, des fonctions externes et des actions accessibles ailleurs. Il ne correspond pas au nombre de fonctions manquantes.

| Page | Groupe | Lignes |
|---|---|---|
| General | Quick actions | Export logs |
| General | Language | Prefer metadata in original language |
| General | Updates | Release stream · Automatically check for and download Ritsu updates · Check for updates |
| Library | Data folders | Change folder location... |
| Local profiles | Profiles | Create profiles with mod rules · Suggest syncing plays saved under the same name · Extend SD/PF death timer to 1 minute · Reset SD/PF/SP profile count |
| Local profiles | Profile colours | Color profile pages |
| Local profiles | Danger zone | Delete profiles without asking. Keeps their scores · Delete profiles without asking WITH their scores · Remove scores for beatmaps that can't be calculated |
| Input | Mouse | High precision mouse |
| Input | Devices | Joystick deadzone threshold · Pen sensitivity |
| Gameplay | General | Score display mode · Star fountains |
| Gameplay | Beatmap | Beatmap skins · Storyboard / video |
| Gameplay | HUD | Always show gameplay leaderboard · Always show hold for menu button · Show health display even when you can't fail |
| Gameplay | Input | Disable Windows key during gameplay |
| Gameplay | Mods | Increase first object visibility on visual impairment mods |
| Appearance | Theme | Skin interfaces override the current interface when they exist · Interface style · UI theme · Custom UI hue · UI hue · Separate accent hue · Accent hue |
| Appearance | Backgrounds | Interface background · Background source · Ritsu background · Seasonal backgrounds |
| Menus | Cursor & menus | Rotate cursor when dragging · Menu cursor size · Menu cursor style · Parallax during gameplay |
| Menus | Main menu | Interface voices · g0v0! music theme · Intro sequence |
| Menus | Song select | Strictly vertical UI (no slant) · Use stable font (Aller) |
| Audio | Devices | Exclusive audio device access |
| Audio | Offset | Adjust beatmap offset automatically |
| Audio | Exclusive audio | Device period |
| Graphics | Layout | Display |
| Graphics | Renderer | Input/audio thread rate |
| Graphics | Video playback | Use hardware acceleration |
| Graphics | Screenshots | Screenshot format · Show menu cursor in screenshots |
| Maintenance | General | Run latency certifier |
| Maintenance | Beatmaps | Restore all recently deleted beatmaps |
| Maintenance | Danger zone | Delete ALL skins · Delete ALL collections · Delete ALL scores · Delete ALL beatmaps · Delete ALL beatmap videos · Delete ALL mod presets |
| Debug | Memory | Clear all caches |
| Debug | Rendering | Show log overlay |

### Étape prévue pour chaque ligne

Tri validé par Nathan le 25 décembre 2026.

| Étape | Lignes | Contenu |
|---|---|---|
| 4.3 Song Select et mods | 3 | Menus › Song select, titres en langue d’origine. Les trois lignes des mods sont faites |
| 4.4 Jeu | 12 | Gameplay, parallaxe en jeu, vidéo accélérée, offset automatique |
| 4.5 Library et données | 8 | Changement de dossier, restauration des maps, suppressions par type |
| 4.6 Profils et apparence | 25 | Local profiles, Appearance, curseur du menu, menu principal |
| Lot système, à part | 13 | Souris haute précision, manette, stylet, audio exclusif, écran, fréquence des entrées, captures, logs, caches, test de latence |
| À la distribution | 3 | Updates |

### Lignes retirées

Ces 27 réglages du client C# ne seront pas portés.

- **En ligne (12)** : toute la page Online. Ritsu Rust n’a ni compte ni serveur social.
- **Propres au client C# (8)** : Low-latency audio (Oboe), Use legacy audio mode, Shrink game to safe area, Threading mode, Override frame rate warnings, Force SDL3, GC mode, Bypass front-to-back render pass.
- **Écran tactile (4)** : Disable taps during gameplay, Show gameplay cursor during touch input, Touch control scheme, Touch overlay.
- **Sans usage (3)** : Automatically download missing beatmaps, Open interface inspector, Remove every play dated before the year 2000.

## Mise à jour 3.4.5

Cette mise à jour précise les écarts de l’inventaire initial ci-dessous.

| Domaine | Port Rust | Limites |
|---|---|---|
| Input | Deux frappes, 60 commandes avec groupes, contrôle des conflits par contexte, réinitialisation et recherche | Les actions de modes absents restent exclues. Les modificateurs seuls conservent leur usage. |
| Tablette | Windows Ink en jeu, zone, rotation, pression ou contact, proportions et désactivation des taps | Surface mappée par Windows en pourcentage. Aucun pilote installé. Validation matérielle ouverte. |
| Audio | Énumération asynchrone, choix stable par identifiant, repli, taille de tampon et préécoute | Pas de mode exclusif ou de moteur historique. Le pilote négocie le format. |
| Terrain | Échelle uniforme et décalage sur deux axes | Le réglage C# indépendant des deux axes pour l’écran entier reste à porter. |
| Panneau | Retour individuel aux valeurs initiales sur les contrôles du profil, recherche par mots, indications de dépendance | Les options sans moteur restent grisées. La recherche peut afficher toute la section autour du résultat. |

Cette carte permet de retrouver le comportement C# à porter et de vérifier le branchement Rust. La référence est le dépôt voisin `ritsu` à la révision `e38ee37b38`. Le catalogue Rust de départ est celui de `d2bf63c`. Une entrée grisée dans le catalogue ne constitue pas une implémentation.

## Lire la carte

Les chemins courts partent de `client/osu.Game/Overlays/Settings/Sections/`. Chaque nombre renvoie à la ligne du contrôle ou de sa déclaration dans la référence. Les lignes `osu.Game…` partent de `client/`. Les noms anglais sont ceux des contrôles ou des clés de localisation C#. Dans la colonne Rust, les champs en chasse fixe se trouvent dans [Settings](../crates/contracts/src/lib.rs) sauf mention contraire. Un tiret indique qu'aucun équivalent n'a été identifié dans cette passe. Un champ existant ne garantit ni la même plage, ni le même comportement, ni une validation manuelle.

Le point d'entrée est [settings.rs](../crates/client/src/settings.rs), chaque réglage est décrit dans [tree.rs](../crates/client/src/settings/tree.rs). Les commandes utilisent `Action` et les réglages du profil sont chargés par [desktop/settings.rs](../crates/desktop/src/settings.rs). L'état réel du rendu et des services se contrôle dans le [suivi du client](status.md).

## Comportement de la fenêtre C#

- `Input/Bindings/GlobalActionContainer.cs:127` dans osu.Game associe Ctrl+O au basculement des réglages. `Overlays/SettingsOverlay.cs:77–120` construit les groupes You, Game, Look & sound et System. En mode Ritsu hors ligne, Online est exclu. Seuls les rulesets fournissant une sous-section sont ajoutés. Une erreur de ruleset ne bloque pas les autres.
- `Overlays/SettingsPanel.cs` conserve le contenu du jeu sous le panneau. Le volet de 400 unités et la barre de 170 unités (60 repliée) se déplacent en 600 ms, avec un fondu de 300 ms et une courbe OutQuint. Le premier chargement des sections est différé de 200 ms. La recherche reste fixe et prend le focus à l'ouverture. Ses termes couvrent les libellés, les mots-clés et les sous-sections.
- `SettingsPanel.cs:335–420` synchronise la barre avec le défilement. Les raccourcis des sous-sections appartiennent uniquement à la catégorie active hors recherche. Cliquer sur un raccourci amène à la section dans le même défilement. L'éditeur de raccourcis ouvre un sous-panneau ancré à droite, replie la barre et décale le contenu sur 500 ms.
- `SettingsItemV2.cs`, `SettingsRevertToDefaultButton.cs` et `DangerZoneSubsection.cs` dans le dossier parent séparent réinitialisation d'un champ, valeurs classiques, dépendances et actions destructrices. Le C# utilise des valeurs observables. Le port doit conserver la distinction entre préférences, commandes ponctuelles et opérations sur le dossier lié. Les opérations de nettoyage ne doivent jamais viser automatiquement les données source.

## You

| Sous-section et source C# | Options et actions de référence | Correspondance Rust |
| --- | --- | --- |
| General/QuickActionSettings.cs | 40 Setup wizard · 48 Export logs · 60 Learn more · 67 Report issue. Les deux derniers sont hors mode local. | `LocalAction::Diagnostics` exporte un résumé local des paramètres, distinct de l'archive de journaux C#. |
| General/LanguageSettings.cs | 25 Langue · 31 Métadonnées dans la langue originale · 36 Horloge 24 h | `clock_24h` |
| General/UpdateSettings.cs | 55 Recherche et téléchargement automatiques des mises à jour Ritsu · 63 Canal alternatif · 95 Vérification manuelle. Visibilité selon le gestionnaire de mises à jour. | — |
| General/InstallationSettings.cs (Library) | 42 Ouvrir le dossier · 52 Déplacer le stockage, masqué hors ligne · 79 Changer de source · 92 Importer des fichiers | `LocalAction::Open`, gestion de liaison et ouverture de dossiers `.osu` extraits. Voir [preferences.rs](../crates/client/src/preferences.rs). |
| Torii/ToriiCatalogueSettings.cs (Library) | 20 Catalogue · 34 Sans vidéo · 42 Contenu explicite. Le téléchargement automatique appartient à la section Online du C#. | — |
| osu.Game/LocalPriority/LocalPrioritySection.cs | 158 Création avec règles de mods · 164 Bascule au lancement · 169 Notification · 174 Proposition de synchronisation par nom · 180 Délai SD/PF prolongé · 139 Remise à zéro des compteurs SD/PF/SP | Création et changement manuels avec `LocalAction::Create` et `LocalAction::Switch` par identifiant de profil. Ne pas importer automatiquement les scores sur correspondance de nom. |
| Même fichier, statistiques | 225 Méthode de calcul du temps · 231 Tout classer · 236 PP des maps locales · 242 Griser les scores exclus · 247 Précision totale · 253 Recalcul de tous les profils | — |
| Même fichier, replays | 305–348 Import pour profil non classé, export du top 50 ou de tous les replays pour le profil actif | Import explicite des fichiers Rust v2 sans écrasement. Export de tous les replays ou du top 50 selon le dernier score, sans calcul de PP. Le client conserve la dernière partie terminée par difficulté. |
| Même fichier, couleurs et danger | 470–484 Couleur et sélecteur HSV/hexadécimal · 381 Suppression des scores non calculables · 387 Nettoyage avant 2000 · 393 et 398 Suppression sans confirmation avec ou sans scores | — |
| Twitch/RitsuTwitchSettings.cs | 56 Chaîne · 84 Lecture anonyme · 92 Connexion optionnelle · 116 État · 130 Chaîne imposée en cas de connexion | — |
| osu.Game/Library/Twitch/RitsuTwitchAccountControl.cs | 74 Copier le code · 87–90 Connexion, ouverture de la page, annulation et déconnexion · 93 Réponses dans le chat | — |
| Twitch/RitsuTwitchRequestSettings.cs | 29 Ajout automatique des maps installées · 44 File de 1 à 50 · 55 Limite par spectateur de 1 à 10 · 66 et 78 Bornes des étoiles par 0,1. La borne haute 10 enlève le plafond. | — |
| Twitch/RitsuTwitchModerationSettings.cs | 27 Liste des spectateurs bloqués. Les options dépendantes sont conditionnées à l'activation des demandes. | — |

## Game

| Sous-section et source C# | Options et actions de référence | Correspondance Rust |
| --- | --- | --- |
| Input/BindingSettings.cs | 24 Configurer les raccourcis. Le sous-panneau KeyBindingPanel gère les raccourcis globaux, les modes et variantes, l'éditeur, les conflits et le rétablissement par section. | Deux touches de frappe `keys`, capture à la pression et refus des doublons |
| Input/KeyDebounceSettings.cs | 31 Filtrer les doubles frappes · 43 Seuil en ms | `key_debounce`, `key_debounce_ms` |
| Input/MouseSettings.cs | 58 Haute précision · 68 Sensibilité · 81 Confinement · 86 Désactiver le volume à la molette · 92 Désactiver les clics en jeu | `sensitivity`, `confine_mouse`, `mouse_buttons` inversé |
| Input/TabletSettings.cs | 114 Zone complète · 125 Rapport de la fenêtre · 143 et 150 Décalages X/Y · 157 Rotation et préréglages · 168 Rapport · 173 Verrouillage · 179 et 186 Largeur et hauteur · 193 Pression de clic · 388 Aucun périphérique détecté | — |
| Input/JoystickSettings.cs, PenSettings.cs, TouchSettings.cs | 43 Zone morte · 37 Sensibilité du stylet · 35 Désactiver les appuis tactiles. Les sections dépendent des gestionnaires de périphériques disponibles. | — |
| Gameplay/GeneralSettings.cs | 26 Affichage du score · 35 Éclairage des frappes · 40 Fontaines d'étoiles | `hit_lighting` |
| Gameplay/AudioSettings.cs | 25 Spatialisation · 36 Premier son de rupture de combo · 44 Volume constant des impacts | `constant_hitsounds` |
| Gameplay/BackgroundSettings.cs | 24 Assombrissement · 31 Flou · 38 Éclaircissement pendant les pauses de map · 46 Rouge en vie faible | `dim`, `blur`, `lighten_breaks`, `low_health_red` |
| Gameplay/BeatmapSettings.cs | 29 Skins de la map · 34 Couleurs · 42 Hitsounds · 50 Storyboard et vidéo · 55 Normalisation des couleurs | `beatmap_colours`, `beatmap_hitsounds`, `combo_normalisation` |
| Gameplay/HUDSettings.cs | 25 Mode de visibilité · 30 Panneau de replay · 38 Compteur de touches · 46 Classement · 51 Maintien pour mettre en pause · 56 Bouton de maintien permanent · 61 Vie quand l'échec est impossible | `show_hud`, `show_replay_settings`, `show_keys`, `hold_to_pause`. Ordre de la progression via `progress_above_skin`. |
| Gameplay/InputSettings.cs | 25 Taille du curseur · 32 Ajustement au CS · 37 Curseur tactile · 49 Désactivation de la touche Windows | `cursor_scale`, `auto_cursor_size` |
| Gameplay/ModsSettings.cs | 27 Statistiques dans les mods · 32 Visibilité du premier objet sous certains mods | — |
| Torii/ToriiGameplaySettings.cs | 31 Confirmation Retry/Quit après environ 60 s de jeu, deuxième clic en 5 s · 41 Passer les breaks · 51 Une confirmation · 61 Aller à la fin exacte du break | — |
| osu.Game.Rulesets.Osu/UI/OsuSettingsSubsection.cs | 32 et 37 Déroulement et disparition des sliders · 45 Animations · 51 Traînée · 56 Ondulations · 61 Style de bordure | `snake_in`, `snake_out`, `hit_animations`, `trail`, `cursor_ripples`, bordure binaire `playfield_border` |
| osu.Game.Rulesets.Taiko/TaikoSettingsSubsection.cs | 34 Contrôles tactiles · 39 Animations · 45 Animations liées à la vitesse | Mode de jeu absent |
| osu.Game.Rulesets.Mania/ManiaSettingsSubsection.cs | 34 Direction · 39 Vitesse · 46 Couleur selon le timing · 56 Contrôles tactiles · 64 Disposition mobile | Mode de jeu absent |

## Look & sound

| Sous-section et source C# | Options et actions de référence | Correspondance Rust |
| --- | --- | --- |
| Appearance/WorkshopSettings.cs | 36 Skin Workshop · 41 Interface Workshop | `Action::Workshop` pour l'atelier des skins. Atelier des interfaces à réaliser. |
| Appearance/CurrentSkinSettings.cs et SkinSection.cs | 45 Sélecteur et recherche non contiguë · 111 Épingler ou retirer · 135 Renommer · 166 Exporter · 207 Supprimer | `Action::Skin` pour l'archive, le dossier et le retour au skin intégré. |
| Appearance/SkinOptionsSettings.cs | 21 Numéros des cercles · 30 Limiter le changement cyclique aux favoris | `numbers` |
| UserInterface/InterfaceSetSettings.cs (Appearance) | 28 Modèle d'interface · 40 Priorité des interfaces du skin · 50 Style d'interface | Modèles Lazer et Stable prévus en 3.5 |
| Torii/ToriiMenusSettings.cs (Appearance) | 37 Thème et redémarrage · 40 Activer la teinte personnalisée · 49 Teinte UI · 58 Accent séparé · 27 Teinte d'accent active uniquement quand les deux parents sont cochés | — |
| UserInterface/MenuBackgroundSettings.cs | 27 Fond d'interface · 36 Source · 41 Fond Ritsu · 46 Animation · 51 Variantes saisonnières | `menu_motion` pour l'animation du menu |
| UserInterface/GeneralSettings.cs (Menus) | 25 Rotation du curseur · 33 Taille · 54 Style · 62 Parallaxe · 69 Parallaxe en jeu · 77 Délai de maintien · 88 Masquage automatique de la barre | `menu_parallax`, `hide_toolbar` |
| UserInterface/MainMenuSettings.cs | 24 Astuces · 29 Voix d'interface · 37 Musique du menu · 45 Séquence d'introduction | `menu_tips` |
| UserInterface/SongSelectSettings.cs | 26 Conversions · 34 Algorithme aléatoire · 39 Touches des mods · 47 Focus recherche des mods · 55 Fond flou · 65 Interface verticale · 74 Police Aller | `random_sets`, `select_blur` |
| Audio/AudioDevicesSettings.cs | 40 Sortie · 142 Mode exclusif · 236 Mode historique. Sur Windows, le second désactive le premier et une erreur d'ouverture doit permettre le retour arrière. | — |
| Audio/VolumeSettings.cs | 25 Général · 33 Quand la fenêtre est inactive · 40 Musique · 48 Effets · 56 Hitsounds | `master`, `inactive_master`, `music`, `effects`, `hitsound_volume`. Volume des extraits via `preview_volume`. |
| Audio/OffsetSettings.cs et Audio/AudioOffsetAdjustControl.cs | 28 Décalage global · 33 Ajustement automatique par difficulté · 93 Appliquer la suggestion | `offset_ms`, décalage local `map_offset_ms` au lancement |
| Maintenance/ExclusiveAudioSettings.cs et Torii/ToriiAndroidSettings.cs | 51 Période du périphérique en mode exclusif · 32 Oboe à faible latence sur Android | — |
| Graphics/LayoutSettings.cs | 108 Mode de fenêtre · 118 Écran · 127 et 137 Résolutions plein écran et fenêtre · 147 Réduction à la perte de focus · 156 Zone sûre · 164 Échelle UI | `fullscreen`, `window_size`, `minimise_unfocused`, `ui_scale` |
| Même fichier, mise à l'échelle | 175 Mode · 192 et 202 Position X/Y · 212 et 222 Dimensions X/Y · 232 Assombrissement hors zone | — |
| Graphics/RendererSettings.cs | 56 Moteur graphique · 66 Limiteur · 76 Fréquence des threads · 86 Déplafonnement expérimental · 96 Multithreading · 101 FPS · 111 Latence v2 · 119 Potato mode · 139 Forcer SDL3 hors Windows, Android et iOS | `renderer` (auto, Vulkan, DX12), `fps`, `precise_limiter`, `vsync`, `performance`. Le moteur wgpu n'expose pas les modes de planification de SDL. |
| Graphics/VideoSettings.cs et Graphics/ScreenshotSettings.cs | 33 Accélération du décodage vidéo · 24 Format d'image · 29 Curseur dans les captures | — |

## System

| Sous-section et source C# | Options et actions de référence | Correspondance Rust |
| --- | --- | --- |
| Online/ContentDownloadSettings.cs | 24 Avertissement de lien · 29 Sans vidéo · 37 Téléchargement automatique des maps manquantes · 45 Contenu explicite · 53 Masquer les drapeaux | Section Online exclue du mode hors ligne C# |
| Online/AlertsAndPrivacySettings.cs et Online/IntegrationSettings.cs | 30 Mentions · 35 Messages privés · 40 Présence des amis · 46 Messages réservés aux amis · 24 Discord Rich Presence | Même restriction |
| Torii/ToriiAuraSettings.cs et Torii/ToriiServerSettings.cs | 65 Auras · 76 Aura équipée · 50 Activité serveur sur la barre · 62 Médias de profils explicites | Même restriction |
| Torii/ToriiBriefingSettings.cs | 26 Générer le briefing · 33 Revoir le dernier · 40 Rejouer le dernier recalcul | Même restriction |
| osu.Game/Overlays/AfToggleSection.cs | Groupe humoristique de boutons générés le 1er avril uniquement | — |
| Maintenance/GeneralSettings.cs et Maintenance/BeatmapSettings.cs | 22 Certificat de latence · 27 Restaurer les difficultés masquées · 36 Restaurer les maps récemment supprimées | — |
| Maintenance/PerfectPerformanceSettings.cs | 35 Calcul complet de la grille Max PP, arrêt et reprise · 61 Priorité du processus · 73 Effacement du cache après confirmation | Maintenance → Max PP propose les grilles active, 8 et 36, le lancement ponctuel complet, la progression, la pause, la reprise et la suppression confirmée. Rust règle le nombre de threads. La priorité du processus C# reste spécifique au client C#. |
| Maintenance/ModPresetSettings.cs | 54 Import JSON · 70 Export JSON · 75 Restauration des préréglages supprimés | — |
| Maintenance/MaintenanceDangerSettings.cs | 39 Toutes les maps · 40 Vidéos · 41 Décalages · 42 Skins · 43 Scores · 47 Collections · 54 Préréglages. Confirmation de masse C# par type. | `LocalAction::Offsets` déplace les décalages du profil dans une sauvegarde locale. Le dossier lié reste en lecture seule. |
| DebugSettings/GeneralSettings.cs et DebugSettings/BatchImportSettings.cs | 20 Journal · 26 Désactiver la passe front-to-back · 29, 38, 47 et 56 Imports de stable pour maps, skins, collections et scores. Ces deux sous-sections nécessitent une compilation Debug. | — |
| DebugSettings/MemorySettings.cs | 32 Libérer les caches · 45 Mode du ramasse-miettes · 71, 89 et 93 Compacter, bloquer et débloquer Realm en Debug | Le GC .NET n'a pas d'équivalent direct côté moteur Rust. Le lecteur Realm reste en lecture seule. |
| DebugSettings/ProfilerSettings.cs | 36 Capture limitée · 42 Début et fin d'enregistrement continu · 48 Ouvrir les rapports | `Action::Profile`. Rust propose aussi les pics et la comparaison de moteurs sur replay. |
| DebugSettings/InterfaceInspectorSettings.cs | 25 Inspecteur d'interface via Ctrl+F1 | — |

## Raccourcis à distinguer du panneau de réglages

`Input/KeyBindingPanel.cs:19–65` crée ses groupes à partir des modes disponibles. Dans `osu.Game/Input/Bindings/GlobalActionContainer.cs`, les listes de raccourcis par défaut contiennent les familles suivantes, en comptant chaque action une seule fois par liste.

| Domaine | Ligne | Actions distinctes |
| --- | ---: | ---: |
| Général | 87 | 17 |
| Volets | 121 | 8 |
| Éditeur | 133 | 53 |
| Test de l'éditeur | 197 | 4 |
| En jeu | 205 | 14 |
| Replay | 225 | 7 |
| Sélection musicale | 237 | 13 |
| Audio | 257 | 8 |

Ces 124 actions ne comprennent pas les touches propres aux variantes de chaque mode. Une commande fixe dans Rust et une commande reconfigurable dans ce sous-panneau constituent deux niveaux de prise en charge distincts. `Input/KeyBindingConflictPopover.cs:66–95` permet de conserver la touche actuelle ou d'appliquer la nouvelle.

## Vérifications à conserver pour les prochains ports

1. Ouvrir les réglages depuis l'accueil, la sélection, la pause et le lancement. Contrôler que la sélection, le défilement, l'état de pause et les actions clavier du fond restent intacts.
2. Essayer une recherche française et anglaise, un mot-clé d'une option dépendante, un résultat vide et le retour à une recherche vide. Sortir successivement de la capture d'une touche, du sous-panneau et du panneau.
3. Vérifier le retour aux valeurs par défaut, le rechargement du profil et les vieux fichiers sans nouveaux champs. Mesurer l'effet d'un réglage au-delà de son apparence dans le panneau.
4. Comparer les contrôles visibles au profil local Windows du C#. Les options réseau, capacités mobiles et opérations destructrices requièrent un traitement distinct. Vérifier les fichiers liés avant et après les tests sur un profil temporaire.
