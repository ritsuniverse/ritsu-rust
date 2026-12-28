# Ritsu UI guide

What Nathan approved, for the Rust client. Paths in the 4.0 sections start at the root of this repository. Pictures are in the ai-workspace.

- Coloured emphasis marks the current action, a state change or the headline result. Pair colour with a readable label.
- Keep one primary action, with reset and back nearby.
- Reuse the controls of the framework, and look at the screen in a narrow window before fixing a width.
- Once a design is approved, write the concrete rule, why it helps and a picture. No speculative rules.

## Approved: 4.0 main menu (Nathan, 2026-12-24)

Use for any 4.0 screen that is a hub, and for slanted rows, cards under them and exit questions. Built in the Rust client: `crates/client/src/menu.rs` and `menu/`. How to write it is in the `ritsu-framework` skill of this repository. Pictures: `projects/ritsu/previews/2026-12-24-menu-principal-rust.png` in the ai-workspace, and the preview `2026-12-24-roles-interfaces/comparer-menu.html` next to it.

- **It answers "where do I pick up?".** Play opens Song Select at once, with no step that holds a single choice. Library, Create and Exit follow. What makes things (beatmap editor, both workshops, Mapperatorinator) is grouped under **Create**.
- **Two layouts, the player's choice.** **Side by side** (default): the band and slanted buttons of the C# client. **Stacked**: like osu!stable, a large logo on the left and one bar per button coming out of it, in the order play, library, create, settings, exit. Colours, cards and shortcuts are the same in both.
- **Three states.** Logo alone, menu, Create. Escape goes back one state, and six seconds without input leave the logo alone, twice the size it has in the row, with the top bar put away. Any plain key or click brings the buttons back.
- **One colour per button**, kept from the C# client, with a brighter fill on hover, a wider button and white drawings. Pink stays the accent of cards and menus.
- **Cards say what comes next.** Under the buttons: **Continue** (the last play, with its difficulty, mods and how it ended, even failed or left) and **Play queue**. A card with nothing to say is not shown. Without beatmaps, they give way to **Get beatmaps** and **Link an osu!lazer folder**.
- **A click does the obvious thing, a right click offers the others.** Continue plays again; its menu shows the map in Song Select or adds it to the queue. A destructive entry comes last, in red, below a line.
- **Keys live in tooltips**, as name and key, and follow the player's own shortcuts. No row of keys on the screen. One tip appears at the bottom each time the menu returns.
- **The music moves the screen.** Bars around the logo, flashes on the sides on the beat, stars in choruses, the hovered icon dancing. **None** in the interface animations removes all of it.
- **Leaving is quick but never by accident.** The exit button, or Escape held on the logo alone, closes with a fade. A short Escape and the exit key ask first. The hold time is a setting (0 to 500 ms, 0 always asks). A running download always asks, and is named in the question.
- **Narrow windows tighten, never cut.** Buttons get closer, their names wrap, and what does not fit in a card is counted ("+2").

## Approved: 4.0 top bar and icons (Nathan, 2026-12-25)

Use for the bar, any panel that opens from it, notifications and every icon of a 4.0 screen. Built in the Rust client: `crates/client/src/topbar.rs`, `media` and `notices`. Picture: `projects/ritsu/previews/2026-12-25-barre-du-haut-rust.png` in the ai-workspace.

- **One bar for every screen**, in this order: settings, home, library, workshops, game modes, search, then downloads, music, clock, profile and notifications. The player can change the order of these last four in the Interface Workshop. What a screen does not offer is dimmed, not moved.
- **One panel at a time.** It opens under its button. A click outside or Escape closes it and does nothing else, and nothing behind reacts.
- **A narrow window shortens texts, never buttons**: first the song title, then the running time, then the profile name.
- **Notifications are sorted by what the player must do**: to act on, in progress, done. The bell counts what was not seen. Cards pass in the corner, and wait for the end of a play.
- **A message says what happened and what the game does instead**, in words, without the system's own error text when the cause is known: "X.osk is no longer in Downloads. Using Argon until you choose another skin."
- **Icons are filled, white, and drawn from one set**, so they stay sharp at any size. Outline only when the empty part carries the meaning. No picture among them.
- **Play is a hit circle with a 1**, not the Ritsu logo, which stays on the large circle next to it.

## Approved: 4.0 search (Nathan, 2026-12-25)

Use for the search, and for any panel where the player types and picks a row. Built in the Rust client: `crates/client/src/finder.rs` and `finder/`. Picture: `projects/ritsu/previews/2026-12-25-recherche-rust.png` in the ai-workspace.

- **One field for everything**: screens, beatmaps, settings and commands. Ctrl+K opens it, the top bar shows the key. Typing `/` keeps only the commands.
- **The panel is the field.** Large text at the top without a box, a thin line, then the rows. The screen behind is dimmed and does not react.
- **Rows in named groups, one size.** Icon or cover, name in bold, a short grey detail beside it, and on the right the current value, the stars or the shortcut. Typed letters are gold and underlined. The chosen row has a pink edge.
- **Everything works from the keyboard.** The first row is chosen, arrows move, Enter runs, Tab completes or jumps to the next group, Escape goes back before it closes.
- **The answer comes while typing, nothing changes before Enter.** Scores, graphs and values show in the same panel. Deleting asks for Enter twice.
- **What cannot run stays in the list**, faded, with its reason on the right.
- **A setting opens where it is**, lit in violet for a moment, name and control together.
- **An empty field is useful**: the latest choices first, then the screens and the likely next actions.
- **A scroll bar only when something is hidden**, and no group title without rows.

## Approved: 4.0 Song Select (Nathan, 2026-12-25)

Use for Song Select, and for any screen that pairs a long list with the details of one row. Built in the Rust client: `crates/client/src/song_select/modern.rs` and `modern/`. Picture: `projects/ritsu/previews/2026-12-25-song-select-rust.png` in the ai-workspace.

- **The row chosen on the right, what it is on the left.** Title, mods and values at the top, ranking under them, one row of buttons at the bottom, and the logo to play.
- **Mods show their effect in place**: before, an arrow, after, red when harder. The player can keep only the difference or only the colour.
- **The Stats button swaps bars for the graph and pp.** What opens slides out, and the parts under it move down. Nothing covers its neighbour.
- **The list is slanted or classic, by choice**, never tied to the interface set. The chosen row comes out and keeps its place when the window or the values change.
- **Usual filters stay visible, the others wait behind Advanced.** Search, stars, favourites, sort, group and collection on three lines. pp range, size of the pp groups, pp calculation and converts come out under them, and the first three lines do not move.
- **A put-away filter still in use says so**, with a pink dot on its button.
- **A value kept for later is a switch, a filter of the moment is a button that turns pink.** Show converts is a switch, Favourites is a button.
- **Narrow windows wrap a line of controls** and stretch each line to the same edges, instead of shrinking the controls.

## Approved: 4.0 mod screen (Nathan, 2026-12-25)

Use for the mods, and for any screen where the player combines options and wants to know what each one costs. Built in the Rust client: `crates/client/src/mods.rs` and `mods/`. Picture: `projects/ritsu/previews/2026-12-25-mods-rust.png` in the ai-workspace.

- **A click applies at once.** No Apply button, and closing the screen loses nothing. The footer keeps Reset, Done and Edit.
- **What an option would change shows before the click.** Resting the pointer on a mod updates the strip at the bottom: stars, BPM, length, difficulty, pp and score multiplier.
- **Options that cannot go together are dimmed, not blocked.** Clicking one swaps it with the mod it replaces.
- **Say whether the play counts**, and name what prevents it.
- **Settings of an option are behind a right click or Customise.** A yellow dot marks a changed one, a double click on its handle brings back the usual value, a click on a number lets the player type it.
- **Detailed, Compact or Tiles, and icon, text or both on the badges**, by choice. All four game modes share the screen.
- **One colour per family, in one piece.** Never a colour showing around a button or an icon: Nathan noticed a one-pixel fringe.

## Approved: 4.0 play, pause and results (Nathan, 2026-12-25)

Use for anything shown before, during or after a play. Built in the Rust client: `launch.rs`, `gameplay/extras.rs`, `intermission.rs` and `results/` in `crates/client/src`. Pictures: `projects/ritsu/previews/2026-12-25-resultats-rust.png` and `2026-12-25-analyse-rust.png` in the ai-workspace.

- **Quick settings hold what is adjusted between two plays**: dim, blur, offset, volumes. No skin choice there: Nathan finds it irrelevant. It stays in Settings.
- **The cursor of the skin is always on screen when the player has to aim**, above everything, including on the target that resumes a play.
- **The in-game leaderboard is Compact, Full or Hidden.** Compact folds while playing and opens in breaks. Tab hides it and brings back the mode it had. Its rows are in "Approved: scores and simulation". Its look is not approved: Nathan is not fond of it and wants it redone later.
- **The failed menu comes after one second**, not the 2.5 of osu!. Do not make the player wait for an animation.
- **What lowers a displayed value is an option, off by default**, such as the pp cost of pauses. The profile keeps full pp.
- **Results compare first**: with the best score or the last try, then what was missing for the next rank. A click on a mistake shows it in the replay.

## Approved: 4.0 looks (Nathan, 2026-12-27)

Use for any screen that exists in Ritsu, Lazer and Stable. Built in the Rust client: `results/lazer.rs`, `results/stable.rs`, `launch.rs` and `presentation/stable.rs` in `crates/client/src`. Pictures: `projects/ritsu/previews/2026-12-27-resultats-stable-rust.png` and `2026-12-27-resultats-lazer-rust.png` in the ai-workspace.

- **Three looks over one game.** Same scores, mods, settings and keys. Only places and drawings change, and the bottom buttons stay those of Ritsu in the results.
- **Stable means the images of the skin**, where osu!stable puts them. An image the skin lacks is drawn at the same place, never left empty.
- **What osu!stable does not show goes on its own panel** (pp, unstable rate, comparison), away from the parts of the skin.
- **Looks can be mixed.** The results and the loading each have a setting, and follow the look until the player chooses.
- **While loading**: a cover in Ritsu, under the logo over a blurred background in Lazer, bottom left over a clear background in Stable.

## Approved: 4.0 guides (Nathan, 2026-12-26)

Use for any help shown over a screen. Built in the Rust client: `guide.rs` and `guide/` in `crates/client/src`. Picture: `projects/ritsu/previews/2026-12-26-guides-rust.png` in the ai-workspace.

- **One guide per screen, opened by itself on the first visit only.** The ? button and F7 show it again. "Turn off guides" is on the first card.
- **The screen itself is the picture**: everything goes dark except the part being explained, outlined in pink, with a small card beside it.
- **A short title and one or two sentences.** The key to press sits in the corner of the card.
- **Three forms by choice**: step by step (usual), all at once, or try it yourself. Never during a play.

## Approved: 4.0 Library and Get beatmaps (Nathan, 2026-12-26)

Use for a tree beside a list, for drag and drop, and for a page of online results. Built in `crates/client/src/shelf.rs` and `shelf/`. Preview: `projects/ritsu/previews/2026-12-24-roles-interfaces/ritsu.html`.

- **One place for what is installed and what is sorted.** Installed beatmaps, then collections with their folders, and the details of the selection on the right.
- **Importing files stays in Settings**, and in the first launch. Downloading has its own button and its own screen.
- **The buttons at the bottom have one size and place everywhere**, those of Song Select. Take them from `footer.rs`, never from a screen.
- **A smart collection is a combination of conditions**, on anything, never a search already filled in.

## Approved: blocks of conditions (Nathan, 2026-12-26)

Use where the player combines conditions. Built in `crates/client/src/shelf/rule.rs`. Preview: `comparer-conditions.html`, third form. Nathan moved on to the next step after they were built.

- **Buttons to click, no lists to unfold.** The plus of a block opens every condition as a button, sorted by what it is about.
- **Everything in a block has to be met, one block is enough.** The word between two blocks says so.
- **A click adds or sets, a right click does the opposite**: without this mod, or remove the condition.
- **A value opens under its own button**: how to compare, a slider whose number can be typed, and the usual values.
- **The result follows each change**, with the play that explains each row. Done saves, Cancel and Escape bring back what was there.

## Approved: 4.0 Profile and Ranking (Nathan, 2026-12-26)

Use for a page of numbers about the player, and for choosing between profiles. Built in `crates/client/src/profile.rs` and `profile/`. Preview: `projects/ritsu/previews/2026-12-24-roles-interfaces/ritsu.html`.

- **One page instead of windows.** Numbers first, then sections as tabs that the player orders and hides.
- **Several layouts of the same blocks**, chosen in Edit and in Settings.
- **A panel that has nothing to compare says what it is for**, in one sentence, instead of staying empty.
- **An estimate is called an estimate.** The rank is never shown as an official one.
- **Changing profile changes the scores, nothing else the player sees**: same page, same music, playing or paused as before.
- **Archive, not delete.** The question says what is kept.

## Approved: 4.0 workshops (Nathan, 2026-12-27)

Use for a screen where the player changes how the game looks. Built in `crates/client/src/workshop.rs`, `settings/atelier.rs` and `bench.rs`. Preview: `projects/ritsu/previews/2026-12-24-roles-interfaces/ritsu.html`.

- **What to change on the left, the scene in the middle, its settings on the right.** Both workshops share this page.
- **What belongs to the play is in the Skin Workshop**, the place of the HUD included. Each skin keeps its own arrangement. The Interface Workshop has every other screen.
- **The top bar stays above both workshops**, with an icon for each. Leaving through it asks first about unsaved changes.
- **The beatmap and the music go together.** The song chosen in the music player is the one shown, at the same place and with the same pause. Moving one moves the other.
- **It opens at once.** What is slow to read comes after, and is not read again while the files are the same.
- **Nothing is hidden behind the buttons at the bottom**, the time line included.

## Approved: 4.0 reading, languages and first launch (Nathan, 2026-12-27)

Use for texts, menus that order a list, and windows over a screen. Built in `crates/client/src/settings/setup.rs`, `commands.rs`, `score_details.rs`, `skill_card.rs` and `profile/achievements.rs`.

- **The first launch asks little and can be skipped**: language and reading, beatmaps, look, skins, keys. **Skip** keeps what was already chosen. Languages are tiles written in their own language.
- **Every language fits.** Shorten the words before the letters.
- **A right click on a list of choices orders it**: by hand, A–Z or by use, with a star to keep one at the top.
- **A menu hangs under the whole box that opens it**, as wide as it, never over it.
- **Achievements show what is done, what is close and what is left**, each as one bar cut into steps.
- **Badges of the same kind have the same size**, whatever is written on them, and stay sharp.
- **What waits for an answer is counted on its button**: Twitch requests on the queue, with one notification that opens it.
- **A thing is managed in one place**: profiles on the Profile page, not in the settings too.
- **Every screen has the same Edit**, the main menu included.
- **In the top bar**, downloads are on the left of the song, and lines separate the two workshops from their neighbours.

## Approved: scores and simulation (Nathan, 2026-12-28)

Use where a score is shown, opened or made up. Built in `results/simulate.rs`, `results/modern.rs`, `faces.rs` and `gameplay/extras.rs` in `crates/client/src`.

- **A click on a score opens its results screen, a right click opens the compact preview.** A score without a replay still opens the preview.
- **The simulation is the results screen itself**, in the look of the player, never a form or sliders under it. The mods are changed there too.
- **A number is changed where it is read.** Click it and type. A thin line under it says so. A right click brings back the usual value.
- **What the player types stays, the rest makes room**, so the play is always possible: a combo cut in two adds a miss.
- **A result can be typed too.** Typed pp find the nearest play that exists and show its real pp: 400 may become 401. Above the maximum, it is the perfect play.
- **An estimated total is called an estimate**, and a value that a made-up play cannot have, such as the unstable rate, stays a dash.
- **A player is a picture**, the one of the profile, in the lists of scores and during a play. Without a picture, the first letter on a colour.
- **The row of the player has the size of the others and folds with them**: rank and picture. Only its colour tells it apart. Open, it shows the score in place of the name, never "You".

## Approved: interface animations (Nathan, 2026-12-28)

Use for anything that appears, opens or is pressed. Built in `crates/framework/src/ui/motion.rs`. The choice is in Settings, Appearance, and in the setup wizard.

- **Four levels that are plainly different**: None is still, Light only fades, Normal (the default) follows osu!lazer, Lively goes further and bounces. When two levels look alike, the setting is useless.
- **Durations come from osu!lazer**, not from taste.
- **Light never moves anything**, the logo and the top bar included.
- **A movement never delays the player.** What appears can be clicked at once, where it will end.
- **The play is not concerned.** Its effects have their own settings.

## Approved: during a play (Nathan, 2026-12-28)

Use for the objects, the keys and the skin. Built in `gameplay/` and `skin.rs` in `crates/client/src`, and `skin_switch.rs` in `crates/desktop/src`.

- **Circle when hit is one list of three**: Classic (the default), Burst and Instant. The key overlay is another subject, with its own setting.
- **The key overlay counts every press** and always shows in replays.
- **An element drawn by a skin takes everything from the skin**: images, digits and text colour. Where the skin says nothing, do as osu!lazer.
- **The skin changes from the keyboard, even during a play**, with the keys of osu!lazer: Ctrl+Shift+E, R and T for previous, random and next. The play does not stop.

## Approved: settings of this round (Nathan, 2026-12-28)

- **A screen has one icon everywhere**: the two workshops have in Settings the icons of the top bar.
- **Several beatmap folders, one list.** Each is only read. A difficulty found twice is shown once, from the first folder.
- **An online page opens from the right-click menu**, in the browser, never from a plain click.

## Approved: import, first launch and errors (Nathan, 2026-12-28)

Use for what is taken from elsewhere, for a step of the setup, and for a question or an error. Built in `settings/setup.rs`, `settings/shell.rs` and `notices/` in `crates/client/src`.

- **An import is one card**: a row per client with its path, a button per kind of thing, one line that says how many were taken, and an undo while the card is open. What is never taken, the account first, is written on the card.
- **The setup uses the same card, not a copy.** It comes after the beatmaps, because the collections need them.
- **An import only changes what it brings.** What the player chose in the setup stays.
- **Ask before a step that leaves the player with nothing**, such as no folder linked. The title names the loss, the note says how to do it later, the pink button goes back to do it, and Enter takes it. The other one goes on. It asks once.
- **A page opened from the settings slides over them** on an opaque ground. Two texts never show through each other.
- **A click on a row of a list never sorts it again.**
- **Any key can be a shortcut**, left and right Shift, Ctrl and Alt apart.
- **An error does not close the game.** It goes back to the main menu and one notification says so, with a button to the folder of the report. Nothing is sent.

# From the C# client

Approved in the C# client, whose classes and `client/` paths are in the neighbouring `ritsu` repository. Keep the decisions, and draw them with the components of this repository. A 4.0 section above wins when both cover the same screen.

## Approved: score simulation (`/visualize`, Song Select footer, F4)

In this client, "Approved: scores and simulation" above wins: the numbers of the results are typed over.

Validated by Nathan in game. Reference implementation: `client/osu.Game/Commands/RitsuSimulationScreen.cs`. When a new tool shows score-like data, start from this screen rather than from a vertical form.

- **Follow Modern V2 results, adapted to the tool.** Reuse its geometry: slanted wedges (`OsuGame.SHEAR`), a title wedge and a darker body wedge, a large light headline value, statistic rows with slanted separators, and the original `AccuracyCircle` (V2 style) on the right. The headline is the tool's result (estimated PP), not the score. Do not repeat a value that is already shown (rank, combo, perfect PP appear once).
- **Design space.** Build inside a `DrawSizePreservingFillContainer` (1280×620, minimum strategy) below the toolbar so narrow windows scale instead of breaking.
- **Map header.** Status badge, title, artist, then the clock and metronome statistics (`BeatmapTitleWedge.Statistic`). Below, one rounded block: the top line holds the ruleset icon, the star rating, then the difficulty name and "mapped by" on a single line; the bottom part is a darker block with object counts on the left (Circles and Sliders, hidden when zero; spinners are not shown because they are irrelevant here) and CS/AR/OD/HP on the right, using `BeatmapTitleWedge.DifficultyStatisticsDisplay` at full size. There is no gap or width difference between the two parts.
- **Colours.** Text and the bars above statistics use `StarRatingDisplay.ForegroundTextColour`, not the raw difficulty colour, which becomes unreadable on dark panels. Hit-result labels use `OsuColour.ForHitResult`.
- **Inputs are parallelograms.** Only the plate is sheared (about 0.18, the same slant as the 10° separators); the text stays upright. Plates have fixed widths aligned to the left of their column (about 146 px for accuracy and combo, 84 px for judgements) so spacing stays regular. Their height follows the font. Set `Size = Vector2.One` on a relative-size `OsuTextBox`, because its default height is absolute.
- **Counts.** Main judgements read `672×`; secondary ones read `587/587` with a smaller maximum. Editable fields sit next to the read-only count of the same group.
- **Actions are footer modules, not buttons in the content.** Use `ScreenFooterContent.Argon` with `ScreenFooterButton`: Mods (lime) and Reset (blue), the same modules as Song Select. F1 opens the mods and F2 resets, only when pressed alone. The Song Select footer has a matching Simulate module (pink, the Screenshot accent). F4 alone opens it; Alt+F4, Ctrl+F4 and other combinations must never be captured, and F4 is ignored in gameplay, the editor and the simulation itself.
- **Background parallax.** Draw the beatmap background inside a `ParallaxContainer` so it follows the user's menu parallax setting.
- **Tests.** The footer is absent in `ScreenTestScene`; trigger actions with their keys (F2) in visual tests.

## Approved: list panels (play queue, Manage collections)

Validated by Nathan in game. Reference implementations: `client/osu.Game/Library/RitsuQueuePanel.cs` (Tab in Song Select) and `client/osu.Game/Collections/RitsuFolderTree.cs`, `RitsuFolderPanel.cs`, `RitsuCollectionBrowser.cs` (Manage collections). Start from these when a screen lists difficulties or organises them.

- **One colour family.** Use the queue colours, shared through `RitsuCollectionStyle`: background (25,24,34), surface (35,33,47), raised/header (42,40,56), controls (58,55,80) and secondary text (157,153,179), with `Pink1` as the only accent. A green row (31,58,42, light green icons) means "contains the current difficulty"; a dark pink row with a pink border marks a drop target; a pink border marks the selection.
- **Sheared header.** A 36 px header sheared with `OsuGame.SHEAR`, content unsheared: pink icon, the name, then a short summary in secondary text ("N maps"). Do not show information players do not use (a collection's total length was removed).
- **Difficulty rows look like queue rows.** 50 px, 40 px rounded cover, title on the first line, then star rating, difficulty name and length (`difficultyLine`). Extra context (the folder tag) is a small badge at the right. Hover actions (go to map, remove) appear at the right on hover, and the badge moves left with them rather than being covered.
- **Secondary actions are icon-and-text actions**, not rounded buttons: the main one in pink, the others in secondary text, a destructive one in red aligned right. An action that does nothing now (Undo) is hidden rather than disabled.
- **Direct manipulation over forms.** Rename with a double-click on the name, where it is shown (`RitsuRenameText`: Enter or clicking away keeps it, Escape cancels). Move by drag and drop, with a ghost under the cursor (first title, "+N more selected", what the drop will do) and the target row highlighted; no "Move to" dropdowns or Move buttons. Click selects, Ctrl and Shift extend the selection, double-click opens the map.
- **Every row has a right-click menu** repeating its actions (go to map, play now, add to play queue, remove; for collections and folders: rename, new folder, add to play queue, delete). Wrap the panel in an `OsuContextMenuContainer`.
- **Hints go in tooltips**, not in coloured text in the layout. Keep visible text for state that matters (for example a note about a "One folder only" rule).
- **Consistent removal.** Every remove control in the same window has the same effect: in Manage collections, the ✕, the menu entry and the − buttons in the tree all remove the difficulty from the collection and all its folders, and Undo restores it. Taking a difficulty out of a folder only is done by dragging it onto its collection.

## Approved: Skin Workshop (Settings › Appearance › Skin Workshop)

Validated by Nathan in game on 2026-12-04. Reference implementation: `client/osu.Game/Screens/SkinWorkshop/` (`SkinWorkshopScreen.cs`, `WorkshopSimulation.cs`, `WorkshopSettingRow.cs`). Start from it for editors that change something drawn in gameplay.

- **Three columns around a live result.** Categories on the left (220 px), the live gameplay preview of the current map in the centre, the selected category's settings on the right (320 px), all in the list-panel colours. Categories that do not apply to the selected skin are hidden, not disabled.
- **Show the element itself above its settings.** A 180 px view above the settings shows the element being edited, alone and large enough to fill the view, centred, as a real gameplay object drawn with the unsaved draft. It is a still frame by default; hovering it plays the object's animation, and it returns to the still frame when the mouse leaves. Where the element is interactive by nature (the cursor), it follows the mouse instead. One view per category, never a grid of all elements. Categories with nothing to draw (sounds, element toggles) have no view; their settings take the whole column.
- **Changed values are marked, not listed.** A pink marker on every value that differs from the skin; the footer holds **Reset** (F2), **Compare** (F3, a toggle showing the original) and **Save** (Ctrl+S), and leaving with unsaved changes asks to save or discard.
- **Files come from the system.** Choosing an image or sound opens the native file window where available; files dropped on the screen open a dialog assigning each one to an element.

Library browser, validated by Nathan in game on 2026-12-05 (`WorkshopLibrary.cs`, `WorkshopSkinTile.cs`, `WorkshopSectionTitle.cs`):

- **The centre holds the library; Tab swaps it for the live preview.** The enlarged view above the settings already shows the edited element, so the centre is free for browsing. A footer module (**Gameplay**, Lime1, lit while the preview shows) and **Tab** switch the centre between the two with a 150 ms fade; the preview stays loaded while hidden. Tab is taken over by the screen, even from a text field, so it never reaches the game's own Tab action.
- **Organise like an editor bar, look like Ritsu.** The organisation follows the Geometry Dash editor: a category on the left, sheared tabs for its elements above the grid (Pink1 underline on the selected one, remembered per category), then a grid of pictures. The look stays Ritsu's: list-panel colours, Pink1 as the only accent, a 220 px search field at the top right of the grid.
- **One tile per source.** A tile is a 96 px picture of the element as that source draws it, with the source's name below, in Raised; hover lightens it to Control. The item being edited is marked with a Pink1 border and name, never hidden. Pictures load only once on screen. A click acts; right-click offers the same action and any secondary one (Play for sounds). When a style cannot use an element, an explanation replaces the grid instead of an empty one.
- **Separate values from files.** In a settings column, files get their own section after the values: a thin Control separator and a small SecondaryText title (**Files**) with room above it.

Library and sounds refinements, validated by Nathan in game on 2026-12-05 (`WorkshopSkinTile.cs`, `LibraryPictureFrame.cs`, `WorkshopSoundGrid.cs`):

- **Frame pictures on what they draw.** A tile's picture is framed on the element's visible pixels, all its layers together and centred on each other at their real relative sizes, so transparent margins neither shrink nor shift it. Cursors and trails are the exception: framed on their opaque part (a soft glow left out, so the colours read true), at most 64 px in the 96 px tile, and never enlarged past their own pixels (an @2x image counts twice its game size). Filling the tile with an enlarged cursor was rejected: it pixelated most of them.
- **Centre the grid.** The tile grid is as wide as the columns that fit and centred, so the space left over is shared by both sides.
- **Many files of one kind are a grid, like the editor.** Sounds are cells in grids with labelled rows and columns (banks × samples, then slider and other sounds), like the editor's sample settings: a click on a cell chooses the file, a set cell shows a note and the pink mark, a small cross clears it, and the file name is in the tooltip.

Interface editing, validated by Nathan in game on 2026-12-06 (Gameplay category) and 2026-12-07 (Interface Workshop, Song Select). Reference implementation: `WorkshopInterfaceEditor.cs`, `WorkshopGameplayPanel.cs`, `WorkshopComponentLibrary.cs` in `client/osu.Game/Screens/SkinWorkshop/`, and `client/osu.Game/Screens/InterfaceWorkshop/`:

- **A screen is a category, named after the screen.** Arranging a screen is a category in the left list ("Gameplay", "Song Select"), never a separate tab or window; the screen itself fills the centre, live, at the screen's shape, with what lies past its edges shaded.
- **Edit on the screen itself.** Click selects, drag moves, with snapping to edges, centres and other elements and pink guides (Alt places freely). The right column holds **Versions**, **Layers** and **Element**, top to bottom; anchor and origin are two 3×3 grids.
- **Components come from the library, Tab away.** Tab covers the screen with a library of components (compact sheared tabs, one tile per source); a pick places it and returns to the screen. On a screen with its own components, the library shows each one in every version, the version in use marked in pink.
- **Screen chrome is a main component of its screen.** The bottom bar and the **Back** button are main components with lazer and stable versions, mixed freely; they change only on the screen that arranges them and return to normal elsewhere and under overlays. In the preview they are inert (Nathan, 2026-12-07).
- **Style rows for main components.** **Opacity** and **Tint** sit under **Element** for every main component; a transparent component keeps working (Nathan, 2026-12-07).
- **Full preview shows the screen alone.** F4 or the footer's **Full preview** hides the bars and tools; no buttons sit over it; only Tab and Escape act.
- **Screens other than gameplay get their own workshop.** The Interface Workshop reuses the Skin Workshop's layout and tools; the main menu's **workshop** opens a submenu with both workshops. The top bar, though shared by every screen, is arranged in the Play menu's category and changed on that screen only, like the bottom bar (Nathan, 2026-12-07, replacing an earlier call for a category of its own).

## Approved: Play menu workshop (Nathan, 2026-12-13)

Use for any screen added to the Interface Workshop.

- One **Sets** list for the whole client, built-in sets first and locked; editing one saves a copy.
- Show the screen at its own shape with a thin outline, and dim whatever reaches past it (list, background, logo), so where the screen ends is plain. No outline in full preview.
- Everything in the preview scales with the screen, the logo included, and the background reaches behind the top bar as in the game.
- Call each element by its component's name (**Top bar**, **Search**), never by its class, on its frame, in **Layers** and in its settings.
- Library tiles of screen components show a picture of each version.

## Approved: local profile banner (framing in place)

Use for choosing and framing a picture shown in the interface (`LocalProfileBannerArea`).

- On hover, the same tool as the profile picture: a 40% black layer with a camera icon. A click chooses a file; right-click offers change, **Reposition** and remove (destructive).
- Framing happens where the picture is shown, not in a window: drag to move, wheel or slider to zoom, with a small bar at the bottom centre (hint, slider, **Cancel**, **Save**). Nothing is stored before **Save**; closing, hiding or switching cancels.
- The picture always fills its area: keep a focal point and a zoom, not a cropped file.

## Approved: menu backgrounds (Nathan, 2026-12-12)

Use for any new Ritsu background (`RitsuBackground`; design pages in `design/backgrounds/`).

- Night blues and lilac, calm enough for the logo and menu to stay the subject. Clouds sit between painted and realistic: soft shapes with visible texture, neither airbrushed nor photographic.
- Every background moves, slowly, in a way that suits it: matter undulates, water sways, rings leave the centre, discs turn, bubbles and triangles rise, stars twinkle. One checkbox stops all of it.
- Offer several styles of the same idea and let Nathan choose; rejected: flowing ribbons and a sea of clouds.
- Small procedural effects must never show their grid, and stay off moons, planets and bright clouds.

## Approved: interface styles for pop-ups (Nathan, 2026-12-12)

Use for any new window or pop-up that should follow **Interface style** (`RitsuPanelBackdrop`, `RitsuInterfacePalette`).

- Three styles: the chosen Ritsu background under a dark gradient (default), a calm flat panel with low waves, and frosted glass.
- Take buttons, rows, fields and rings from the palette, never from fixed colours; destructive actions stay red in every style.
- Dialog buttons have no triangles.
- Small surfaces (menus, popovers) use the compact panel: a still background, built the first time it opens, that keeps the owner's border (Nathan, 2026-12-12).

## Approved: stable beatmap list (Nathan, 2026-12-13)

Use for any stable-version component of Song Select.

- Draw it with the skin's images, colours and font; fall back to the classic skin. Draw a skin's image whole, never sliced to fit.
- A panel rests past the screen's right edge and slides whole on hover, until its right end meets the edge (a few units further). The image is never stretched.
- The slide takes about 1.4 s, fast at first and ever slower (`Easing.OutExpo`).
- The open beatmap set stands apart: every other panel rests 80 units further right.
- One skin image drawn by two layers (screen and footer) must be drawn by only one of them in any band.

## Approved: interface background (Nathan, 2026-12-13)

- Pop-ups, menus and panels show the menu's background by default, in sync with its rotation, never a background of their own.
- A picture (beatmap or skin) is darkened more than a Ritsu style, and a setting lets the player fix a Ritsu style instead.

## Approved: results blocks (Nathan, 2026-12-14)

Use for any block of an arranged screen (`RitsuArrangedResults`, `RitsuResultsBlocks`).

- A screen is cut into blocks named by what the player reads (rank, score, mods), not by their code. Each block offers every version that draws it: lazer, stable, g0v0.
- A version is the original screen's own drawing, not a lookalike: build the screen's pieces and keep one block's.
- A set without a saved layout keeps the unchanged screen.
- A screen's buttons act on the blocks: details open over the rank and Escape closes them; a block the player has placed is never moved by a button.

## Approved: settings (Nathan, 2026-12-15)

Use for any setting added or moved. Reference: `client/osu.Game/Overlays/SettingsOverlay.cs` and the sections it lists.

- **Four levels of headings.** Category (**Appearance**), part (**Skin**), sub-part (**Current skin**, small capitals, `SettingsSubPart`), then the settings. Leave clear room above each part so where one ends is plain.
- **Sidebar.** Categories are grouped by what the player is after (**You**, **Game**, **Look & sound**, **System**), and the current one lists its parts.
- **A setting that needs another one is hidden until it applies** (`SettingsItemV2.ShowOnlyWith`); a search still finds it and names what to turn on.
- **Weight by importance.** A screen of its own gets a card (`SettingsWorkshopCard`, content centred), not a button. Short related actions share a row (`SettingsButtonRow`). A deletion takes a full line of its own.
- **Mass deletions live in a Danger zone** at the end of their category (`DangerZoneSubsection`), never among everyday actions.
- **Files and folders are picked in the system's window** (`RitsuNativeFileDialog`), with the in-game browser only as a fallback.
- **What a stream must not show is blurred until clicked**, with a button to copy it unseen; blur other letters, not the value itself.
- **No option for what follows from another choice.** The stable list moves like stable because the interface is stable.
