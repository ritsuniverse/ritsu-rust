# Ritsu Rust roadmap

Where the Rust client stands and what comes next. What each version brought is in the [changelog](CHANGELOG.md). Checks and known limits are in [docs/status.md](docs/status.md).

**0.5.1**, built on the first feedback of players, came out for Windows x64. **0.5.2** is out for Windows x64 and, for the first time, Linux x64.

This is a separate client from the C# one, with its own versions and its own repository. Ideas that began there are listed here in the form they should take in this client.

## Principles

- Local play, editing and the library work offline. No authentication, score submission or telemetry.
- A linked osu!lazer or osu!stable folder is only read. Nothing is migrated or deleted without being asked.
- Ritsu profiles start from scratch and have stable internal IDs.
- Compatibility with another client is only announced once it has been checked in game.

## Shipped foundations

- **Four game modes.** osu!, osu!taiko, osu!catch and osu!mania, with scores, replays and local profiles for each.
- **Library.** Local folders, linked osu!lazer and osu!stable folders, several at once with duplicates listed once, file imports, nested collections with mods saved per difficulty, and smart collections filled by blocks of conditions on your plays and beatmaps.
- **Beatmap catalogues.** Searches, extracts and downloads from Torii and hinai, without an account.
- **The 0.5.0 interface.** Main menu, top bar, Ctrl+K search, Song Select in slanted or square panels, mods, play queue, settings, loading, HUD, pause, results, analysis, Library, Get beatmaps and Profile. Eleven languages, nine of them not yet read by a native speaker.
- **Guides.** One for each finished screen, on the first visit or with F7.
- **Local profiles.** One page for the numbers, the plays, Mod Mastery and the ranking between profiles, with mod rules, SD, PF and speedrun profiles.
- **Import from another client.** Settings and collections of osu!lazer, Torii, Ritsu C# and osu!stable, on request and undoable, in the settings and in the first launch.
- **Local PP.** Per profile, with the calculator version kept with each score.
- **Modosu mods and variants**, mod presets, sessions, and target BPM.
- **Anonymous Twitch requests**, off by default.
- **Skin Workshop, Interface Workshop and standard editor**, in the new look, and Ritsu, Lazer and Stable as three looks over the same game.

## Preparation history

| Version | Step | State |
| --- | --- | --- |
| 0.4.5 | Library, collections, catalogue and their guides | Approved by Nathan on 2026-12-26, with the blocks of conditions |
| 0.4.6 | Profile, Ranking and notifications, with the PP graph, the estimated rank and the Profile guide | Approved by Nathan on 2026-12-26 |
| 0.4.7 | Skin Workshop, Interface Workshop, editor, HUD layouts, and Edit with its guide | Approved by Nathan on 2026-12-27 |
| 0.4.8 | Ritsu, Lazer and Stable as three looks over the same game | Approved by Nathan on 2026-12-27 |
| 0.4.9 | Accessibility, eleven languages, a new first launch, the feedback of Nathan on every screen | Approved by Nathan on 2026-12-27 |
| 0.4.10 | Optimisation of the framework, gameplay and Song Select, including frame rate, input latency, memory and stability on modest hardware | Local testing. Startup tested with up to 424,000 simulated difficulties on one laptop. RDC media paging and indexed search in progress. Standard linked Song Select pages static orders and text search. DX11 tested with 10 million simulated difficulties. Dynamic orders and advanced filters can still require the full projection |
| 0.5.0 | Windows x64 installer and portable ZIP | Published |
| 0.5.1 | First feedback of players: key overlay, circles and sliders closer to osu!lazer, results on a click, simulation on the results screen, several beatmap folders, interface animations in four levels, profile pictures in the scores | Published |
| 0.5.2 | Import from another client, every key as a shortcut, errors that no longer close the game, faster downloads, first Linux x64 package | Published |
| 0.5.3 | Song Select, speed and pitch, universal offset, skins, slider and input fixes, ARM64 packaging | In preparation |

Remaining work and acceptance checks:

- Compare the slider ticks and reverse arrows with osu!lazer again with Hidden and Double Time.
- A new look for the leaderboard during play. Its three modes and **Tab** already work.
- Beatmap skins, storyboards and videos, looping slider sounds and the skin options that are still missing.
- The options listed under **Still to come** in Settings, either finished or removed.
- A complete play in each mode, profiles after a restart, and replays exchanged with other clients, following [the local acceptance list](docs/audit-mvp-316.md).

### Distribution

The [release workflow](artifacts/README.md) targets Windows x64 and Linux x64. The updates branch serves signed catalogues and versioned packages. GitHub Releases contains the player downloads. This release has no Authenticode signature. Verify a public feed upgrade and recovery after interruption once a stable release is public. Other operating systems and architectures need separate validation.

## After 0.5.0

- **Song Select and gameplay.** Profile ordering, recent attempts, collapsible groups and two leaderboard animations are implemented. Verify the counter at different UI scales and compare loading times on a large library with shared and distinct tracks.

- **Library.** Manual collections can import the Song Select difficulty or its set. Check the flow with linked sets and nested folders.
- **Universal audio offset.** Positive values advance gameplay in real milliseconds. Check calibration with physical devices at different speeds. Local beatmap delays keep their existing sign.
- **Song Select latency.** A repeatable headless benchmark measures speed changes, catalogue jumps and rapid wheel and speed inputs against a linked snapshot. Compare with presented frames and audio during a live session.
- **Legacy followpoints.** Circle scaling, motion easing and automatic frame rates follow the C# implementation. Compare animated skins in play, including high AR and slider exits.
- **Standard difficulty scheduling.** The active configuration of the open set and visible rows has priority. Wheel input warms nearby sets. Workers persist across page changes. Check return visits with a fully populated rating cache.
- **Results actions.** Retry is separated from the other actions and Help sits alongside the top controls. Check the placement with custom layouts.
- **Song Select tooltips.** Active mods, score rates and difficulty metrics are available on hover. Check the readability of long settings lists on small screens.
- **Song Select speed controls.** Both layouts and the Mods panel support configurable 0.05× steps. Preview and gameplay preserve pitch for HT and DT and use the fixed NC and DC pitch ratios. Listen for artifacts on dense music and check transitions between difficulties on a multi-song set.
- **Development previews.** Live Rust edits cover main menu effects, Song Select row positioning and gameplay parallax. The Windows launcher can update supported literals and replace standalone scalar calculations across five crates in place. Other changes offer a restart through the notification bell. Extend live changes to more Rust expressions while keeping the window, audio and current play intact.

In no fixed order.

### Replay analysis and practice

- **Practise from a passage.** Loop a bookmarked passage with a lead-in and a playback rate that rises after clean repetitions. Its results go to a separate history.
- **Compare attempts.** Two attempts on the same difficulty, passage by passage: accuracy, consistency and combo breaks.
- **Analysis in every mode**, for example errors per column in osu!mania.
- **Small improvements.** Different sounds for K1 and K2, a count-in on resume, and the misses left for Miss Challenge in the HUD.

### Mods

- **osu!mania and osu!taiko.** Seeded note shuffle with jack limits and preserved chords, taps turned into short holds, and taiko colours that follow the rhythm.
- **Directional Flicks**.
- Review each variant on real beatmaps.

### Skin Workshop

- **Large skins.** The assembled skin budget is 512 MiB. Check peak memory while switching between large skins and comparing drafts. Appearance groups stepping and search in one card.

- **Beatmap preview.** The current draft plays hit sounds during beatmap playback. Check audio sync on real devices, including slow motion and linked maps.

- **Skin creation.** Start from nothing, then skins described by layers and exported as Legacy.
- **Colours.** Gradients that move along a slider or its border, and gradients written into the images of an exported skin.
- **Added elements.** Icons and effects over a skin, and elements split into smaller parts that move on their own.

### Interface and editor

- **Full visual editor.** Compose menus, Song Select, results and gameplay from components, layers and animations. Needs its own specification first.
- **Editor for the other modes**, with timing tools, media and storyboards.

### Library and data

- Beatmap updates checked against both catalogues.
- Backup and restore of a whole profile, and of deleted beatmaps.

### Community

- **Coaching packs.** A local file with passages, notes, speeds and targets. It lists the beatmaps that are missing.
- **LAN tournaments.** Organiser workflow, workstations, synchronised start, incidents and results. Design before development.
- **Private server.** Accounts and leaderboards beside the local profiles, always optional. Eligibility for official leaderboards is a separate matter.

### Measures and platforms

- **Performance.** Frame times, latency, memory and search delay on the same beatmaps and skins from one version to the next. Compare two recordings and mark the spikes.
- **tosu.** A Ritsu adaptation for stream counters, with its own protocol and checks.
- **Linux.** Try the AppImage on real computers: sound, input, several desktops, updates. Then ARM64.
- **macOS.** Needs a Mac, or a hosted one, to build, sign and try.

## Reference

The C# client has [its own roadmap](https://github.com/ritsuniverse/ritsu/blob/e38ee37b38b45aadd377b3f3dcade9ceedd066ae/ROADMAP.md), with the Torii, osu!lazer and framework revisions it follows. Retain the credits and licences of the original projects.
