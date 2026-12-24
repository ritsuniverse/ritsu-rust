# Ritsu Rust · inventaire du MVP local 3.16

> Auteur : codex · 2026-12-24 · C# feat/mod-badges e38ee37b38 · Rust main dd63073 avec changements locaux

## Conclusion

Le client est candidat à la recette locale. Les principaux parcours sont présents dans le code. La validation d’une partie complète par mode, de la persistance après redémarrage et des échanges avec d’autres clients reste ouverte. Éviter de déduire un pourcentage de parité du nombre de réglages.

Le périmètre couvre les douze rubriques « Shipped foundations » du ROADMAP C#, les outils des phases 3.8 à 3.15, la palette, les 226 clés de OsuSetting et les [96 lignes grisées](settings-parity.md#lignes-encore-grisées). Les clés sont des noms de configuration, parfois de simples indicateurs de migration. La lecture statique ne prouve ni l’identité du rendu ni l’exactitude des scores. Les options propres aux mods, aux règles et à la plateforme sont regroupées par famille plutôt que comptées comme des clés de OsuSetting.

## Vérifications du lot

Le 24 décembre 2026, 610 tests Cargo release ont réussi hors ligne. 11 étaient ignorés et 6 filtrés (benchmark, comparison::, real_lazer_index). Formatage, Clippy strict sur le workspace et compilation Release réussis. Aucun benchmark, essai graphique interactif ou test de service externe effectué dans ce lot.

## Recette bloquante avant de déclarer le MVP terminé

Effectuer les opérations sur des profils de test et des copies de scores. Conserver un relevé des fichiers sources avant et après. Ne pas écrire dans une installation liée.

| Parcours | Manipulation | Résultat requis |
|---|---|---|
| Démarrage | Profil neuf, assistant, import local puis liaison lazer, fermeture et réouverture | Chemins et choix conservés. Une source absente donne une erreur récupérable |
| Sélection | Même set sous Stable et Lazer, clavier et souris. Masquer, changer de mode, réafficher. Essayer une recherche sans résultat | Aucun lancement d’une autre ligne, aucune suppression de fichier |
| Jeu | Une map native par mode puis trois conversions. Inclure un slider répété, un spinner, un hold, un swell et un hyperdash. NF, DT et vitesse libre | Entrées cohérentes, relâchement en pause, reprise après perte de focus, fin et échec distincts |
| Pauses | À 59 puis 61 secondes depuis le premier objet. Essayer deux actions différentes, attendre 5 secondes. Saut simple, double et direct à vitesse modifiée | Première activation protégée selon le réglage. Pas de note sautée ni de frappe fantôme. Vérifier le son après le saut |
| Résultats | Dix retries, finir une fois, rouvrir le profil. Relire, chercher avant et après une pause, exporter ORR puis OSR si représentable | Un seul score pour la fin. Lecture sans nouvelle inscription. Comparer les jugements, le combo et les PP sur les mêmes entrées |
| Données | Deux profils, fichier absent puis remplacé, fichier de score corrompu, profil rechargé | Isolation, pas de réécriture silencieuse, temps indisponible signalé, retour au sélecteur |
| Ateliers | Argon et deux skins Legacy différents, édition, annulation, version nommée, copie et réouverture | Original intact. Même ancre et mêmes dimensions en fenêtre et plein écran |
| Création | Créer une difficulté standard, la tester, exporter et importer l’archive dans un profil de test | Original inchangé, nouvelle difficulté jouable. Vérifier les médias |

## Couverture fonctionnelle et travail restant

Les chemins abrégés D, U, C et K correspondent à crates/desktop/src, crates/client/src, crates/core/src et crates/contracts/src. « Vérifier » signale une différence possible ou un parcours sans validation sur les deux applications.

| Famille C# | Parcours Rust repéré | Écart ou vérification restante |
|---|---|---|
| Installation, détection et stockage | Assistant, dossiers locaux, index lazer, imports stables, données de profil. D/library.rs, D/lazer.rs, tools/lazer | Vérifier les deux installations sur le même corpus, la réouverture après changement du schéma Realm et les médias manquants. Pas de migration automatique des profils Modosu ni de partage implicite des écritures du C# |
| Import et export | D/files.rs, D/osr.rs, D/catalogue.rs. Dépôt ou choix multiple de maps, skins et replays | Vérifier les mélanges archive/replay avec difficulté absente et les erreurs par fichier. Le téléchargement automatique d’une map manquante reste absent |
| Catalogue | D/catalogue.rs, U/catalogue.rs. Torii, hinai, source automatique, recherche, explicite, lot par page, vidéo stockée | Tester disponibilité réelle, repli, pagination, doublons et fichiers partiels. Révisions des maps installées, état des deux services et filtres spécialisés à compléter |
| Recommandations | D/commands/reports.rs, /recommend et lien BoBERT explicite | Basées sur étoiles connues et historique local. Étendre aux projections, vérifier les identifiants en ligne |
| Accueil, menus et barre | U/commands.rs, U/song_select.rs. Ordre manuel, fréquence, épingles, lecteur et navigation | Rotation des fonds animés C#, thèmes, intro, curseur, raccourcis et panneaux à comparer. Ajustement visuel différé |
| Recherche | U/library/search.rs, U/library/header.rs, U/mode_select.rs. Historique, filtres, suggestions, favoris, tris inversés, PP et farmabilité | Vérifier l’ordre sur données incomplètes, les raccourcis et les bornes. Le filtre de conversion est un défaut modifiable. Masquage par chemin et par mode, perdu si le fichier change de chemin |
| Collections et files | D/collections.rs, D/queue.rs, U/collections.rs. Dossiers, recherches dynamiques, annulation, files et playlists | Vérifier sélection multiple, déplacements, menu commun résultats/profils, lancement sur conversion et restauration de source. L’identité de collection repose sur le fichier |
| Sessions, commandes et BPM | D/commands.rs, D/sessions.rs, D/sessions/bpm.rs | Vérifier changements croisés de mode, skin manquant, reprise de session avec collection supprimée. Préécoute à vitesse normale. Maintien AR réservé au standard |
| Mods et Modosu | K/advanced.rs, K/variants.rs, C/transform.rs, U/mod_picker. Presets et graines | Vérifier conflits, modificateurs personnalisés, calcul et export par combinaison. Les variantes d’entraînement et les mods sans représentation externe restent locaux |
| Étoiles et PP | D/difficulty.rs, D/mode_cache.rs, K/profiles.rs. Précalcul, cache, PP max, recalcul et exclusions | Vérifier tri avec mods pendant défilement, invalidation après mise à jour et parité sur misses, sliderbreaks et transformations. Pas d’équivalent confirmé du compteur progressif RitsuLiveStarCounter |
| Standard | C/lib.rs, C/health.rs, D/live.rs. Horloge audio, entrées, vie, jugements, pause, transitions | Recette de la première table, sons de ticks, follow points, empilements, faible santé, régions de break et mods visuels. Vidéo, storyboard et skin de map incomplets |
| Taiko | C/taiko.rs, D/taiko.rs. Notes, mains, rouleaux, swells, scores | Comparer tolérances, gros objets, vie et effets des mods. Touches tactiles absentes |
| Catch | C/catch.rs, D/catch.rs. Fruits, gouttes, bananes, déplacements et hyperdash | Vérifier déplacements aux bornes, score, vie, effets et précision après reprise |
| Mania | C/mania.rs, D/mania_ui.rs. Colonnes, accords, holds, mods de touches et conversions | Vérifier relâchements, doubles claviers, scroll et timings. Interface tactile absente |
| Replays et entraînement | D/playback.rs, D/osr.rs, U/replay.rs. Recherche, pas à pas, vitesse, marqueurs et segments selon le mode | Vérifier réimport externe, format libre, positions et précision à la milliseconde. Étendre les outils standard aux autres modes et la sauvegarde après échec |
| Résultats et Ranked | U/results.rs, U/ranked.rs, D/ranked.rs. Comparaison et classement locaux | Contrôler ouverture des replays depuis les classements, détail des scores, profils sans fichier local, cohérence des quatre modes. Aucune soumission |
| Profils | D/profiles.rs, D/statistics.rs, D/playtime.rs. Avatar, bannière, historique, maîtrise, comparaison et estimation de durée | Durée calculée sur demande par hash, pauses fusionnées, vitesse fixe. Pas de mesure du temps réellement passé. Compléter règles de bascule natives, synchronisation consentie et compteurs SD/PF |
| Speedrun | D/speedrun.rs. Objectifs et rangs estimés | Vérifier reprise, objectifs natifs, règles d’échec et changements de profil. Les rangs sont des estimations locales |
| Éditeur | D/editor et D/editor_flow.rs. Édition standard, timeline, test, copie et export | Édition des autres modes, outils complexes de timing, médias, storyboard et ergonomie de sélection à compléter |
| Skin Workshop | D/workshop.rs, U/workshop. Bibliothèque, sources, retouches, calques, versions et export Legacy | Vérifier pièces absentes et dépendances des versions, couverture des modes natifs, export des transformations locales et compatibilité avec plusieurs skins |
| Interface Workshop | K/interface.rs, U/settings/interface.rs. Song Select et quatre blocs de résultats | Menu Play, variantes par bloc, g0v0, reprise des layouts C#, priorité des interfaces de skin et prévisualisation complète à porter |
| Mapperatorinator | D/editor/mapperatorinator. Installation explicite, génération CPU, import OSZ | Essai réel requis. Python 3.10, GPU, presets, dépendances amont sans empreintes épinglées. Ni flux ni presets en ligne |
| Twitch | D/twitch.rs, K/twitch.rs. Lecture anonyme et modération locale | Tester canal réel avec consentement. Ajout manuel. Authentification et réponses hors périmètre du client Rust actuel |
| Maintenance | D/preferences/maintenance.rs, D/hidden.rs, D/score_admin.rs | Sauvegarde et restauration complète de profil, restauration des archives de maps, journal et nettoyages avec aperçu à prévoir. Pas de suppression groupée automatique |
| Plateforme et rendu | D/settings.rs, crates/framework. wgpu, D3D11 expérimental, affichage, volume, périphériques et profiler | Vérifier écrans multiples, DPI, reprise du plein écran, périphérique débranché, stylet, capture et latence audio exclusive. Aucun benchmark dans ce lot |

## Hors périmètre de la recette locale

Authentification du compte de jeu, envoi de scores, services privés, LAN, discussion globale, boutique, télémétrie et distribution signée ne conditionnent pas la jouabilité hors ligne. Les propositions futures du ROADMAP C# ne sont pas assimilées à des fonctions livrées. Le client C# n’a pas été modifié. Les tests de compatibilité interclients restent à faire.

## Contrôle de la palette

Les 34 chaînes de commande uniques trouvées dans osu.Game/Commands correspondent toutes à un nom dans les 50 entrées de D/commands.rs. Cette vérification porte sur les noms. Les paramètres, les dialogues, la disponibilité par mode et la validation des résultats restent à comparer.

`/attributes` · `/bpm` · `/compare` · `/compare profile` · `/compare score` · `/compare top` · `/favorite` · `/history` · `/import replay` · `/map` · `/map find` · `/mapper top` · `/mods` · `/mostplayed` · `/nochoke` · `/pinned` · `/profile` · `/profiler continuous` · `/profiler spikes` · `/profiler start` · `/profiler stop` · `/queue add` · `/queue next` · `/reach` · `/recent` · `/recommend` · `/scores` · `/session save` · `/simulate` · `/simulate map` · `/strains` · `/top` · `/visualize` · `/whatif`

## Index des 226 clés C#

Source de référence dans osu.Game/Configuration/OsuConfigManager.cs, enum OsuSetting. Classement fonctionnel manuel par rapprochement avec K/lib.rs, les modèles locaux et les contrôles du client. Une équivalence locale désigne un parcours Rust apparenté. Elle ne garantit pas la persistance de chaque valeur C# ou une correspondance exacte des valeurs par défaut. Les options héritées de Torii peuvent être inactives même dans le client de référence.

### Équivalent local (64)

`Ruleset` · `GameplayCursorSize` · `AutoCursorSize` · `DimLevel` · `BlurLevel` · `LightenDuringBreaks` · `KeyOverlay` · `PositionalHitsoundsLevel` · `AlwaysPlayFirstComboBreak` · `FadePlayfieldWhenHealthLow` · `MouseDisableButtons` · `MouseDisableWheel` · `ConfineMouseMode` · `AudioOffset` · `VolumeInactive` · `MenuTips` · `MenuParallax` · `Prefer24HourTime` · `DisplayStarsMinimum` · `DisplayStarsMaximum` · `SongSelectGroupMode` · `SongSelectSortingMode` · `SongSelectCollectionFilter` · `RandomSelectAlgorithm` · `ShowFpsDisplay` · `ToriiPerformanceCounter` · `SongSelectBackgroundBlur` · `ShowConvertedBeatmaps` · `Skin` · `CycleSkinsThroughFavoritesOnly` · `ShowHitCircleNumbers` · `BeatmapColours` · `BeatmapHitsounds` · `PreferNoVideo` · `Scaling` · `ScalingPositionX` · `ScalingPositionY` · `ScalingSizeX` · `ScalingSizeY` · `UIScale` · `HitLighting` · `ShowOnlineExplicitContent` · `ComboColourNormalisationAmount` · `ReplaySettingsOverlay` · `AlwaysRequireHoldingForPause` · `HitsoundVolume` · `ToriiKeyDebounceEnabled` · `ToriiKeyDebounceThresholdMs` · `ToriiAutoHideToolbar` · `ToriiConfirmDangerousButtonsOnLongAttempts` · `ToriiSkipBreaksEnabled` · `ToriiConstantHitsoundVolume` · `ToriiSkipBreaksSingleConfirmation` · `RitsuSkipBreakToEnd` · `RitsuCatalogueProvider` · `RitsuPlaytimeMode` · `RitsuTwitchEnabled` · `RitsuTwitchChannel` · `RitsuTwitchBlockedUsers` · `RitsuTwitchQueueOpen` · `RitsuTwitchQueueLimit` · `RitsuTwitchViewerLimit` · `RitsuTwitchStarMinimum` · `RitsuTwitchStarMaximum`

### Partiel ou accessible autrement (21)

`HUDVisibilityMode` · `MenuMusic` · `BeatmapDetailTab` · `BeatmapLeaderboardSortMode` · `BeatmapDetailModsFilter` · `ToolbarClockDisplayMode` · `ShowFirstRunSetup` · `ShowToriiWelcome` · `RitsuBackgroundAnimation` · `RitsuInterfaceStyle` · `ReplayPlaybackControlsExpanded` · `BeatmapListingFeaturedArtistFilter` · `BeatmapListingToriiFilter` · `BeatmapListingAiFilter` · `ToriiLegacyFooterUseSkin` · `ToriiLegacySongSelectFooter` · `ToriiStableResults` · `UseV2ResultsScreen` · `ToriiDifficultyRecalcMode` · `RitsuCalculateMapPerformance` · `RitsuLeaderboardScope`

### État interne, migration ou tutoriel (25)

`LastKnownBuildStream` · `Version` · `ToriiWelcomeMigrated` · `RitsuBackgroundMigrated` · `LastProcessedMetadataId` · `ProfileCoverExpanded` · `ShowMobileDisclaimer` · `ToriiGlassDefaultMigrated` · `ToriiNewThemePopupPending` · `ToriiInputAudioHzAutoTuned` · `ToriiInputAudioHzRetunedWeakQuad` · `ToriiNovaRendererMigrated` · `ToriiToolbarHintShown` · `ToriiStablePromoShown` · `ToriiSongSelectViews` · `ToriiToolbarToggleCount` · `AlphaPpDevModeEnabled` · `ToriiSkipBreaksBriefingSeen` · `ToriiStableOptInMigrated` · `ToriiResultsNoticeSeen` · `ToriiStableDisclaimerSeen` · `ToriiAppliedDifficultyVersions` · `ToriiSeenRealmDifficultyVersions` · `RitsuInterfaceSetsConverted` · `RitsuLastVersion`

### Service, compte ou fonction externe écartée du MVP local (36)

`Token` · `FloatingComments` · `Username` · `SavePassword` · `SaveUsername` · `ChatDisplayHeight` · `NotifyOnUsernameMentioned` · `NotifyOnPrivateMessage` · `NotifyOnFriendPresenceChange` · `DiscordRichPresence` · `UserOnlineStatus` · `MultiplayerRoomFilter` · `HideCountryFlags` · `MultiplayerShowInProgressFilter` · `MultiplayerShowFullFilter` · `EditorSubmissionNotifyOnDiscussionReplies` · `EditorSubmissionLoadInBrowserAfterSubmission` · `WasSupporter` · `LastOnlineTagsPopulation` · `DashboardSortMode` · `DashboardDisplayStyle` · `PMFriendsOnly` · `ToriiServerPulseEnabled` · `UserAuraEnabled` · `EquippedNameColour` · `EquippedCursorTrail` · `OwnedCursorTrails` · `CursorTrailCustomisations` · `CursorTrailAdjustUnlocked` · `CosmeticStoreDisabled` · `CosmeticStorePotatoMode` · `CosmeticsReducedMotion` · `CosmeticsHidden` · `ToriiPointsBalance` · `ToriiPointsFeedCursor` · `RitsuTwitchReplies`

### Options d’éditeur sans équivalence confirmée (18)

`EditorDim` · `EditorWaveformOpacity` · `EditorShowHitMarkers` · `EditorAutoSeekOnPlacement` · `EditorLimitedDistanceSnap` · `EditorShowSpeedChanges` · `EditorTimelineShowTimingChanges` · `EditorTimelineShowTicks` · `EditorContractSidebars` · `EditorScaleOrigin` · `EditorRotationOrigin` · `EditorTimelineShowBreaks` · `EditorAdjustExistingObjectsOnTimingChanges` · `EditorShowStoryboard` · `EditorShowVideo` · `EditorBackgroundParallax` · `EditorBackgroundBlur` · `EditorLightenDuringBreaks`

### Plateforme, export vidéo ou distribution à étudier (14)

`ReleaseStream` · `RitsuAutomaticUpdateCheck` · `ScreenshotFormat` · `ScreenshotCaptureMenuCursor` · `SafeAreaConsiderations` · `ForceSDL3` · `ToriiPotatoMode` · `ToriiInputAudioHz` · `ToriiRenderResolution` · `ToriiRenderSkin` · `ToriiRenderMotionBlur` · `ToriiRenderShare` · `ToriiExclusiveAudioPeriod` · `EnableOboeAudio`

### Autres écarts à traiter ou à vérifier (48)

`MenuCursorSize` · `GameplayCursorDuringTouch` · `ShowStoryboard` · `GameplayLeaderboard` · `ShowHealthDisplayWhenCantFail` · `MenuVoice` · `CursorRotation` · `MenuParallaxScale` · `GameplayParallax` · `ModSelectHotkeyStyle` · `BeatmapListingCardSize` · `UnslantedSongSelectUI` · `BeatmapSkins` · `IncreaseFirstObjectVisibility` · `ScoreDisplayMode` · `ShowModDifficultyAttributes` · `ExternalLinkWarning` · `ScalingBackgroundDim` · `IntroSequence` · `UIHoldActivationDelay` · `StarFountains` · `MenuBackgroundSource` · `RitsuBackgroundStyle` · `RitsuInterfaceBackground` · `GameplayDisableWinKey` · `SeasonalBackgroundMode` · `AutomaticallyDownloadMissingBeatmaps` · `TouchDisableGameplayTaps` · `ModSelectTextSearchStartsActive` · `AlwaysShowHoldForMenuButton` · `AutomaticallyAdjustBeatmapOffset` · `UITheme` · `CustomUIHue` · `CustomUIHueEnabled` · `CustomUIHueApplyToMenu` · `CustomUIHueApplyToOverlays` · `CustomUIHueApplyToSettingsPanel` · `CustomUIAccentEnabled` · `CustomUIAccentHue` · `CustomUIAccentUnlocked` · `MenuCursorStyle` · `UseGameplayCursorInMenus` · `ToriiLegacyFont` · `RitsuSkinInterfacesOverride` · `RitsuLiveStars` · `RitsuPerformanceWorkerPriority` · `RitsuPerformanceGroupInterval` · `RitsuTwitchAutoAdd`
