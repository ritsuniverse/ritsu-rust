# Changelog

Notable changes to the Rust client of Ritsu. Dates use the ISO calendar. What comes next is in the [roadmap](ROADMAP.md).

Versions before 0.5.0 were not published. They follow the steps of the new interface.

## Unreleased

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
