# Changelog

Notable changes to the Rust client of Ritsu. Dates use the ISO calendar. What comes next is in the [roadmap](ROADMAP.md).

Versions before 0.5.0 were not published. They follow the steps of the new interface.

## [Unreleased]

## [0.5.3] - 2026-12-31

### Added

- **Ctrl+Up** and **Ctrl+Down** change speed by 0.05× in Song Select and the Mods panel. The shortcuts switch between HT and DT, keep an existing DC or NC preference and remove the speed mod at 1×. Both shortcuts can be rebound.
- **Add from Song Select** puts the selected difficulty or the missing difficulties of its set into a manual collection or folder.
- **Skin Workshop** plays hit sounds in **This beatmap** using the current draft. Comparison plays them once.
- Choose **Ritsu Glide** or **Stable Flash** for leaderboard overtakes.
- Hover over a mod, difficulty stat or star rating in Song Select for details. The speed multiplier on a score now appears in the mod tooltip.
- For contributors: the Windows live launcher reloads menu assets and supported Rust values and functions in place. Other changes offer a restart through the notification bell. Build errors leave the game running.

### Changed

- **Universal offset** follows osu!stable and lazer. Lower it for late hits and raise it for early hits. Existing Rust profiles show the opposite sign to preserve timing at 1×. Speed mods keep the adjustment in real milliseconds. Beatmap delays are unchanged.
- Song Select remembers sorting and grouping per profile, including score order. **Last played** includes failed and abandoned attempts, excluding previews and replays.
- Star ratings prioritise the selected difficulty, the open set and visible rows. Scrolling prepares nearby sets and changing speed reuses recent calculations.
- Song previews follow each difficulty’s audio file and preview time. Changing speed keeps the current position and pause state.
- **Appearance** puts previous and next controls above a full-width skin picker. Import and removal have their own section. The inline rename field is gone.
- Skins can hold up to 512 MiB of decoded sprites and sound files. Individual file and archive limits still apply.
- **Results** puts Help at the top and Retry on the far right. The launch screen can start fading after 950 ms when ready.
- Break countdowns clear at least 1.5 seconds before the next approach circle. Low health highlights the sides of the screen.
- Legacy followpoints follow circle size and ease into place. Animated skins use their configured frame rate or one cycle per second by default.
- New profiles start with **Like osu!** and hit lighting enabled. **Short fade** is the new name for Classic. Existing profiles keep their settings.
- The playfield sits 8 osu! units lower, including in previews and when aiming.
- The built-in skin starts with green, blue, red and yellow. It uses bolder numbers and shows GREAT, OK, MEH and MISS.

### Fixed

- **Spinners** follow the speed of the play. Double Time required too much turning and Half Time too little. Replays with these combinations may give a different score.
- **Classic** counts a press between 400 ms early and the start of the hit window as a miss. Replays containing these presses may give a different result.
- Slider ends and repeats use the skin’s hit circle when it has no end circle. Hit lighting appears behind the notes.
- Slider ticks appear individually and keep their skin colours. Reverse arrows fade in after snaking. With Hidden, each tick fades on its own and arrows disappear at the turn.
- **HT** and **DT** preserve music pitch in previews and gameplay. **NC** and **DC** keep their characteristic pitch at custom speeds.
- **Mouse and tablet** no longer get stuck in the middle of the screen when the cursor is confined on Windows.
- Song Select keeps the scroll bar clear of the logo and footer. Group counts stay inside the list and clicking an open group collapses it.
- Notification history shows long messages in full. Replay analysis links and cause filters respond independently.
- **Downloads** retry temporary errors and can follow Torii redirects to Sayobot and Nekoha.
- For contributors: the Windows live launcher keeps the lazer reader available after reloads.

## [0.5.2] - 2026-12-28

### Added

- **Linux x64**, as an AppImage. It is new and was only started in a virtual machine: tell us what does not work. On X11, it needs the system library `libxkbcommon-x11`. The pen area and the choice of Shift, Ctrl and Alt alone as keys are only on Windows.
- **Import from another client**, in Settings > Library: the settings or the collections of osu!lazer, Torii, Ritsu C# or osu!stable. These clients are only read. The account, the language, the tablet area and the mouse sensitivity are left out. The import can be undone while its window is open, and collections taken twice are not doubled.
- **Every key can be a shortcut** on Windows: Shift, Ctrl and Alt (left and right apart), Caps Lock, Menu, Print Screen, Pause and the key beside the left Shift.
- **The first launch** can take the settings and the collections of another client, after the step for the beatmaps. It asks before going on when no folder is linked.
- **Errors no longer close the game** when they happen while a screen is drawn. Ritsu goes back to the main menu and says so in a notification. The details are written to `crash.txt` in the folder of the profile. Nothing is sent.

### Fixed

- **Song Select** no longer sorts the list again, nor works out all the stars and pp again, when you click a beatmap or scroll in a linked osu!lazer library.
- **Downloads** no longer look stuck the first time. Torii can take up to half a minute to prepare a beatmap: after two seconds, Hinai is asked too and the first good answer is kept. Cancelling is immediate, and the beatmap can be asked again at once.
- **osu!catch** leaves out beatmaps whose sliders or spinners last for hours. A single one could take more than 5 GB of memory and close the game when the mode was opened.
- **Key configuration** slides over the settings. Both pages used to show through each other.
- **Skins** can be changed during a play with Ctrl+E, Ctrl+R and Ctrl+T too, and a skin chosen in the settings over a pause keeps the background and brings its sounds.

## [0.5.1] - 2026-12-28

### Added

- **Several beatmap folders.** Add osu!lazer, Torii, osu!stable or plain beatmap folders in **Settings → Library** or in the setup wizard. Ritsu only reads them. A difficulty found in several folders is listed once, from the first of them.
- **Interface animations.** Screens, windows, menus and lists now move when they appear. **Normal** follows the movements of osu!lazer, **Light** only fades, **Lively** goes further with bounces and **None** keeps everything still. Choose one in **Settings → Appearance** or in the setup wizard. This replaces Reduce animations.
- **View on osu!** in the right-click menu of a difficulty opens its page in your browser. **Look for similar · BoBERT** is back in the same menu.
- **Change skins from the keyboard**, even during a play: Ctrl+Shift+E for the previous one, Ctrl+Shift+R for a random one, Ctrl+Shift+T for the next one, as in osu!lazer. The keys can be changed in Settings. During a play, this works in osu! only.
- **Profile pictures** show in the scores of Song Select and in the leaderboard during a play. Your own row there shows your score instead of "You", and folds like the others.
- **Circles** shake when you press too early, flash with the beat in kiai sections and stay slightly grey until they can be hit, as in osu!lazer.

### Changed

- **Simulating a score** now uses the results screen itself. Click a number, the pp or the mods to change them, and right-click to reset. The other numbers follow, so the play is always possible. Typed pp give the nearest play that exists. From a score, it starts with the numbers of that score. The total score is an estimate.
- **Simulate** moved to the header of the beatmap in Song Select.
- **The two workshops** show their icons in Settings, the same as in the top bar.
- **A click on a score** opens its results screen. Right-click it for the compact preview. Scores without a replay still open the preview.
- **The key overlay** now shows by default for new settings, and always in replays. If you already use Ritsu, turn on **Always show the keys** in Settings, Screens.
- **Circle when hit** replaces Hit animations in Settings, Modes, osu!. **Classic**, the default, is the short 60 ms fade of osu!lazer without its animation. **Burst** makes the circle grow and fade. **Instant** removes it at once, as before. Judgements always show.
- **Sliders** fade out when they end. Their heads, ends, ticks, reverse arrows and follow circles also react to hits and misses.

### Fixed

- **Key counters** count every press, even two between frames, in all four modes. Counters drawn by a skin now show the count, with its digits and its text colour. Their background lines up with the keys.
- **Slider heads** stay visible until they are hit or missed. The approach circle goes away as soon as you hit the head early.
- **Results and pause** play their opening animations, which were never shown. Replays opened from a score also get their analysis and their pp.
- **Judgement images** of skins follow the circle size and keep their full duration. Skins can use their own hit lighting image.

### Known limitations

- The skins of a beatmap folder added from osu!lazer are not listed.
- Only osu! has the simulation on the results screen. The other modes keep their command.

## [0.5.0] - 2026-12-28

### Added

- **Ritsu for Windows x64** is available as an installer and a portable ZIP. Use the installer for automatic update checks. Windows may show an unknown publisher warning.
- **Play locally** in osu!, osu!taiko, osu!catch and osu!mania. Keep separate profiles, scores and replays. Ritsu does not import your existing scores.
- **Song Select** supports local imports and linked osu!lazer and osu!stable libraries. Organize beatmaps in collections or queue them for later.
- **Updates** use a signed catalogue on the dedicated updates branch. Notifications appear in the notification bell once the download is verified. Choose **Restart and install** from the main menu when ready. If you used a test build, run the new installer once to switch to the release signing key.
- For contributors: PowerShell scripts build packages, verify signed update feeds and preview release notes locally.

### Known limitations

- The portable ZIP requires manual updates. End-to-end upgrades between public versions and replay compatibility with other clients have not been verified.
- Some beatmap skin features, storyboards and videos are incomplete. Advanced filters can still load all difficulty summaries in large libraries.

## [0.4.10] - 2026-12-28 (local test)

### Added

- **Windows x64 installer** with optional update checks in General. Installed builds look for a signed update feed on GitHub and ask before restarting. This local build trusts a test key. The public installer will need to be installed separately.

### Changed

- **Windows** launches the release client without opening a console window.
- **Ritsu’s app icon** now appears on the game window and Windows executable, including the DirectX 11 taskbar icon.
- **Gameplay** prepares slider graphics ahead of time. The frame rate menu offers 60, 144, 240, 1,000, 2,000 and unlimited FPS. The slider still accepts custom limits.

- **Notifications** show one progress card for the ten-million-difficulty trial and for profile PP recalculation. Each card updates at most once per second and shows the result immediately.
- **Large linked libraries** load faster with parallel metadata parsing, fewer Windows path operations and overlapping cache writes. A local RDC catalogue indexes text and loads linked audio and sample metadata on demand. The first import takes longer and uses extra disk space. Song Select pages title, artist and mapper order in large linked libraries, and looks up text matches and saved references across pages. Advanced filters and other orders can still load all summaries. [Stress checks](docs/status.md).
- **Song Select testing** on Windows includes an isolated ten-million-difficulty browsing trial. Its Maintenance section can reset the test catalogue and restart the trial. A separate first-run trial builds the simulated library when the player chooses Link in the setup wizard. Both trials require prepared local fixture input.
- **Startup** is faster with DX11 when the Windows SDK shader compiler is available at build time. Song Select can now load up to three visible thumbnails in parallel. [Local timings](docs/status.md).
- **Song Select** scrolls more smoothly while star ratings arrive and spends less time sorting large search results. In a local DX11 test with 42,400 simulated difficulties on an RTX 3060 Laptop, the slowest scrolling frame across two passes went from 41.8 to 8.5 ms. See [test conditions](docs/status.md).

## [0.4.9] - 2026-12-27

### Added

- **Larger small texts** and **Brighter grey texts** in **Settings → Appearance → Reading**, for every screen.
- Nine more languages: German, Spanish, Italian, Dutch, Polish, Russian, Japanese, Korean and Simplified Chinese. They were written for Ritsu and no native speaker has read them yet. The search of the settings still knows its extra words only in English and French.
- **Skill card**, a command of the search (**Ctrl+K**): your level in aim, speed, accuracy and reading, estimated on this PC from your best plays.
- **Achievements** on the Profile page: every goal, how far you are and what you have done, instead of the closest ones only.
- **Sort, Group and Collection** open a menu with a right click, to choose their order.
- A window for the details of a score, in the look of the other screens.
- A notification for the requests of your Twitch chat, which opens the queue, and their number on the button of the queue. It can be turned off in **Settings → Twitch**.
- **Parallax in game**, off by default: the background moves slightly against the cursor.
- The **main menu** has **Edit** and its page in the Interface Workshop: its buttons, last play, queue, song and tip can be moved, resized or hidden.
- Many more country flags, 161 in all.
- A new first launch: your language and how you read, your beatmaps, the look of the game, your skins, then the keys to play. Everything can be done with the keyboard, and **Skip** keeps what you already chose. It can be started again from the settings.
- `--first-run` on the command line starts the game like the very first time, in a temporary folder that goes away on exit. Your profiles and settings are not touched.

### Changed

- The last screens that were only in English are now in French too: the Song Select of Stable, the replay controls, the details of a score, the results and options of the other modes, sessions, and most messages.
- The buttons of the stacked main menu are shorter.
- The search history of Song Select has the look of the other panels.
- The performance display has the look of the rest of the game, and is translated.
- In the top bar, downloads are on the left of the song, and a line separates the two workshops from the rest.
- Every mod badge has the same size, with one mod or several, and is sharp.
- Profiles are managed on the Profile page only. They are no longer in the settings.
- One word for one thing in French: ratés, mappeur, atelier, file de lecture.
- With **Reduce animations**, the circle to resume a play no longer pulses.

### Removed

- **Interface size**, which no longer changed anything in the new screens. Larger small texts takes its place.

## [0.4.8] - 2026-12-27

### Added

- **Ritsu**, **Lazer** and **Stable** now change the whole game, from the choice of a beatmap to the results, over the same scores, mods and settings. Choose one in **Settings → Appearance**, the Interface Workshop or the first launch.
- **Stable results** use the images of your skin where osu!stable puts them: the panel, the judgements, the digits, the graph and the grade. Geki and katu come from the replay, the graph follows your health and a click on it watches the play from there. What a skin does not have is drawn at the same place.
- **Lazer results** put the play on one card, with the scores just above and below around it.
- Two more ways to show the beatmap while it loads: under the logo, as Lazer does, or in the bottom left corner over the background, as Stable does.
- **Results layout** and **Beatmap while it loads** in Settings, so that any look can use the results or the loading of another one.

### Changed

- The Song Select of Stable lists every score of the beatmap, with its grade, accuracy and mods. Whose scores, their order and the mods filter are the choices of the other looks.
- Mods open the same screen in Stable as everywhere else. The old window is gone.

## [0.4.7] - 2026-12-27

### Added

- **Skin Workshop**, rebuilt. Pick circles, sliders, spinners, the cursor, sounds or elements, see the element large and alone, and change its colours, sizes, trail and images. Colours can be gradients, still, turning with the beat or at a constant speed. Changes show at once in a scene made for what you are changing, in a mix of everything, or in your beatmap.
- Compare your version with the skin side by side, or look at the skin alone. Save your changes, keep named versions of them, or save them as a new skin. The files of your skins never change.
- The library of the workshop shows the same element in all your skins. Take one with a click, everything of a category with a right click. Drop images and sounds on the window to use them.
- **Gameplay** in the Skin Workshop: move, resize, turn, colour, group or hide the score, the combo, the leaderboard and the other counters, and choose which ones show. Each skin keeps its own arrangement. A skin you never arranged follows the one you already had.
- Both workshops open from the top bar, which stays above them. The Skin Workshop plays the beatmap of the song you choose there, together with the music: pausing or moving one does the same to the other.
- **Interface Workshop**: every other screen in one place, its parts on the left, their position, size, opacity and colour on the right, with alignment, groups, undo and a test of the result.
- **Edit** moves the parts of a screen where they are. A right click on a part offers it too.
- Layouts for the gameplay HUD, with more counters to choose from: unstable rate, hit error, judgements, key counter, PP at several accuracies and others.
- Guides for both workshops and for Edit.

### Changed

- The beatmap editor and the Mapperatorinator page have the new look, in English and French. A slider now moves with its whole path, and the draft asks before it closes with changes.
- The parts of the gameplay HUD are moved in the Skin Workshop, or with **Edit** during a pause. What was moved in a skin before still applies, and can be cleared in its Elements category.
- The Skin Workshop opens without a selected beatmap, and in about 20 ms instead of 3.4 s with a large skin (WhiteCat 2.1, measured once on one PC). The first visit of a skin still reads it whole, without holding the screen.

### Fixed

- The scene behind a guide or a panel no longer plays too fast.

## [0.4.6] - 2026-12-26

### Added

- **Profile** (**Ctrl+P**) is one page: your flag and picture, a banner, the PP graph, an estimated global rank, your grades, your best and recent plays, Mod Mastery, your history, what made your PP move and the closest goals. Choose between four layouts, a profile header or the PP first, and which sections to show and in which order.
- **Profiles with rules.** A profile can allow, block or select mods. An SD or PF profile ends at the first miss, or at the first play that is not an SS, and moves to your archives. A speedrun profile has a PP or rank goal and a timer.
- **Ranking** compares the profiles of this PC: best plays, beatmaps, and two profiles side by side.
- Each profile can have its own colour.
- When your last ten plays are regularly early or late, a notification offers the audio offset that corrects it. A finished download says which collection it went to.
- The guide of the Profile page.

### Changed

- The old Profile, Statistics, Scores and PP, Ranked and Speedrun windows are replaced by this page.
- The SS badge is magenta and SSS and X have their own colours, on every screen.
- A new profile starts with your settings, keys, skin, mod presets and library. Its scores and collections are its own.
- Switching between profiles that use the same osu!lazer folder no longer reads it again.
- The music follows you to another profile: it goes on, or stays paused if you paused it.
- Archiving a profile keeps its scores in your folder. The first profile cannot be archived.

## [0.4.5] - 2026-12-26

### Added

- **Library** (**L**) shows your installed beatmaps and your collections in one place, as a comfortable list, a compact list or cards. Collections hold folders and subfolders. Drag a beatmap onto a collection, a folder or the queue, select several with **Ctrl** or **Shift**, and undo with **Ctrl+Z**.
- **Smart collections** fill themselves from conditions that you combine: mods, accuracy, misses, grade, PP earned, last played, star rating, status, title and more. For example Hard Rock, at least 97 % and at most 4 misses, on the same play. Conditions are buttons in blocks: everything in a block has to be met, and one block is enough. The list follows each change and shows the play that matches.
- The search of Song Select and Library understands `mod`, `acc`, `misses`, `grade`, `combo`, `playpp` and `plays`, and `|` between two searches when one is enough.
- **Get beatmaps** (**Ctrl+B**) searches Torii and hinai without an account, plays extracts, and can put downloads straight into a collection.
- **Guides** for each finished screen, on the first visit, with **F7** or with the **?** button. They can be turned off.

### Changed

- The buttons at the bottom have the same size and place in Song Select, Library, loading and results.
- Limiting the frame rate moved from **F7** to **Ctrl+F7**. A shortcut you had changed is kept.
- Once this version changes a collection, older builds of the Rust client can no longer read your collections.

## [0.4.4] - 2026-12-25

### Added

- New loading screen, HUD, pause, failure and results, with an analysis of your mistakes that opens the replay at the right moment.
- The leaderboard during play is compact, full or hidden. **Tab** hides it or brings it back.

## [0.4.3] - 2026-12-25

### Added

- New **Song Select** with slanted or square panels, the difficulty curve, PP at several accuracies, where your PP come from and where your plays stop. **Advanced** adds PP, converted beatmaps and key filters.
- New **mods** screen for the four modes, and a **play queue** that shows the mods of each beatmap and can be saved. Twitch requests are turned on and off from the queue.
- New **Settings** with a search, a live preview of the screen being changed, and numbers that can be typed.

### Changed

- The parts on the right of the top bar can be reordered.

## [0.4.2] - 2026-12-25

### Added

- New main menu and top bar, with **Ctrl+K** to reach any beatmap, screen, setting or command from the keyboard.
- Skins of a linked osu!lazer folder.
- English and French.
- Interface sounds, and sharper text and icons.

## [0.4.1] - 2026-12-24

### Added

- For contributors: the shared components of the new interface, in the framework.

## [0.3.16] - 2026-12-24

First complete local prototype: the four modes, scores, replays, local profiles and PP, collections, catalogues, the workshops and the standard editor. The details are in [docs/status.md](docs/status.md).
