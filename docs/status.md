# Portage Rust · suivi

> Auteur : codex · 2026-12-20

## 0.5.3 · Release checks

- Universal offset now advances gameplay for positive values. Stable and lazer settings imports use their original sign. Old Rust settings retain their stored delay and display the inverse sign.
- Check music pitch, hit timing, skin comparison and input latency on physical devices. Song Select latency tests measure CPU work before presentation.
- Validate installers, the update path and restart separately on each target. Cross-compilation alone does not establish ARM64 device support.

### Gameplay comparison

Same map and same inputs in osu!lazer 2026.1223.1 and in Ritsu, with [tools/hit-check](../tools/hit-check/README.md). Not published.

- **Slider breaks.** 179 sliders (793 judgements): distance to the ball, releases around the ticks and the end, late, early and missed heads, both keys, fast repeats and 110 random ways. Without a mod, 4 judgements differ, all when a key changes within 1 ms of a tick. With Classic, the same 4 differ now that a press far too early is a miss. Other mods were not compared with these sliders.
- **Whole beatmaps.** Four real difficulties (1,532 judgements), with the same imperfect inputs, without a mod, with DT and with HD + DT. Every judgement is the same. Without a mod, the score, the combo and the health are the same to the last digit. DT differed by the bonus and the health of the spinners, now corrected.
- **HD and DT on screen.** Circles, approach circles and the body of the sliders are the same. The comparison found timing differences for ticks and reverse arrows.
- **Hits with a skin.** The circle and the judgements are the same but for the smoothing of the edges and the random angle of a miss.
- **Rendering changes, compared again without a mod.** With a skin, the circles and the lighting are the same as in osu!lazer but for the smoothing of the edges. Without a skin, the letters, the numbers, the reverse arrow and the place of the bubbles still differ a little. Slider ends and repeats can reuse the skin’s hit circle. Lighting sits below the notes. Argon has new judgement text, scattered bubbles, circle shading and combo order. The shared playfield moved down 8 units. New profiles use Like osu! and lighting. Missing fields in saved settings retain Short fade and no lighting.
- **Slider timing.** Ticks use the current span’s sampled path to estimate their times. Overlapping segments can give ambiguous positions. Later spans use a 200 ms offset. Hidden fades each tick separately and removes the arrow at the turn. Ticks and arrows have not been compared again with HD and DT.
- **Downloads.** Torii answered with a redirect to a site of someone else, or with errors 500 and 503. The retry was checked with invented answers: on that evening Torii kept failing on the beatmaps that were tried.
- osu!stable, the cursor and the spinners were not compared.
- **Leaving the loading screen at once.** Reported by Nathan: slider artefacts. Not reproduced with his skin and Direct3D 11 (`--self-test-skip`): five beatmaps whose notes come at once, and three with a long intro skipped too, played by a machine. A key pressed early is kept, and the play only starts once the skin, the background and the first slider textures are ready.
- **Cursor kept in the window.** Seen on Nathan's computer with 0.5.2: winit holds a pointer that is both confined and hidden on one pixel, in the middle of the window. Ritsu now sets the area itself on Windows (`framework/src/confine.rs`). `cargo run -p ritsu-framework --example confine` checks it in a real window: whole window kept, then let go, with Direct3D 11, Direct3D 12 and Vulkan. A debug build with the default renderer needs `WGPU_VALIDATION=0` on this computer, or it stops on "Parent device is lost". Not played with a tablet yet, and Linux still goes through winit.

## 0.5.2 · Import, keys, errors and Linux

Built on `claude/0.5.1-ressenti`. Nathan tried it and approved it on 2026-12-28.

- **Import from another client.** `Ritsu.Lazer.exe --settings` and `--collections` read the realm without writing to it. The rest comes from `game.ini`, `torii.ini`, `ritsu.ini`, `framework.ini` or `osu!.<user>.cfg`. Only known settings are read, never the account. The audio offset of osu!lazer is taken with the other sign, because the two clients count it in opposite directions. That of osu!stable is left out, as its direction is not confirmed. Tried on four real clients of one computer, in throwaway profiles. The osu!lazer skin only follows when its folder is linked.
- **First launch.** The same import is a step of the setup, after the beatmaps so that the collections find them. What is imported goes over the choices of the setup, and the rest of them stays. Leaving the beatmaps with no folder linked asks first, once.
- **Keys.** Windows sends Shift, Ctrl, Alt, Caps Lock, Menu, Print Screen, Pause and the key beside the left Shift to the interface under the unused names F25 to F35. Checked with tests, not yet with a real keyboard. The key a keyboard handles by itself, such as Fn, cannot be seen.
- **Downloads.** On twelve uncommon beatmaps, Torii took up to 26 seconds to start sending, or answered with an error. Hinai is asked after two seconds.
- **Errors in a frame** are caught, with a file of at most 512 KB. An error of the graphics driver, a lack of memory or an endless loop is not caught.
- **A crash when changing the mode** in the profile was reported by a player. It was not reproduced, with random clicks and mode changes on the demo library, two linked libraries and libraries without a readable beatmap. The memory taken by osu!catch is the only cause found that could end the game, and nothing shows that it is the one of this player.
- **Skins** still cannot be changed during the plays of osu!taiko, osu!catch and osu!mania.

### 0.5.2 packages for Windows x64 and Linux x64

Both packages and their signed catalogues were built locally. The Windows client of the ZIP went through the automatic run from the menu to the results. The installer has no Authenticode signature and was not run. The update from an installed 0.5.1 was not tried.

The tests of every crate pass on Linux (Ubuntu 24.04 under WSL). The AppImage starts there on Wayland, with software Vulkan. The automatic run was cut twice from outside by Nathan, and a third one went on through a play until its time limit. On X11 the client needs `libxkbcommon-x11`, which that system lacks, so X11 was not checked. Sound, input, a real graphics card and updates were not checked on Linux.

## 0.5.1 · First player feedback

Built on `claude/0.5.1-ressenti`. Checked with the automatic tests and captures at 1920 × 1080. Nathan tried it and approved it on 2026-12-28.

- **Circles and sliders** follow the timings read in the osu!lazer sources. Argon tick and reverse arrow artwork remains approximate. The note lock that ignores stacked circles is not reproduced for the shake.
- **Simulation** is the results screen of the chosen look, where the numbers are typed over. There are no separate controls. A typed value stays and the others make room for it: a combo always agrees with the misses that cut it. Typed pp are searched with the same calculator, first with hits at 100 and 50 alone, then with all the errors. The screen shows the pp of the play that was found, which can differ slightly from what was typed. The PP come from the same calculator as the scores. The total score is estimated: the combo outside the best run is shared equally between the misses. Only osu! has this screen. The other modes keep their command.
- **Several folders.** The list is in `sources.json` in each profile. Difficulties are compared by the SHA-256 of their file. Each extra folder is read whole in the background, even above 4,096 difficulties, and again at each start. A folder added from osu!lazer does not list its skins. Tested with invented folders, and with the linked library read a second time.
- **Profile pictures** come from the local profiles. A profile without a picture shows its letter.
- **Animations** have four levels. Normal uses distances, durations and easings read in the osu!lazer sources for Song Select, its footer, the overlays, the mods, the windows, the settings and the results. Light only fades, in 0.12 s at most. Lively goes further, with bounces. The distances are converted to the units of Ritsu and nothing was compared side by side with osu!lazer in motion. Animations stop during a play and in the workshops. The opening of the results and the pause existed in the code but never played: the animation started at its end.
- **Skin keys.** Ctrl+Shift+E, R and T change the skin in osu! plays, replays and menus. A thread reads the images and the sounds, then both are replaced at once. They cycle through the skins of the list, not Argon. Not available in the plays of the other modes and in the workshops. The key overlay of three linked skins was checked with captures.
- **Links.** The osu! page needs the online ID written in the file of the difficulty.

### 0.5.1 packages for Windows x64

The installer, the portable ZIP, the full package and the signed catalogue were built locally. The ZIP and the full package contain the same client. The client of the ZIP went through the automatic run from the menu to the results in a temporary profile. The signed update tests passed with this package. The installer has no Authenticode signature and was not run. The update from an installed 0.5.0 was not tried.

## 0.5.0 · Rebuilt Windows downloads

The replacement build reads a signed channel document and a versioned package from the independent updates branch. Local verification checked the exported signature and confirmed that the portable and full packages contain the same executable with the expected branch URL and release key. Only the installer and portable ZIP are attached to the GitHub release. The original build used GitHub release attachments for updates. Anyone who installed that withdrawn build must install the replacement manually once.

## 0.5.0 · Initial Windows x64 release preparation

The Windows x64 installer, portable ZIP and full package were built locally. The update catalogue uses the release public key. The installer has no Authenticode signature. The ZIP and full package contain identical client executables. The portable DX11 self-test and replay each scored 1,000,070 with a maximum combo of 20 and no misses. Both signed update tests and 20 targeted desktop tests passed, including the two audio profile tests run separately. No public GitHub feed, other platform or cross-client replay was verified for this release.

## Local Windows upgrade rehearsal

A separate RitsuUpgradeLab installation used the Windows setup for 0.4.10 and a signed test 0.5.0 package served on loopback. The original prompt triggered a Velopack restart. The new running executable matched the full package. Both versions read the same two synthetic Pulse scores (654321 and 456789), replay record, profile, volume, offset, sensitivity and FPS cap. The first launch populated the default Argon skin in settings before the update. The saved settings, history and replay files were unchanged across installation. No public release was used. After this rehearsal, a separate 1000 × 640 preview with a simulated ready event showed the corner card and a single action in the bell. All 15 notification tests passed. A second local installation (RitsuBellLab) used the restart button in the bell after the toast expired. Velopack started a new process running the expected 0.5.0 executable. The active profile, settings saved before restart, both scores and replay were preserved. Nathan confirmed the version displayed.

## 0.4.10 · Local release workflow

The root scripts built Windows x64 and Linux x64 (Ubuntu under WSL) packages with one test public key. Both signed feeds passed the two Rust update tests on their respective platforms. The combined preview listed 18 files including checksums. The offline fixture rejected a modified package, invalid signature, key overwrite and trial draft. The local Windows installer has no Authenticode signature. No production signing, GitHub draft, public upgrade, ARM64 or macOS build was tested in this run.

## 0.4.10 · Windows startup

The Windows release client now uses the GUI subsystem. The x64 Setup, portable and full packages were checked for GUI launchers and client executables. A shell launch opened Ritsu with a temporary profile. Explicit standard error redirection with Start-Process captured the DX11 diagnostic output. Debug builds keep the console.

## 0.4.10 · Desktop icon checks

The local Windows x64 test package contains all seven sizes of the original Ritsu icon in Setup, the launcher and the game executable. The portable client returned both window icon handles in DX11 and Vulkan during 190-frame first-run checks. The Linux x64 AppImage contains the original 256 px PNG at both desktop icon locations and rendered 24 frames in WSL using software Vulkan. No ARM64 or macOS visual checks have been run.

## 0.4.10 in progress · Linked Song Select windows

The standard desktop link uses RDC set windows from 4,096 linked difficulties onwards. Smaller catalogues keep the eager projection. The link worker builds or validates the title directory, artist and mapper ranks and file locator before rating workers run. Up to eight workers decode independent ranges of 32 RDC pages. One ordered consumer combines the ranges, including sets crossing a boundary. The rank and locator files are disposable and bound to the source digest. The locator checks the complete file name after matching its short lookup key.

The carousel keeps a margin of 32 sets on either side and recentres its data window after 12 sets. Selection, saved references and interacted-with slots can keep other rows resident. File keys restore manual collection and playlist members independently of visible page position. Text queries including field terms use the global text index. A local download joins the in-memory order and search after the profile scan. It remains separate from the linked snapshot and is rediscovered on startup. A changed Realm snapshot still requires a rebuild.

The current implementation uses the full projection for smart collections, grouping, reverse order, derived filters and sorts outside title, artist and mapper. This can take substantial time and memory at very large sizes. Only resident difficulties get background ratings while paged. General-purpose library consumers that enumerate the resident slice, such as random selection, can see a subset. Timing checks below use standard Song Select with temporary profiles and simulated rows. They exclude helper startup, validation of a live Realm, artwork, audio, scores and rating workers.

### DX11 measurements

On the RTX 3060 Laptop GPU, three sequential runs per size and variant. Median times in milliseconds and process working set in MiB. A is the eager path. D uses the regular paging implementation. The fixture has 424 repeated source difficulties, distinct synthetic file and set IDs and shared media. Opening starts at executable entry and ends on the frame following the first list draw. The scroll test advances two set heights per frame for 144 frames. The search string was `love`. Each run then opens a one-item manual collection and reveals the queued file. These are scripted interactions.

| Difficulties | Path | Open ms | MiB | Artist / mapper ms | Scroll p50 / p99 ms | Search ms | Collection ms | Queue ms |
| ---: | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 42,400 | A | 796 | 144.6 | 27.22 / 26.90 | 1.49 / 2.27 | 5.88 | 3.16 | 18.57 |
| 42,400 | D | 473 | 77.7 | 5.66 / 5.39 | 1.60 / 7.60 | 7.63 | 1.84 | 5.82 |
| 424,000 | A | 3110 | 737.1 | 257.08 / 230.00 | 1.39 / 2.23 | 30.83 | 20.56 | 193.29 |
| 424,000 | D | 511 | 77.8 | 5.88 / 6.59 | 1.56 / 4.92 | 10.93 | 2.13 | 5.86 |
| 10,000,000 | D | 455 | 77.8 | 5.91 / 6.22 | 1.47 / 4.70 | 83.33 | 2.37 | 5.80 |

A full 10-million-row eager baseline was skipped after the earlier safety stop. D reported 1,600, 16,000 and 377,360 matches. No missing row draws during 1,296 tracked scrolling frames. This does not check frame accuracy with a physical mouse or real thumbnails. Reusing the overlap between windows reduced median scroll p99 from 13.49, 5.42 and 5.31 ms respectively (E) to the D values. Eager scrolling is still smoother when the full data fit. The benchmarks use `--self-test-pages <directory> A|D|E <rows>`.

### Preparing the new indexes from an existing RDC

One run per thread count and size. Times include reading, merging, sorting and publishing both files. All outputs verified byte-for-byte against reference files. Peak RAM here is for the standalone index preparation process. These timings exclude generating the source data.

| Difficulties | 1 worker | 2 workers | 4 workers | 8 workers | 8-worker peak | Extra disk |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 42,400 | 139 ms | 48 ms | 37 ms | 34 ms | 14 MiB | 1.08 MB |
| 424,000 | 666 ms | 463 ms | 330 ms | 295 ms | 41 MiB | 10.79 MB |
| 10,000,000 | 17.65 s | 10.64 s | 7.39 s | 6.86 s | 617 MiB | 254.47 MB |

### Interactive trial

On Windows, `--first-run-10m` opens the first-run wizard with a new temporary profile and no generated catalogue. Choosing Link on the lazer step starts the simulated build using only `Ritsu-10M/base` beside the executable. The selected path is for display only. The wizard stays open on completion. Every launch starts fresh. This is a browsing trial with no playable maps. The additional `--verify` flag sends the link action programmatically after the first frame and checks the resulting row count.

On Windows, `--try-pages` uses a temporary profile and a private helper response in `Ritsu-10M/base` next to the executable. It supports browsing, scrolling, text filters and the three static orders. There is no playable audio or chart data. The trial's Maintenance confirmation clears only the three generated test cache files and launches a fresh process. Resetting includes generating 10 million rows and building the indexes. One notification tracks rows generated, scanned, grouped into ranks and written to the locator, weighting each pass equally. The percentage measures work rather than elapsed time. It stays below 100% until Song Select paints the selection. This does not reproduce an actual Realm scan, first-run wizard or cold Windows disk cache.

On this machine the manual launcher with automated exit after the first selection draw (`--try-pages --verify`) took 33.559 s from scratch including the fixture generator, with 9.160 s spent preparing indexes while the menu was running. Subsequent processes took 472 and 467 ms. The generated test files occupy about 4.10 GB. The launcher leaves the prepared files available for hands-on testing.

## 0.4.10 earlier experiment · Song Select windows in the Windows desktop client

This local benchmark uses the actual client, carousel and DX11 presentation with a temporary profile. At this stage the linked library still followed the complete projection path below. The experiment controls selection directly. It does not replace live queue, rating, collection or filter behavior. No helper enumeration, cache validation against a live folder, cover loading, audio preview or background ratings are included in these timings.

The fixture repeats 424 source difficulties with distinct synthetic file and set IDs. It shares media records. The test reuses RDCcat02 pages and their integrity checks, title order, and existing lazy media lookup. The rank file maps each set to its source ordinals and adds two 32-bit set positions per set for artist and mapper. The displayed window holds up to 24 adjacent sets on each side. The existing rating caches remain separate and unchanged.

On Windows, use an isolated directory containing only a local helper response named `base`. Keep that directory private. Run `ritsu-desktop --self-test-pages <directory> fixture`, then replace `fixture` with `build`, then with `A 42400`, `B 42400` or `C 42400`. Other supported sizes are 424000 and 10000000. Use a fresh directory for each fixture. A projects the full library and has a one-million-row safety stop. B uses the title directory, recomputing artist and mapper order by scanning the source. C reads those orders from the prepared directory. B and C use the same physical rank file. B ignores the saved sort positions. Each run selects the start, middle, end and start again, then orders by artist and mapper. Time runs sequentially. Opening is from entry to the next frame after the first Song Select draw. RAM is the process working set in MiB at that point. Jump and sort times include the frame boundary. Windows file caches can be warm.

Medians of three sequential runs on the RTX 3060 Laptop GPU on 28 December 2026. All 144 sampled frames reported an active selection screen with the selected row in the carousel draw pass. This does not measure continuous wheel scrolling or confirm pixel alignment at extreme offsets.

| Rows | Variant | Open ms | RAM MiB | Middle / end ms | Artist / mapper ms | Peak MiB through sorts |
| ---: | :--- | ---: | ---: | ---: | ---: | ---: |
| 42,400 | A | 742.64 | 143.93 | 22.33 / 19.80 | 25.50 / 27.42 | 155.63 |
| 42,400 | B | 502.32 | 77.87 | 6.96 / 5.33 | 69.90 / 77.07 | 89.65 |
| 42,400 | C | 472.65 | 77.77 | 7.46 / 5.27 | 4.40 / 3.78 | 89.56 |
| 424,000 | A | 3106.75 | 737.24 | 197.59 / 202.29 | 217.97 / 258.65 | 812.13 |
| 424,000 | B | 464.62 | 77.77 | 6.42 / 7.07 | 710.35 / 754.12 | 103.89 |
| 424,000 | C | 487.87 | 77.57 | 6.50 / 6.57 | 4.42 / 3.48 | 89.32 |
| 10,000,000 | B | 437.12 | 77.52 | 20.50 / 5.22 | 18458.92 / 18205.17 | 466.67 |
| 10,000,000 | C | 461.15 | 77.85 | 6.34 / 5.39 | 3.82 / 3.29 | 89.55 |

At 10 million, A stopped during projection after 1,000,064 rows, 5213 ms and 1243 MiB. No full baseline is available. Building the rank files once from existing RDC data took 85, 824 and 17,954 ms respectively. File sizes were 0.30, 2.95 and 69.58 MB. The 10-million fixture contained 1,816,041 sets. Index construction still needs a background or incremental path. The current rank file is specific to an immutable test directory. A live implementation must bind ranks to the validated source digest, keep persistent selections independent of window indices and reconcile filtered results, queues, profiles and dynamic ratings. No change to production selection or scores is implied.

## 0.4.10 earlier measurements · Paged RDC catalogue and search

The linked standard library now keeps a disposable RDCcat02 file alongside the last good JSONL snapshot. It uses a separate schema from rating caches. The helper stream is compared with the previous snapshot in bounded buffers. Changed input or a missing index triggers a rebuild. A source digest binds pages to the helper output. The reader verifies checksums on access. Failed index creation can fall back to the original parser. The client keeps up to 32 decoded media records per linked store. The songs, scores and source folder remain untouched.

RDC pages contain 128 rows. At this stage Song Select projected **every summary** into memory to preserve global row numbers, queue keys, grouping, filters and dynamic sort order. Only audio, hits and samples are fetched on demand. A positive text term can narrow candidates via indexed byte trigrams on titles, artists, mappers and versions. Live tags and local additions remain searchable. The existing matcher handles final validation, short or broad queries, alternatives and custom filters. UI queries can still request all matches.

### Full Windows DX11 startup

Same release setup as the previous stress check below. The helper read 424 real maps, then a simulated response from disk fed the client. Warm runs compared that stream with the previous snapshot using local files. Timed from Rust main to the frame after catalogue adoption, excluding fixture generation and process creation. Each build used one fresh trial and three subsequent launches with a matching index. Peak working set includes the first 250 ms after adoption. Previous numbers are historical on the same laptop.

| Difficulties | Previous readiness / peak | New first import / peak | Reopen median / peak | Reopen range |
| --- | --- | --- | --- | --- |
| 42,400 | 1,034 ms / 364 MiB | 1,444 ms / 309 MiB | 833 ms / 161 MiB | 750–906 ms |
| 424,000 | 5.12 s / 2,914 MiB | 11.43 s / 2,374 MiB | 2.93 s / 610 MiB | 2.87–3.07 s |

The extra RDC file used 81.4 and 814.3 MB respectively. The 424,000-row UI still stalled for a median worst frame of 424 ms at adoption. A full 10-million-row client launch was not attempted.

### Isolated storage comparison

A different fixture used 42,400 distinct text tuples derived from 424 real rows with numbered title variants. Each tuple occupied a contiguous run of unique numeric IDs in sorted order. Both engines returned the same counts and ID sums on the sampled queries. The Rust RDC example and Python SQLite FTS5 trigram reference ran in separate processes, seven warm-cache reads per size. Open includes fetching the first 100 rows. RAM is the median increase in process peak working set from just before opening through that page. Runtime, API and allocation differences matter at this scale. Builds used one pass with pre-sorted input and exclude the game, scores, real media and source enumeration.

| Rows | Open ms RDC / SQLite | Extra MiB RDC / SQLite | Build seconds RDC / SQLite | Build extra MiB RDC / SQLite | “love” first 100 IDs ms RDC / SQLite |
| --- | --- | --- | --- | --- | --- |
| 42,400 | 0.37 / 1.02 | 0.23 / 0.71 | 0.190 / 2.458 | 41.5 / 17.6 | 0.534 / 0.900 |
| 424,000 | 0.33 / 1.01 | 0.23 / 0.75 | 0.302 / 2.392 | 41.6 / 18.0 | 0.072 / 0.369 |
| 10,000,000 | 0.28 / 0.98 | 0.26 / 0.75 | 1.432 / 11.920 | 43.2 / 18.3 | 0.023 / 0.305 |

The 10-million-row synthetic indexes occupied 173.4 and 298.2 MiB. This fixture has 42,400 unique text tuples, not 10 million unique strings. With the original 424 tuples the successive RDC changes reduced 10-million-row opening from 20.28 to 1.62 ms (direct page addressing), then 0.30 ms (deferred text and posting reads). Limiting reads once the leading results were guaranteed reduced “love” on the more varied fixture from 15.86 to 0.023 ms. That early stop only applies when callers request a limited result.

### Secondary sort experiment outside the game

Synthetic star values in hundredths, (row × 7919) modulo 1201. First 100 IDs only. Rust used a compact u16 column, a top-k selection and a separate sorted u32 position file. SQLite used a table scan then a covering index. Median unindexed reads over three runs, indexed reads over seven. One build per size. No PP or difficulty calculation. The game has no persistent secondary order yet.

| Rows | Unindexed ms binary / SQL | Build ms binary / SQL | Indexed ms binary / SQL |
| --- | --- | --- | --- |
| 42,400 | 0.20 / 4.34 | 2.37 / 20.61 | 0.030 / 0.440 |
| 424,000 | 2.40 / 38.18 | 19.88 / 218.96 | 0.034 / 0.433 |
| 10,000,000 | 60.87 / 750.38 | 471.71 / 6,158.12 | 0.031 / 0.416 |

## 0.4.10 in progress · Earlier catalogue stress checks

Local Windows DX11 release, RTX 3060 Laptop, one run at a time. Temporary instrumentation in fresh profiles timed Rust main through the frame following catalogue adoption. The normal helper read 424 actual difficulties, then a local JSONL file simulated a larger response with distinct hashes and set IDs, repeated metadata and shared media. This includes reading the extra file, parsing, sorting, writing a snapshot, indexing and drawing. It excludes process startup and generating the fixture. The helper itself did not enumerate millions of objects. Windows caches were left intact.

| Simulated difficulties | Before | After | First menu after changes | Peak resident memory before → after |
| --- | ---: | ---: | ---: | ---: |
| 42,400 | 1,984 ms (3) | 1,034 ms (8) | 593 ms | 365 → 364 MiB |
| 424,000 | 37.66 s (1) | 5.12 s (3) | 616 ms | 2,931 → 2,914 MiB |

Medians with launch counts in parentheses. Only three of the eight final 42,400 runs reached catalogue readiness in under one second. The worst was 1,262 ms. The median longest frame after first presentation fell from 214 to 50 ms at 42,400 and from 2,008 to 431 ms at 424,000.

- At 42,400, short-circuiting known linked queue keys reduced queue work from 194 to 25 ms. Up to four ordered JSON chunks reduced parsing from 377 to 150 ms. Appending validated hex components directly to canonical Windows paths reduced the asset construction phase from 715 to 122 ms. The phases have separate medians across 3, 6, 6 and 11 launches at the respective steps. Path and vector capacity changes alone were discarded.
- Preparing the temporary snapshot during validation reduced the 424,000 median from 6.34 to 5.12 s over three launches each. The last good snapshot is replaced only after successful validation.
- Six synthetic 6,000 × 4,000 RGB images through the thumbnail worker in isolation, three passes per setting. JPEG with three, two or one concurrent decodes took 241, 304 or 517 ms at 218, 149 or 80 MiB peak process working set. PNG took 442, 603 or 1,075 ms at 216, 147 or 79 MiB. Kept three for speed. These peaks exclude the game window and GPU memory.
- A separate Rust throughput check processed 10,000,000 distinct map hashes in 236 batches of up to 42,400, sorting each batch independently and releasing it. One pass took 86.76 s at 377 MiB peak. This does not measure a full client launch or global sorting.
- A disposable SQLite prototype stored 10,000,000 simplified rows and a sorted position index on disk. Building it took 24.56 s and 1,130 MiB of disk. With Windows caches warm, opening the database and fetching the first 100 rows took a median 0.58 ms over seven attempts. Seeking to the middle or end took 0.27 ms. A full substring scan for “anime” with no matches took 1.90 s. These are storage queries only. Paging and indexed search remain future work.

## 0.4.10 in progress · Startup, covers and screen transitions

Local release build on Windows, DX11, RTX 3060 Laptop, 1920 × 1080, unlimited, VSync off. One process at a time with a disposable profile and a read-only link to 424 actual difficulties. Each launch started in Rust main, skipped onboarding and used the normal presentation loop. Windows file caches were left intact. Process creation and DLL loading precede the timer. The screen checks requested each view directly and timed the next frame after presentation. Intentional animation durations and physical input latency are outside these measurements.

- Visible thumbnails, median time until every requested row had a cover, with one, two and three decoders respectively (3, 3 and 5 runs). First list 248.9 → 149.4 → 127.2 ms. Two jumps in the list 159.1 → 88.4 → 66.2 ms and 104.1 → 71.9 → 52.8 ms. The queue stays bounded and the cache still accepts at most three results per frame. Parallel decoding can increase peak RAM use.
- With three decoders, three launches per variant in the shader comparison. Compiling the DX11 slider shader at build time changed median first presentation from 734.2 to 534.4 ms and catalogue readiness from 734.2 to 541.1 ms. The device creation time varied. Excluding that step, the rest of DX11 setup took 186.9 → 21.7 ms. The 3,028 bytes produced by fxc matched the original D3DCompile output locally. Builds without fxc compile the source at startup.
- With both changes, the slowest of three runs reached the menu at 617.4 ms and catalogue readiness at 624.4 ms. Median first frame after switching to Song Select 15.2 ms, Library 9.3 ms, Profile 7.3 ms, settings 18.5 ms. The longest observed frame during these switches was 18.55 ms. Returning to Song Select took 2.6–4.0 ms across the three route medians.
- Rejected preloading the selected background while the menu buttons were visible. Across three more runs it brought the background forward from 29.5 to 17.0 ms but the first Song Select frame went from 15.2 to 17.0 ms and the median worst menu frame from 3.0 to 6.9 ms.

## 0.4.10 in progress · Song Select

Local release build, Windows DX11, RTX 3060 Laptop, 1920 × 1080, unlimited frame rate, VSync off. The Song Select check repeated 424 local difficulties 100 times in memory, with distinct IDs but shared artwork. Two passes per variant, one process at a time. Temporary instrumentation timed the interval between consecutive frame starts, including rendering and presentation. The measurements exclude startup, reading the library and generating the fixture.

- With ratings updating, 400 scrolling frames per pass at 68 logical pixels per frame, reversing after 200 frames. The median changed from 3.09 to 3.26 ms, p99 from 26.41 to 7.36 ms and the maximum from 41.79 to 8.52 ms. Nine frames exceeded 16.67 ms before and none after.
- For comparable queries, ratings were calculated once per original difficulty before duplication (423 rated). Each pass cycled five times through the same inputs, one change every four frames. The median changed frame went from 18.34 to 12.03 ms for typing “anime” one letter at a time, 28.56 to 17.31 ms for stars above 4 with and without a BPM threshold of 150, and 11.56 to 8.07 ms for the 3.5–6.5 and 4.5–6.5 star ranges.
- Sorting by difficulty went from 38.49 to 23.73 ms. Grouping by artist went from 39.90 to 24.46 ms and grouping by difficulty from 52.79 to 16.96 ms. These are medians, not upper bounds. The check changed the query and filter state directly before the UI frame and did not time physical keyboard input.

## 0.4.9 · Lisibilité, onze langues, premier lancement, retours

Validé par Nathan en jeu le 27 décembre 2026, d’autres retours d’interface restant possibles.

- **Lisibilité** (`framework/src/ui/label.rs`, `Reading`) : un seul endroit pour tous les écrans. Les petits textes prennent 15 %, moins à l’approche de la taille des titres. Les gris vont vers le blanc, les lettres sombres posées sur un bouton de couleur ne changent pas. `client::follow` règle les deux à chaque image. Les textes écrits directement avec egui (Song Select Stable, écrans des autres modes) ne suivent que la taille, par l’échelle de la fenêtre.
- **Interface size** est retiré : l’unité des écrans suit la fenêtre, donc ce réglage n’y changeait rien. Le champ `ui_scale` d’un ancien `settings.json` est ignoré, rien n’est converti.
- **Langues** : plus de phrase anglaise écrite dans le code des écrans du client. Les messages venus des fichiers et des règles restent écrits en anglais et sont traduits à l’affichage par `ritsu_lang::said`. Restent en anglais : les noms des statuts de beatmap et les erreurs de lecture des fichiers de replay.
- **Neuf langues de plus** : de, es, it, nl, pl, ru, ja, ko et zh (chinois simplifié). Écrites par Claude, relues par personne dont c’est la langue. Les mots cachés de la recherche des réglages (`words`) y restent en anglais. Le coréen et le chinois utilisent les polices de Windows (Malgun Gothic, Microsoft YaHei) : absentes, les caractères manquants restent vides. En chinois, YaHei passe avant Noto Sans JP pour ne pas mélanger les tracés (`ui::prefer_chinese`).
- **Retours de Nathan** : menu d’ordre des tris (`client/src/commands.rs`), historique de recherche, détails d’un score, carte de compétences (`skill_card.rs`, `contracts/src/profiles/skills.rs`), succès (`profile/achievements.rs`), 161 drapeaux, badges de maîtrise, relevé de performances, barre du haut, avis des demandes Twitch, parallaxe en jeu, menu principal modifiable, profils gérés seulement sur leur page.
- **Premier lancement** (`client/src/settings/setup.rs`) : cinq pages au style 4.0. Il n’existe pas dans la démo. Télécharger une première map renvoie à Get beatmaps, l’assistant ne télécharge rien.
- Un texte agrandi qui ne tient pas dans sa place revient vers sa taille habituelle avant d’être coupé.
- `--first-run` ouvre le jeu comme au tout premier démarrage, dans un dossier temporaire supprimé en quittant. Vérifié : les données réelles ne changent pas.
- Contrôles : 590 tests du client (1 ignoré), 341 de desktop (18 ignorés), 79 de contracts, 11 de lang, 17 tests ciblés de framework, Clippy strict et format. Les textes tiennent à l’écran dans les onze langues sur les écrans couverts par ces tests. Captures relues en 1920 × 1080 : menus, Song Select, profil, file, carte de compétences et premier lancement en français, réglages en chinois, Song Select en russe. Aucun locuteur natif n’a relu les neuf nouvelles langues.

## 0.4.8 · Looks Ritsu, Lazer et Stable

Validé par Nathan en jeu le 27 décembre 2026. Référence : le client lui-même, la démo web étant en retard sur ces écrans, et les positions du wiki osu! (Skinning/Interface) pour Stable.

- Un look apporte sa disposition des résultats et du chargement. Sans choix du joueur, les deux suivent le look : un profil d’avant n’est ni converti ni dupliqué.
- Les trois résultats lisent les mêmes valeurs (`results/modern.rs` : `cells`, `judgements`, `comparison`, `standing`). `results/lazer.rs` et `results/stable.rs` ne font que placer et dessiner.
- Résultats Stable : images du skin décodées à la demande avec celles de Song Select. Geki et katu viennent du replay analysé, un tiret remplace les nombres sans replay. E et F n’existent pas dans les skins : lettre dessinée. Le bas de l’écran garde les boutons Ritsu, donc `ranking-retry` et `ranking-replay` ne servent pas.
- Song Select Stable : même liste de scores, mêmes tris et même écran de mods que les autres looks. L’ancienne fenêtre des mods est supprimée.
- Pas repris : les images `pause-*` du skin dans la pause et l’échec.
- Contrôles : suite client complète (579 tests), 72 tests de contracts, 37 tests ciblés de desktop, Clippy strict et format. Captures avec `--self-test-play … Stable <skin>`, d’une vraie partie jusqu’aux mods : Ritsu et Lazer en 1920 × 1080 anglais, Lazer et Stable sans skin en 1024 × 768 français, Stable avec WhiteCat en 1920 × 1080. La suite complète des autres crates n’a pas été repassée, à la demande de Nathan.

## 4.7 · Ateliers, éditeur, dispositions du HUD · 27 décembre 2026

> Auteur : claude

- Atelier de skin (`client/src/workshop/`), d’après la démo du 24 décembre : catégories, élément seul en grand, couleurs et dégradés, tailles, fichiers, sons, bibliothèque, comparaison, versions. Il partage sa coque (`bench.rs`) avec l’atelier d’interface. Les fichiers des skins ne sont jamais modifiés.
- Les couleurs, tailles et éléments masqués (`skin/look.rs`) sont dans `workshop-v1.json`, champ `look`. Une version plus ancienne de Ritsu Rust refuse alors ce fichier.
- Scènes de démonstration écrites en code (`desktop/src/workshop/scenes.rs`), jouées par le vrai moteur. L’atelier s’ouvre donc sans map.
- « Enregistrer comme nouveau skin » écrit un `.osk` dans `skins/` du profil. Seules les couleurs simples vont dans son `skin.ini`. Dégradés et tailles restent des changements de Ritsu.
- Placement du HUD dans l’atelier de skin (`client/src/settings/atelier/desk.rs`, partagé avec l’atelier d’interface), à la demande de Nathan. Chaque skin garde sa disposition dans `settings.json` (`contracts/src/interface/skins.rs`). Un skin jamais modifié suit la disposition commune : rien n’est converti. Appliquer une version nommée d’avant ce changement remet le HUD commun, annulable.
- La barre du haut reste au-dessus des deux ateliers. La map de l’atelier de skin suit la chanson choisie, sa position et sa pause (`client/src/workshop/song.rs`). Au ralenti, la musique attend.
- Ouverture de l’atelier de skin : le skin en cours n’est plus relu, le fond et la barre de vie arrivent ensuite. L’empreinte des fichiers du skin est gardée dans `skin-revisions.json` du profil et refaite quand un nom, une taille ou une date change. Mesuré une fois avec WhiteCat 2.1 (.osk), version optimisée, sur le PC de Nathan : environ 3,4 s avant, 20 ms après, puis aucune image de plus de 24 ms. Relire la barre de vie prend 31 ms au lieu d’environ 1,5 s. Cette lecture complète reste nécessaire à la première visite d’un skin, sans bloquer. Le premier **Compare** coûte encore 136 ms.
- Sous un guide ou un panneau, la scène recevait un temps écoulé faux et jouait trop vite. Corrigé et couvert par un test.
- Atelier d’interface (`client/src/settings/atelier/`) et modification sur place (`client/src/settings/edit.rs`) : tous les autres écrans, position, taille, opacité, couleur, alignement, groupes, historique.
- Éditeur de maps : écran dans `client/src/editor/`, fichiers et musique dans `desktop/src/editor/`. La démo n’a pas d’éditeur : la forme reprend celle des ateliers. Les fonctions sont celles d’avant.
- Écarts avec la démo : les dégradés de la piste et du bord d’un slider ne tournent pas, pas de réglage du flash kiai (il n’existe pas dans ce client), la rotation ne concerne que le HUD, les calques du HUD gardent leur ordre, l’atelier d’interface compare une version à la fois, « Follows Playfield » n’est pas proposé. Les autres dispositions des résultats attendent 4.8.
- L’essai du skin propre à une map a quitté l’atelier.
- La pile du programme passe à 8 Mo sous Windows (`desktop/build.rs`) : une version non optimisée dépassait 1 Mo.
- Contrôles : 1245 tests réussis, 21 ignorés, Clippy strict et format validés, avec les ajouts de Codex (Twitch, installateur) présents dans le dossier. Captures avec `--self-test-workshop`, relues à côté de la démo : les deux ateliers et l’éditeur en 1920 × 1080 anglais, atelier de skin et éditeur en 1024 × 768 français, avec WhiteCat et Argon. Validé par Nathan en jeu le 27 décembre 2026. Installation et génération de Mapperatorinator non relancées.

## 4.6 · Profil, Ranking et notifications · 26 décembre 2026

- Une seule page, d’après la démo du 24 décembre, avec ses quatre dispositions. Elle remplace les fenêtres Profile, Statistics, Scores and PP, Ranked et Speedrun. Les chiffres sont calculés à part, l’écran reste fluide.
- Ranking est une section de cette page. Le classement en ligne de la démo n’est pas repris : pas de compte ni d’envoi de score dans ce client.
- Cinq sortes de profil : normal, avec des règles de mods, SD, PF, speedrun. Un profil SD ou PF perdu en partie réelle rejoint les archives après l’écran d’échec, sans proposer de recommencer. Un replay ne le termine jamais.
- « Supprimer » de la démo est ici « Archiver » : le dossier reste sur le PC sous `archived-…`. Le premier profil ne s’archive pas.
- Règles et couleur dans `profile-sheet-v1.json`, à côté des scores. Les anciens profils s’ouvrent tels quels.
- Temps de jeu : une partie sans durée connue donne « ≥ ».
- Un nouveau profil reprend réglages, touches, skin, préréglages et bibliothèque du profil en cours. Pas les scores, les collections ni les règles de changement automatique.
- Changer de profil garde la même bibliothèque osu!lazer sans la relire, la page, sa section et les guides. La musique continue, ou reste en pause si elle l’était. Une action demandée pendant une lecture de la bibliothèque attend sa fin. Avant cette correction, la page restait vide après un archivage (retour de Nathan, 26 décembre).
- Avec un seul profil, la partie droite de Ranking dit seulement à quoi elle servira.
- Rang estimé : courbe locale de novembre 2026, jamais présentée comme un rang officiel.
- Notifications : le décalage audio est proposé après dix parties standard au même écart, 4 ms au moins et huit parties sur dix du même côté. Les parties gardent maintenant le décalage utilisé. Celles d’avant ne comptent pas, ni Relax.
- Écarts avec la démo : pas de synchronisation des parties au même nom, pas de parties « à analyser ».
- Contrôles : 1180 tests réussis, 19 ignorés. Captures comparées à la démo avec `--self-test-profile`, en 1920 × 1080 et en 1024 × 768 français. Cette capture demande une version optimisée : sans optimisation, le changement de profil dépasse la pile. Validé par Nathan le 26 décembre 2026.

## 4.5 · Library, collections et téléchargement · 26 décembre 2026

- Les écrans Collections et Catalogue de l’ancien rendu sont remplacés par Library et Get beatmaps, d’après la démo du 24 décembre. Mêmes parties : arbre, liste, détails, glisser-déposer, menus, filtres. Ouverts depuis le menu, la barre, Song Select, le lecteur, Ctrl+K et Ctrl+B.
- Collections à plusieurs niveaux de dossiers, collections intelligentes, mods enregistrés par difficulté, « Un seul dossier », annulation. Une difficulté absente de la bibliothèque reste comptée et peut être oubliée.
- `collections.json` gagne des champs : une version plus ancienne de Ritsu Rust refuse alors le fichier.
- Catalogue : recherche, couvertures et extraits demandés seulement quand cet écran est ouvert, chacun à part des téléchargements. Automatique essaie Torii puis hinai, et l’inverse pendant deux minutes après un échec.
- Écarts avec la démo, dus aux serveurs : « Approved » n’existe pas en filtre, « Qualified » prend sa place. « Beatmaps de Torii » et « Beatmaps par IA » n’agissent que sur Torii. Sur hinai, « Avec classement » est trié après réception, une page peut donc être plus courte.
- Collections intelligentes par conditions, avec le mode de jeu affiché et les parties du profil en cours. Enregistrées comme une recherche : une ancienne collection s’ouvre telle quelle. Panneau en blocs de boutons, forme choisie par Nathan dans la démo (`comparer-conditions.html`), avec la liste qui suit chaque changement. « Dernière partie » plus ancienne qu’un nombre de jours garde aussi les maps jamais jouées, comme la recherche.
- Boutons du bas : mêmes mesures sur tous les écrans, celles de Song Select.
- La coche « déjà installée » compare le numéro du set, puis titre, artiste et créateur, avec la bibliothèque du mode affiché seulement.
- La file s’ouvre aussi par-dessus Library et ajoute la difficulté sélectionnée ici. L’import de fichiers reste dans Réglages › Bibliothèque.
- Guides de Library et de Get beatmaps. Réglages dans Écrans › Bibliothèque : liste, étoiles, groupement, détails, catalogue.
- Captures avec `--self-test-library` (catalogue simulé, sans réseau) et `--self-test-guides` : Vulkan 1920 × 1080 en anglais, 1024 × 768 en français, DX11 1920 × 1080, comparées à la démo. Recherche, page suivante et couverture vérifiées sur les deux vrais serveurs par `live_search`. Téléchargement réel et essai à la main : par Nathan.
- 1139 tests réussis, 19 ignorés, Clippy strict et format validés, avec les ajouts de Codex (Twitch, installateur) présents dans le dossier.

## 4.4 bis · Guides · 26 décembre 2026

- Un guide par écran déjà porté : menu, Song Select, file, mods, lancement, résultats, analyse, replay, réglages. Même comportement que la démo du 24 décembre, choisi par Nathan.
- Il s’ouvre seul à la première visite, 0,7 s après l’arrivée. Ensuite, bouton « ? » ou F7. « Couper les guides » est proposé sur la première carte.
- Trois formes, réglables dans Écrans › Menus : pas à pas (par défaut), tout d’un coup, à toi d’essayer. La même forme sert à l’ouverture automatique et au bouton.
- Pendant une étape, l’écran ne reçoit ni souris ni clavier, le lancement d’une partie attend, un replay se met en pause puis repart. Rien ne s’affiche pendant une partie.
- Les guides vus sont dans `guides.json`, à la racine des données : communs à tous les profils. Profil temporaire et captures n’en ouvrent pas.
- Limiter les images par seconde passe de F7 à Ctrl+F7. Un raccourci déjà changé par le joueur est gardé.
- « À toi d’essayer » devient « pas à pas » sur les écrans sans geste à faire (lancement, analyse, replay). Pas de guide pour les écrans de l’ancien rendu, ni pour les résultats dont les panneaux ont été déplacés.
- Captures avec `--self-test-guides` et `--self-test-play … guides` : Vulkan 1920 × 1080 en anglais et 1024 × 768 en français, comparées à la démo. Jamais essayé à la main.
- Validés par Nathan le 26 décembre 2026. Pas encore là : guides de Profil et Edit, qui viennent avec leur écran.
- 1085 tests réussis, 17 ignorés, Clippy strict et format validés, avec les ajouts de Codex (Twitch, installateur) présents dans le dossier.

## 4.4 · Lancement, HUD, pause et résultats · 25 décembre 2026

> Auteur : claude

- Lancement (`launch.rs`) : map, étoiles avec les mods, record à battre ou courbe, réglages rapides à droite, offset proposé d’après la dernière partie. Le pointeur posé sur un réglage retient le départ. L’image de la map reste la même jusqu’au jeu.
- HUD Argon (`gameplay/hud/argon.rs`, `gameplay/extras.rs`) : placement de l’aperçu, PP en direct, classement local, écart avec le replay du record, breaks avec leur bilan, bouton Passer. Un break se passe avec deux appuis sur Espace.
- Pause et échec (`intermission.rs`) : essais, progression, courbe, essais précédents, raison de l’échec, replay d’un échec enregistrable. Option Jeu › Pauses, coupée par défaut : chaque pause retire 7 % des PP affichés. Le profil garde les PP entiers. La reprise attend que le curseur revienne à sa place, ou compte à rebours.
- Résultats en osu! (`results/modern.rs`, `ring.rs`, `timeline.rs`) : comparaison avec le record ou le dernier essai, dix rangs, ce qui manque pour le suivant, frise des erreurs. Cliquer sur la frise lance le replay deux secondes avant l’erreur, sans écran d’attente (`Action::WatchFrom`).
- Analyse (`results/analysis.rs`) : causes des erreurs, gros plan avec le chemin du curseur, courbes de la partie, timing, position des clics, détail des PP. Tout vient de `core/src/review.rs`, qui rejoue les entrées sur un thread. Rien n’est affiché sans replay.
- Regarder le replay de la partie qu’on vient de finir garde sa comparaison et sa place dans la file (`Run::again`).
- Réglages : Écrans › Avant une partie, Pendant une partie, Résultats.
- Corrigé au passage : le bouton des réglages du replay recouvrait les PP.
- Captures avec `--self-test-play` : Vulkan 1920 × 1080 en anglais, DX11 1024 × 768 en français, comparées à l’aperçu. Médiane sous 4 ms par image (RTX 3060 portable). Une machine y joue une map avec des erreurs, sans son.
- Validé par Nathan en jeu le 25 décembre 2026, avec ses retours : curseur du skin qui suit la souris à la reprise, choix du skin retiré des réglages rapides, classement compact, complet ou masqué avec Tab (`Command::Leaderboard`), menu d’échec après 1 s au lieu de 2,5 s (`FALL`).
- Corrigé : une page des réglages pouvait bouger d’une ligne en changeant la taille de la fenêtre.
- Les PP de l’analyse par compétence sont une répartition des totaux de rosu-pp.
- Reste sur l’ancien rendu : barre du replay, résultats en Taiko, Catch et Mania, et résultats dont les panneaux ont été déplacés dans l’Interface Workshop.
- Pas encore là : autres dispositions du HUD et des résultats et leur édition (4.7), storyboard et skin de la map dans les réglages rapides, bouton Capture d’écran, replay d’un échec à regarder sans passer par le fichier.
- 1069 tests réussis, 16 ignorés, Clippy strict et format validés, avec les ajouts Twitch de Codex présents dans le dossier.

## 4.3 bis · Réglages · 25 décembre 2026

> Auteur : claude

- Panneau refait d’après l’aperçu, en anglais et en français : une seule page, liste des catégories à gauche, recherche en haut. Toutes les pages au rendu brut ont disparu.
- `client/src/settings/tree.rs` décrit chaque réglage une fois : place, valeur, dépendance, recherche. La page, la recherche Ctrl+K, la remise à zéro et les tests lisent cette table. `settings_catalog.rs`, `form.rs`, `modes.rs` et `appearance.rs` sont supprimés.
- Enregistrement immédiat, sans Apply ni brouillon (`keep.rs`) : 0,25 s sans changement, jamais pendant un glissement ou une saisie. Un changement refusé n’est pas redemandé, l’erreur s’affiche en haut. Une chaîne Twitch incomplète n’est pas enregistrée.
- Touches dans un second volet (`keys.rs`). Une touche déjà prise peut être échangée. Les noms des commandes sont traduits.
- Les 64 lignes grisées sont devenues une phrase par catégorie, « Still to come ».
- Corrigés pendant les tests : Tab s’arrêtait avant la fin de la page et passait par le fond, la catégorie choisie ne restait pas allumée quand elle était courte.
- Retours de Nathan : recherche dans la liste des skins (`Select::search`), parties de Screens repliées qui affichent leur écran (`Page::folded`, `Client::show_behind`), défilement en tirant le contenu avec le clic gauche (`Scroll`, donc toutes les listes du kit).
- Corrigé : quitter le plein écran déplaçait la page, car la position était gardée en points. `Scroll` la garde maintenant à l’échelle de l’interface.
- Captures avec `--self-test-settings`, comparées à l’aperçu : Vulkan 1920 × 1080 en anglais, DX11 1024 × 768 en français. Médiane de 1,2 à 4 ms par image (RTX 3060 portable).
- Jamais joué à la main. Non vérifiés sur un vrai matériel depuis la refonte : stylet, sorties audio débranchées, chat Twitch réel, touches natives Taiko, Catch et Mania.
- Reste : l’intérieur de l’Interface Workshop (4.7) et l’assistant de premier lancement gardent l’ancien rendu. Graphique des PP et rang estimé, retirés des réglages, à placer sur le profil (4.6). Guide « ? » en 4.4 bis.
- 1017 tests réussis, 15 ignorés, Clippy strict et format validés.

## 4.3 · File de lecture · 25 décembre 2026

> Auteur : claude

- Panneau repris du client C# (`RitsuQueuePanel`) et de l’aperçu validé, en anglais et en français. Il remplace l’ancienne fenêtre partout, modèle Stable compris. L’écran derrière reste utilisable : flèches et Entrée continuent à choisir et lancer une map.
- `client/src/queue.rs` le relie aux écrans, `queue/panel.rs` place et dessine ses parties, `queue/rows.rs` les lignes et leur déplacement. `desktop/src/queue.rs` garde la file, avec le titre et le spectateur de chaque difficulté.
- Mods par difficulté, demandés par Nathan, avec les étoiles qui vont avec, calculées dans un fil à part quand la file est ouverte : gardés à l’ajout, affichés, enregistrés avec les listes et appliqués au lancement, dans les quatre modes. Une ancienne liste prend les mods du moment. `play_mode_with` dans `mode_browser.rs` lance avec d’autres mods sans attendre le recalcul de la liste.
- Ligne Twitch toujours visible, demandée par Nathan : interrupteur, état, chaîne, accès aux réglages. Coupée par défaut, elle ne se connecte à rien.
- Une difficulté absente du mode ou de la bibliothèque garde son titre et sa place. Start queue la saute.
- « Play next » au clic droit dans la liste, Ctrl+Q et Ctrl+Maj+Q, modifiables. Les listes enregistrées de l’ancienne fenêtre sont conservées, sous le bouton ⋯ : ce bouton n’est pas dans l’aperçu.
- Le bouton Open ou Closed des demandes Twitch est enregistré dans le profil. Une difficulté acceptée garde le nom du spectateur.
- Comparé à l’œil et aux mesures de l’aperçu avec `--self-test-queue` : Vulkan en 1920 × 1080 et 1024 × 768, DX11 en 1920 × 1080, français et anglais. Médiane de 0,5 à 2,5 ms par image (RTX 3060 portable). Jamais joué à la main, demandes Twitch vues seulement avec des exemples.
- Le panneau s’ouvre aussi par-dessus Library et Get beatmaps depuis la 4.5. Bouton « Next in the queue » des résultats en 4.4. Ajout automatique des demandes Twitch : absent du moteur Rust.
- 995 tests réussis, 15 ignorés, Clippy strict et format validés.

## 4.3 · Écran des mods · 25 décembre 2026

> Auteur : claude

- Écran des mods porté depuis l’aperçu validé, en anglais et en français, pour le modèle Lazer et ses copies. Le modèle Stable garde ses anciennes fenêtres.
- Le même écran sert aux quatre modes. `contracts/src/picked.rs` décrit un choix de mods quel que soit le mode. `client/src/mods` dessine l’écran, `song_select/modern/mods.rs` le relie à Song Select, `desktop/src/songs.rs` calcule aussi le mod survolé.
- Listes Detailed, Compact et Tiles, badges, raccourcis Classic et Sequential, recherche active à l’ouverture et valeurs de difficulté : choix par profil dans Settings → Menus → Song select et dans l’Interface Workshop. Trois lignes grisées de moins, il en reste 64.
- PP à 98 % et multiplicateur viennent des mêmes calculs que Song Select et le score. La case verte ou orange suit les règles de classement du profil et nomme les mods en cause.
- En Taiko, Catch et Mania, la liste se recalcule après chaque mod. Les mods cochés pendant ce temps comptent tous, et les valeurs de la map choisie n’attendent plus la fin de la liste.
- Icônes d’osu-resources (CC BY-NC 4.0) et dessins du client C#, crédités dans `crates/client/assets/mods/LICENCE.txt`.
- Comparé à l’œil avec l’aperçu avec `--self-test-mods` : Vulkan en 1920 × 1080 et 1024 × 768, DX11 en 1920 × 1080, français et anglais, osu!, Mania et Taiko. Catch vérifié par test. Médiane de 1 à 4 ms par image selon l’état et les passages, au plus lent avec la liste Detailed (RTX 3060 portable). La musique continue pendant qu’on choisit ses mods. Jamais joué à la main.
- Absents : Pitch Adjust, Wind Up, Wind Down et Adaptive Speed, que le moteur Rust ne joue pas. Pas de réglage « Keep AR and OD », « Adjust pitch » ni de relance automatique pour SD et PF. Préréglages en osu! seulement. Le bouton « ? » de l’aperçu attend le portage des guides.
- 970 tests réussis, 15 ignorés, Clippy strict et format validés.

## 4.3 · Song Select · 25 décembre 2026

> Auteur : claude

- Song Select porté depuis l’aperçu validé, en anglais et en français : liste Slanted ou Classic, infos de la map, classement, Details, recherche et tris, pied de page. Pour le modèle Lazer et ses copies. Le modèle Stable passe par l’ancien code.
- `client/src/song_select/modern` dessine l’écran, `carousel/modern.rs` les lignes, `library/panel.rs` la recherche. `chips.rs` et `sorting.rs` sont partagés. `desktop/src/songs.rs` calcule courbe, PP, origine des PP et arrêts des parties dans un fil à part.
- Choix par profil dans Settings → Menus → Song select et dans l’Interface Workshop, trouvables avec Ctrl+K. Nouveaux raccourcis F9, Maj+F9 et Ctrl+Maj+S, modifiables.
- La difficulté choisie garde sa place quand la fenêtre change de taille ou quand les étoiles arrivent après la liste.
- Dessin plus rapide pour tous les écrans : les panneaux partagent leurs points, le texte est retrouvé plus vite. Une image de Song Select est passée de 3,1 ms à 1,7–2,3 ms selon les passages.
- Comparé à l’œil avec l’aperçu avec `--self-test-song` : Vulkan et DX11 en 1920 × 1080, Vulkan en 1024 × 768, français et anglais, quatre modes. Médiane de 0,8 à 2,3 ms selon l’état. Avec 10 600 difficultés, 1,2 à 2,5 ms, et 4,2 ms au plus pour 99 % des images (RTX 3060 portable).
- Limites : arrêts des parties comptés depuis cette version, en osu! seulement. Pas d’origine des PP en Catch et Mania. Pas de date de classement. « Practise from there », suppression d’une map ou des scores locaux et « Show in Library » restent à faire.
- Une copie de Lazer avec « Use skin artwork for beatmap panels » habille les panneaux de set avec l’image du skin. Vu seulement en test sans fenêtre.
- 862 tests réussis, 14 ignorés, Clippy strict et format validés.
- **Validé par Nathan le 25 décembre 2026**, avec deux demandes faites dans la foulée :
  - Bouton Avancé, d’après la ligne de filtres du client C# : PP max de 0 à 3000 par pas de 10, groupes de PP (« Max pp » dans Group, de 10 à 1000 PP), Calculate pp et Show converts. Le choix des touches de Mania y passe aussi. Le choix « seulement les converties » devient la recherche `converted=yes`. L’intervalle de PP n’est pas gardé après la fermeture du jeu, comme celui des étoiles ; le pas, le calcul, les converties et l’ouverture du volet le sont.
  - Calculate pp désactivé ne lit que les valeurs déjà calculées pour les mods choisis, et garde toujours les étoiles sans mods. En osu! seulement : les autres modes les calculent avec la liste.
  - Profil placé avant les notifications. Ordre de la partie droite de la barre modifiable dans l’Interface Workshop, enregistré avec la copie et son export.
  - 920 tests réussis, 15 ignorés, Clippy strict et format validés. Captures Vulkan en 1920 × 1080 et 1024 × 768, en français. Glisser-déposer dans l’éditeur vérifié seulement par test, sans fenêtre.

## 4.2 · Tri des réglages grisés · 25 décembre 2026

> Auteur : claude

- 27 lignes grisées retirées sur 94, tri validé par Nathan : la page Online, les réglages propres au client C#, l’écran tactile et trois lignes sans usage. Aucun réglage actif n’est touché.
- Les 67 autres restent grisées jusqu’à leur étape. Liste et étapes dans [la carte des paramètres](settings-parity.md#étape-prévue-pour-chaque-ligne).
- 829 tests réussis, 14 ignorés, Clippy strict et format validés. Panneau non revu en capture.
- Skins d’osu!lazer validés par Nathan.

## 4.2 · Recherche Ctrl+K · 25 décembre 2026

> Auteur : claude

- Recherche portée depuis l’aperçu validé. Ctrl+K, Ctrl+Maj+P ou le champ de la barre du haut. Écrans, beatmaps, réglages et commandes au clavier, textes en anglais et en français.
- `client/src/finder` cherche, classe et dessine. `settings/find.rs` recense les réglages : un test compare cette table à ce que chaque page affiche. `desktop/src/commands` répond aux commandes.
- Un réglage s’ouvre à sa place, surligné un instant. Une commande indisponible donne sa raison. Une suppression demande Entrée deux fois. Les derniers choix sont gardés dans le profil.
- `/bpm` et `/rate` s’appliquent avec Entrée, sans fenêtre de validation. Les anciens noms de rechange exacts (`/compare`, `/profile compare`…) sont remplacés par la recherche par mots.
- `kit::Field` écrit dans la police de Ritsu et place le curseur sur ses propres lettres. Corrigé au passage : un clic sous le milieu du texte envoyait le curseur à la fin.
- Limites : en pause standard, seuls les réglages sont proposés. La pause de Taiko, Catch et Mania n’ouvre pas la recherche. Noms de réglages et certains messages d’erreur en anglais.
- Capturé avec `--self-test-find` : Vulkan en 1920 × 1080 (anglais et français), DX11 en 1024 × 768. Comparé à l’œil avec l’aperçu. Sur 424 difficultés, l’ouverture et chaque recherche prennent moins de 4 ms, une image 0,7 à 1,5 ms en médiane (RTX 3060 portable).
- 829 tests réussis, 14 ignorés, Clippy strict et format validés. Validé par Nathan le 25 décembre 2026. Commandes des autres modes et pause vues seulement en test sans fenêtre.

## 4.2 · Skins d’osu!lazer · 25 décembre 2026

> Auteur : claude

- Les skins du dossier osu!lazer lié sont dans Appearance et dans le Skin Workshop. `Ritsu.Lazer.exe --skins` lit la classe `Skin` du realm en lecture seule. `lazer/skins.rs` écrit une fiche `.lazerskin` par skin dans `lazer-skins/` du profil.
- `SkinArchive` ouvre une fiche comme un dossier ou un `.osk` : chargement, atelier et export passent par le même code. Une empreinte invalide n’est jamais transformée en chemin.
- Une fiche garde le même nom de fichier quand le skin est renommé dans osu!lazer : le choix, l’épingle et les retouches restent. Délier osu!lazer retire les fiches, sauf celle du skin en cours.
- Non listés : skins intégrés, copies retouchées d’Argon ou de Triangles, skins sans image ni son.
- Republier le lecteur avec l’exécutable. Avec un ancien lecteur, les maps se lisent et une notification signale que les skins n’ont pas été listés.
- Vérifié sur le realm de Nathan : quatre skins chargés, WhiteCat 1.0 compris (1 538 fichiers), fichier `client.realm` identique avant et après la lecture. `tools/realm-check` couvre la lecture sur les bases synthétiques.
- 788 tests réussis, 14 ignorés, Clippy strict et format validés. Pas encore vu dans la vraie fenêtre : la liste ouverte et une partie avec un de ces skins. DX11 non revu.

## 4.2 · Icône Play et message de skin · 25 décembre 2026

> Auteur : claude

- Bouton Play : cercle avec un 1 (`drawing::CIRCLED_ONE`) à la place du logo, même taille que les autres icônes. Demande de Nathan. `assets/menu/logo.png` n’est plus affiché.
- Skin choisi introuvable : le message nomme le skin et le dossier, sans le texte de Windows.
- Menu et barre du haut validés par Nathan. Guides `ritsu-framework` et `ritsu-ui` complétés, exemple du guide recompilé.
- Menu capturé sous Vulkan en 1600 × 900, boutons côte à côte et empilés. DX11 non revu.
- 781 tests réussis, 14 ignorés, Clippy strict et format validés.

## 4.2 · Skins et comparaison avec la 3.16 · 25 décembre 2026

> Auteur : claude

- Le changement de skin fonctionnait encore, avec Argon, WhiteCat et les modes standard, Taiko et Mania. Dans le profil de Nathan, le skin choisi avait été déplacé et la liste ne contenait plus qu’un autre skin.
- Appearance propose **Add my osu!stable skins** tant que les skins de l’installation osu!stable détectée ne sont pas dans la liste. Seuls les chemins sont enregistrés, le skin actif ne change pas.
- Un skin illisible ou disparu est nommé, avec la raison. Dans les réglages, le message s’affiche sous Current skin et le skin actif reste en place.
- Cinq symboles absents de la police des anciens écrans (flèches, triangles) s’affichaient en carrés, déjà en 3.16. Remplacés, avec un test.
- Comparaison avec `codex/mvp-3.16` : chaque écran garde au moins un accès. 11 tests de 3.16 n’existent plus sous le même nom, surtout ceux du menu, de la barre et des notifications refaits. 94 lignes grisées dans les réglages contre 96 : langue et maintien pour quitter ont été portés, aucune ligne active n’a été perdue.
- Anciens écrans revus en capture (Vulkan, 1280 × 720) : réglages, pause, échec, mods, résultats, Ranked, file, collections, catalogue, assistant. `--self-test-select` ignore désormais la vraie souris.
- 781 tests réussis, 14 ignorés, Clippy strict et format validés.
- Non fait : lire les skins stockés par osu!lazer. DX11 et les ateliers non revus.

## 4.2 · Netteté et icônes · 25 décembre 2026

> Auteur : claude

- Texte : les bords des lettres étaient trop éclaircis (`Color32::from_white_alpha` attend une lumière linéaire). La couverture est maintenant posée telle quelle.
- Icônes : `ui::drawing` dessine chaque icône une seule fois, dans l’atlas du texte, avec les traits droits posés sur des pixels entiers. `Drawing::line` au trait, `Drawing::full` rempli, `cut` pour les creux.
- Nouvelles icônes pleines, tracés Lucide (ISC) adaptés. Validées par Nathan le 25 décembre 2026.
- 777 tests réussis, 14 ignorés, Clippy strict et format validés. Menu capturé en 1600 × 900. La barre a été vue en 1920 × 1080 sur l’accueil et le lecteur, avant la retouche de la loupe et de Taiko. DX11 et 1024 × 768 non revus.
- À examiner : `--self-test-menu` a débordé de la pile une fois avec une version compilée sans optimisation. La version normale passe.

## 4.2 · Sons de l’interface · 25 décembre 2026

> Auteur : claude

- 43 sons créés pour Ritsu, calculés au démarrage dans `framework/src/voices.rs` : aucun fichier audio, aucun son d’osu!. Leurs notes viennent toutes de la gamme japonaise ritsu (ré, mi, sol, la, si). Les moments où ils se jouent et leurs niveaux suivent le client C#, un peu plus bas pour les plus longs.
- Tout ce qui se clique répond au survol et au clic, y compris les anciens écrans : `ui::cue::take` lit une fois par image ce qui se trouve sous le pointeur. Un composant demande un autre son avec `cue::voice`, un écran avec `cue::play`. Les ouvertures et fermetures sont comparées d’une image à l’autre dans `client/src/cues.rs`, quel que soit le raccourci ou le bouton utilisé.
- Survol, clic, interrupteurs, onglets, listes, menus, curseurs, champs de texte, panneaux, écrans, question pour quitter, Échap maintenu, notifications, choix d’une map, d’une difficulté ou d’un groupe, map au hasard, lancement. Le logo bat avec la musique sous le pointeur.
- Un son par mode de jeu. La musique baisse à 25 % et perd ses aigus pendant 0,5 s, 0,75 s pour mania.
- Ils suivent le volume **Effects**. Pendant une partie, seul le bruit des volumes reste.
- Réuni avec le Song Select 4.0 sur `claude/4.3-son-song-select` : boutons du bas, onglets, favori, graphique, mêmes mods, menus, groupes et map au hasard ont leur son. Une map sélectionnée sans le joueur (filtre, changement de mode, fin du morceau) reste muette. La molette y règle le volume hors de la liste des maps et des scores.
- Ouverture et fermeture de Ritsu, résultats selon la note (SS, S et A, B et C, D et échec), puis nouveau record 1,1 s après, dans les quatre modes. L’écran de résultats Rust est fixe : les sons du compteur C# ne sont pas repris. Animations réduites : pas de son de fermeture, la fenêtre part tout de suite.
- Son de miss : huit pistes et l’ancien dans Settings › Debug › Miss sound (`Settings::miss_sound`). Provisoire, à retirer avec `voices/misses.rs` et `Cue::Miss` une fois le choix de Nathan fait. Un clic joue le son, Apply le garde, sans relancer la map. Seulement en osu!standard, et quand le skin n’a pas de `combobreak`.
- `Cue::Shutter` est prêt mais relié à rien : le client Rust ne prend pas encore de capture d’écran.
- Vu en vraie fenêtre, muet : ouverture, résultats et son de miss (avec WhiteCat 1.0) arrivent à la sortie audio. La fermeture est vérifiée par des tests seulement. Rien n’a été écouté.
- Pas repris du C# : intro animée, déplacement d’un élément, scores du classement.
- `RITSU_SOUNDS=<dossier>` avec le test ignoré `write_every_sound` écrit chaque son en WAV.
- Contrôlés par des tests et des mesures (niveau, crête, durée, note), jamais à l’oreille. Dans la vraie fenêtre, `--self-test-bar` demande les bons sons aux bons moments, et préparer une image prend 0,2 à 1,3 ms en médiane (Vulkan, 1280 × 720, RTX 3060 portable).
- 928 tests réussis, 15 ignorés, Clippy strict et format validés. Une partie des tests a été écrite après le code.

## 4.2 · Son · 25 décembre 2026

> Auteur : claude

Gestion du volume et de la musique reprise du client C# (`VolumeOverlay`, `VolumeMeter`, `MusicController`, `PlayerLoader`, `FailAnimationContainer`).

- Quatre cadrans : général, musique, effets, hitsounds. Chacun a sa sourdine. Ils remplacent la bulle de volume. Mêmes règles que le C# : premier cran pour afficher, pas de 1 % qui accélère, disparition après une seconde, 200 pixels pour toute la course au glisser.
- Les hitsounds passent par le volume des effets. Un changement s’applique aussi aux sons déjà lancés, et les volumes des paramètres s’entendent avant **Apply**.
- Pendant le chargement d’une map, le morceau continue, étouffé, puis s’éteint. Un échec divise la musique par deux, retire ses aigus et la ralentit jusqu’à l’arrêt. Le son d’échec du skin est joué s’il existe.
- Une boîte de dialogue ou une recherche sans résultat étouffe la musique un moment. Les morceaux s’enchaînent en fondu, et la musique revient lentement après une partie.
- Une carte prévient une fois quand la musique d’une map serait inaudible. Son bouton enlève la sourdine et remet au moins 50 %.
- Nouveaux profils : 60 % partout, 25 % hors focus. Un ancien fichier sans l’un de ces réglages garde 100 %.
- Le bruit du cadran est synthétisé par Ritsu, pas repris d’osu!. Les autres sons de l’interface ont leur section, au-dessus.
- `framework` : `mixer` (volumes, fondus), `shape` (filtres, entrées et sorties), `preview`. `client/src/volume` dessine les cadrans, `desktop/src/volume.rs` lit la molette et enregistre.
- Capturé avec `--self-test-bar` : Vulkan en 1920 × 1080 en français, DX11 en 1024 × 768 en anglais. Préparer une image avec les cadrans prend 1,5 à 2 ms en médiane (RTX 3060 portable). La carte de silence a été vue sur l’écran de chargement. Fondus et filtres contrôlés sur les échantillons par des tests, jamais à l’oreille.
- 853 tests réussis, 14 ignorés, Clippy strict et format validés. Une partie des tests a été écrite après le code.

## 4.2 · Barre du haut · 25 décembre 2026

> Auteur : claude

- Barre 4.0 portée depuis l’aperçu validé, commune au menu, à Song Select et au catalogue : modes de jeu, champ de recherche, musique, horloge, notifications, profil. Textes en anglais et en français. Le champ ouvre la palette de commandes actuelle, la recherche globale reste à porter.
- Musique : couverture, position, morceau précédent et suivant, lecture aléatoire, playlist avec recherche et collection, volume et sourdine.
- Notifications : ce qui demande une action, ce qui est en cours, ce qui est fini. Téléchargements avec avancement, annulation et nouvel essai. Au démarrage, la relecture des maps déjà présentes n’est plus annoncée.
- Clic droit sur le profil : profils, nouveau profil, Ranked local. Alt+haut et Alt+bas règlent le volume, Ctrl+F4 coupe le son (voir la section Son).
- `client/src/topbar`, `media` et `notices` contiennent la barre. `desktop` garde le réseau, les fichiers et le volume. Réglage `bar` (horloge, lecture aléatoire, playlist), les anciens profils se chargent.
- Corrigé au passage : un premier import pouvait afficher une fausse erreur quand le dossier des téléchargements était encore vide.
- Pas repris : bouton d’aide « ? », conseil de décalage audio dans les notifications. Library n’étant pas portée, les actions mènent à Song Select.
- Capturé avec `--self-test-bar` : Vulkan et DX11 en 1920 × 1080, Vulkan en 1024 × 768, français et anglais. Comparé à l’œil avec l’aperçu. Préparer une image prend 0,2 à 1,4 ms en médiane, 2,3 ms au plus pour 99 % des images (RTX 3060 portable, Vulkan, 1920 × 1080).
- 772 tests réussis, 14 ignorés, Clippy strict et format validés. Une partie des tests a été écrite après le code.
- Pas encore essayé à la main : souris, son audible, vrai téléchargement avec avancement et annulation. Les autres affichages de l’horloge ne sont vus qu’en test sans fenêtre. Validé par Nathan le 25 décembre 2026.

## 4.2 · Langues · 24 décembre 2026

> Auteur : claude

- Nouvelle crate `ritsu-lang` : un fichier par langue dans `crates/lang/texts`, l’anglais en secours pour chaque texte manquant. Déposer un fichier suffit pour ajouter une langue dont la règle de pluriel est déjà connue.
- Réglage `language`, dans Settings → General → Language. Anglais par défaut, y compris pour les anciens profils. Un code inconnu affiche l’anglais. La langue de Windows n’est pas lue.
- Seul le menu principal est traduit, en français. Le reste de l’interface garde ses textes anglais dans le code, à sortir au portage de chaque écran.
- Traductions écrites pour Ritsu, aucune reprise d’osu!lazer. Tutoiement, choix de Nathan. Noms d’écrans traduits à confirmer.
- 726 tests réussis, 14 ignorés, Clippy strict et format validés. Menu capturé en français sous Vulkan, en 1920 × 1080 et 1024 × 768.
- Non vérifié : polices pour le coréen et le chinois, langues de droite à gauche. Les nombres gardent le point décimal et les touches leur nom anglais.

## 4.2 · Menu principal · 24 décembre 2026

> Auteur : claude

- Premier écran 4.0 porté depuis l’aperçu validé. La barre du haut et la recherche gardent leur ancien aspect et restent à porter.
- Logo seul, boutons, Create, dispositions Side by side et Stacked, cartes Continue et Play queue, bibliothèque vide, astuces, question de sortie, trajet du logo vers Song Select.
- `client/src/menu/` contient l’écran, `desktop/src/home.rs` ses données. `framework` gagne `spectrum`, `ui::drawing` et le menu contextuel `kit::Menu`. `core::pulse` donne le temps et les refrains d’une map.
- Une partie quittée ou ratée est notée dans `last-attempt.json` du profil. Le menu montre la plus récente entre elle et l’historique standard. Un fichier abîmé est ignoré, jamais supprimé avant la tentative suivante.
- Sur le menu, un morceau qui se termine laisse la place au suivant et la molette seule règle le volume.
- Nouveaux réglages `menu_stacked` et `exit_hold_ms` (0 à 500 ms). Les anciens profils se chargent. Une touche déjà choisie par le joueur garde la priorité sur L, C, E et R.
- Pas repris : choix de la source du fond, fonds saisonniers, séquence d’introduction, Show in Library, pourcentage des téléchargements dans la question de sortie, parties des autres modes dans Continue. Library ouvre l’écran Collections actuel.
- Capturé avec `--self-test-menu`, son coupé, bibliothèque lazer réelle et profil temporaire : Vulkan et DX11 en 1920 × 1080, Vulkan en 1024 × 768. Comparé à l’œil avec l’aperçu. Préparer une image prend 0,5 à 1,7 ms en médiane, 2,8 ms au plus pour 99 % des images hors changement d’écran (RTX 3060 portable).
- Validé par Nathan le 24 décembre 2026. Méthode et exemples dans le skill [ritsu-framework](../.agents/skills/ritsu-framework/references/ecran-4.0.md).
- 711 tests réussis, 14 ignorés, Clippy strict et format validés.
- Pas encore essayé à la main : souris, son audible, molette, refrain et fermeture de la vraie fenêtre. Ces cas sont couverts par des tests sans fenêtre.

## 4.1 · Composants communs · 24 décembre 2026

> Auteur : claude

- Le code visuel sans donnée de jeu quitte client pour `framework/src/ui` : layout, panel, text, controls, paint, motion. `client/src/theme.rs` ne garde que le terrain de jeu.
- `Panel` dessine toutes les surfaces : coins par angle, inclinaison, dégradé à quatre repères, image recadrée, contour intérieur ou extérieur, ombre. Triangles à bord adouci, sans shader propre à un moteur. Les plaques inclinées existantes passent aussi par lui.
- Galerie : `cargo run --release -p ritsu-client --example gallery`. Vulkan et Direct3D 11 donnent la même image à 1280 × 800, écart maximal de 3 sur 255 par canal (RTX 3060 portable).
- `Label` dessine le texte avec Nunito et Noto Sans JP, intégrées à l’exécutable. `cosmic-text` 0.19 met en forme, choisit la graisse et la police de secours. egui 0.31 ne règle pas la graisse d’une police variable et `parley` 0.14 n’a pas été essayé. Glyphes posés au pixel dans des textures de 1024 px, lignes gardées d’une image à l’autre. Mesure sur ce PC : 3 ms pour la première ligne, polices comprises, puis environ 0,08 ms par nouvelle ligne et 0,01 ms par ligne connue.
- Pour une écriture absente des deux polices (coréen, symboles, emoji), les polices de Windows sont lues au premier besoin.
- Aucun écran du jeu n’est refait, ils gardent leur police. Les composants sont prêts pour le menu (4.2).
- `press` réunit le survol, le clic sur la forme visible, l’anneau de focus au clavier et Échap, qui ferme un seul élément à la fois.
- « Reduce animations » (Settings › Menus, désactivé par défaut) supprime les mouvements et fondus de l’interface actuelle et des nouveaux composants. Le jeu lui-même n’est pas concerné. Le réglage d’animation de Windows n’est pas lu.
- `kit` fournit bouton, choix visibles, liste déroulante, longue liste, interrupteur, curseur avec nombre à taper, intervalle et infobulle. `map_panel` dessine sets, difficultés et groupes en Slanted et Classic. Aucun n’est encore utilisé par un écran du jeu.
- Tests sans fenêtre pour la souris et le clavier. Galerie capturée sous Vulkan et DX11 à 1280 × 800, écart de 4 sur 255 au plus. Pas encore essayé à la main ni avec un lecteur d’écran.

## Retours Song Select · 24 décembre 2026

- Le groupe de la difficulté sélectionnée reste ouvert. Settings → Menus → Expand all groups in Song Select rétablit l’affichage complet. Le tri ou regroupement par difficulté affiche directement les difficultés. Les cartes Lazer visibles utilisent aussi le cache de miniatures.
- Dans Ranking, Current profile affiche le profil actif et All profiles le meilleur score de chaque profil local. Global reste indisponible hors ligne.
- La recherche de beatmaps reste dans la barre supérieure. Depuis Home, Workshop (W) ouvre Skin Workshop (W ou S) et Interface Workshop (I). Play conserve Solo et Retour. Les raccourcis du menu passent en infobulle.
- Le changement de mode conserve la piste si le chemin audio reste identique. Pendant le recalcul, les anciennes lignes sont temporairement en lecture seule. Le décodage prend aussi en charge MP4/AAC et FLAC.
- Cliquer sur Skip intro ou utiliser Ctrl+Entrée pour les longs départs. Skip break respecte les préférences de confirmation. Les intervalles vides de 10 s ou plus entre objets complètent les pauses déclarées. Le curseur suit le pointeur pendant la transition vers la simulation.
- Vérification interactive à faire sur les quatre modes. Guide de développement [ritsu-framework](../.agents/skills/ritsu-framework/SKILL.md).

## 3.16 · Fin de portage du MVP local

- Settings → Library → Import files accepte plusieurs .osu, .osz, .osk, .osr et .orr. Fermer Settings pour ouvrir les fichiers. Même file que le glisser-déposer, replays après les autres fichiers. Quitter une lecture pour traiter la suivante.
- Settings → Menus règle la visibilité initiale des conversions. Les filtres explicites de Song Select et les mods Mania exigeant une conversion restent prioritaires. Dans la palette, `/hide` masque la difficulté sélectionnée pour ce profil et ce mode. `/restore maps` ou Maintenance réaffiche toutes les difficultés du profil. La file, les collections et les fichiers source restent intacts.
- Settings → Gameplay permet de demander une seconde activation de Retry ou Quit dans le menu après 60 secondes de map depuis le premier objet. Fenêtre de 5 secondes. Désactivé par défaut. Les raccourcis directs restent immédiats.
- Durant une pause musicale déclarée, cliquer sur Skip break ou appuyer sur Ctrl + Entrée. Confirmer dans les 2,5 secondes sauf si la confirmation simple est activée. Par défaut, garder deux secondes de reprise adaptées à la vitesse et exiger plus de deux secondes de gain. Le saut direct vise la fin de la pause. Réservé au jeu hors replay, avec un intervalle sans objet et au moins 300 ms avant le prochain objet. La relecture garde le temps original de la map.
- Settings → Local profiles → Local profile playtime method choisit la longueur jouable ou la durée hors pauses. Profile → Statistics → Calculate playtime vérifie les fichiers accessibles, tient compte de la vitesse constante et signale les scores impossibles à résoudre. Estimation de la durée des maps enregistrées, indépendante du temps réel passé en pause, des retries ou des sauts.

[Inventaire C# et parcours de validation](audit-mvp-316.md)

## 3.15 · Intégrations et ateliers

- Dans la palette, `/recommend` propose des difficultés standard non jouées proches du niveau moyen des parties du profil. Depuis le catalogue, « Look for similar » ouvre BoBERT avec l’identifiant public de la difficulté sélectionnée.
- Le catalogue partage le choix de source, de contenus explicites et de vidéo avec Library. La sélection multiple est limitée à la page. Les téléchargements se suivent, la fermeture ou une erreur interrompt la suite. Les vidéos sont stockées sans lecture.
- Settings → Twitch active la lecture anonyme d’un canal. Après application, Tab → Twitch requests permet de valider, écarter ou chercher les demandes. Aucun téléchargement automatique, compte, réponse ou jeton.
- Éditeur → Mapperatorinator propose une installation locale sur demande avec Python 3.10, la génération CPU dans les quatre modes et l’import du résultat OSZ. Le téléchargement de modèles est à autoriser pour la génération concernée. Les dépendances amont sont exécutées sans isolation système ni épinglage des empreintes. GPU et presets locaux restent à porter.
- Maintenance restaure les références de skins masquées et recalcule à la demande les statistiques des quatre modes dans `statistics-report.json` sous le profil. Les scores et les dossiers liés restent intacts.
- Skin Workshop → Sources enregistre et recharge des versions nommées par skin. Elles dépendent des fichiers source. Save applique le brouillon. Interface Workshop → Results permet de positionner, dimensionner ou masquer le titre, les jugements, la précision et les performances. Les actions de navigation restent accessibles.
- Validation hors ligne. Connexion Twitch, téléchargements réels, installation Python, inférence et rendu en jeu restent à vérifier.

## 3.14.5 · Jeu et outils multimodes

- Taiko, Catch et Mania partagent un HUD, la pause, les contrôles de replay et des réglages en pause. Échap suspend la partie. Ctrl + O ouvre le panneau en pause. En replay, les touches virgule et point parcourent les événements.
- Depuis Ctrl + Maj + P, `/bpm 180` utilise le tempo de la section choisie. Dans les trois modes supplémentaires, `/rate 1.17` choisit directement la vitesse de jeu. Le BPM cible arrondit la vitesse au centième entre 0,50× et 2,00×. `--keep-ar` reste réservé au standard. Le menu garde son aperçu musical habituel.
- À vitesse personnalisée, l’export des trois modes supplémentaires utilise le bloc lazer `speed_change`. ORR conserve ce bloc sans évolution de format. Les temps entrants sont arrondis à la milliseconde lors de l’écriture OSR. Tests synthétiques locaux avec DT, HT et NC, dont relecture directe ORR en standard et décompression puis import sur les autres modes. Les mods sans représentation externe comme Swap Taiko restent locaux. Compatibilité externe à contrôler.
- Dans ces modes, `/mods save Entraînement`, `/mods load`, `/mods delete`, `/mods import` et `/mods export` gèrent les presets locaux avec leur vitesse. `/simulate 98 1` détaille les jugements estimés. Un troisième argument fixe le combo en Taiko et Catch. `/nochoke` estime les PP sans miss pour un score terminé dont la difficulté est disponible. `/import replay` permet de choisir un dossier de profil Ritsu et de copier les replays locaux du mode actif après contrôle du format et des doublons. Utiliser une source de confiance.
- Settings propose les règles de profil standard, les options de PP, le transfert JSON des presets standard, la séparation stéréo des frappes et la taille et la position de l’interface sur chaque axe. [Détails et limites](settings-parity.md).

### Plan global du MVP

| Lot | Couverture locale | Suite |
|---|---|---|
| 3.8 et 3.9 | Imports, données de partie, standard, Modosu, calculateur, replays | Vérifier les écarts sur cas réels et transformations complexes |
| 3.10 et 3.14 | Quatre modes jouables, sélection, conversions, files, collections, Ranked, résultats, PP, commandes, sessions | Comparer les jugements, le timing et les replays sur les mêmes maps. Finaliser les options communes et les cas spécifiques aux modes |
| 3.11 | Éditeur standard et ateliers locaux | Élargir les écrans de l’Interface Workshop et les outils d’édition |
| 3.12 et 3.13 | Bibliothèque, profils et statistiques | Compléter les parcours locaux et la maintenance |
| 3.15 | Recommandations, catalogue par lot, Twitch anonyme, génération CPU, statistiques et ateliers | Tester les services sur demande et comparer les parcours C# en jeu |
| 3.16 | Inventaire local, imports, conversions, masquage, temps de jeu, confirmation et sauts | Recette interactive des quatre modes et des données après redémarrage, puis finition Stable et Lazer |

Les numéros de phase ont évolué depuis le plan initial. La 3.12 locale ne clôt pas le lot intégrations. Aucun benchmark dans cette phase.

## 3.14.4 · Outils locaux dans les quatre modes

- Sessions par profil avec filtres de conversion et colonnes Mania, recherche et restauration du mode. Le formulaire de BPM vérifie la source et les mods au moment de valider.
- Speedruns par mode avec lecture asynchrone des PP natifs, règles d’exclusion et sauvegarde du chronomètre. Le rang est une estimation locale.
- Palette sur la sélection visible, attributs, graphes de difficulté, estimations, historique, épingles et comparaisons. Les rapports d’historique à la demande peuvent bloquer sur une grande bibliothèque. Hors standard, les commandes de simulation affichent un rapport simplifié. La simulation complète, les presets de mods nommés, `/nochoke` et l’import de dossier JSON restent propres au standard.
- [Réglages et écarts connus](settings-parity.md). Pas de benchmark demandé. Validation visuelle et comparaison manuelle C# ouvertes.

## 3.14.3 · Résultats et performances multimodes

Écran commun de résultats taiko, catch et mania, jugements, précision, combo, grade, étoiles et estimation de PP selon disponibilité. Relecture de tentative depuis le profil actif et le classement local. La file, les collections et le précédent record sont reliés à la difficulté lorsque la sélection correspond au mode et au contenu joués.

Les profils natifs calculent leurs totaux pondérés et permettent d’exclure ou de réintégrer des scores, maps et sets identifiés. Le recalcul vérifie le contenu et rejoue les entrées, avec aperçu avant validation. Les fichiers `profile-pp-*-v1.json` gardent les modifications locales. Les transferts interprofils restent standard. Pas d’histogramme temporel natif ni d’export Taiko Swap vers OSR/ORR. La parité exhaustive C# reste à établir.

Direct3D 11 est disponible à titre expérimental sous Windows MSVC, y compris dans le comparateur de rendu. Voir [rendu](rendering.md).

## 3.14.2 · Bibliothèque et Ranked local multimodes

La file, les playlists et les collections utilisent l’identité du fichier source. Une conversion partage donc son entrée avec la difficulté standard. Le mode de jeu est choisi à la lecture. Les profils et historiques de scores restent distincts. Les résultats d’une recherche catalogue précédente ne remplacent pas ceux du nouveau mode. Les archives avec un dossier englobant utilisent la même extraction contrôlée dans le catalogue et en import local.

Le cache local par profil conserve les attributs numériques, le nombre d’objets, la durée et les touches. Chaque mode supplémentaire a son fichier de 65 536 entrées maximum, de 152 octets chacune. La clé inclut la version, le contenu de la difficulté, le mode, la conversion et les mods. Le client relit les fichiers sources et l’historique à chaque reconstruction. Les entrées invalides sont recalculées. Le cache ne contient aucun score.

Le classement compare les profils locaux. Une difficulté absente de l’index affiche son identifiant abrégé. Le lancement direct d’un replay depuis le classement reste réservé au standard. Le catalogue est testé sur des réponses simulées. La parité complète avec le client C# reste à vérifier.

## 3.14.1 · Song Select multimode

- Stable et Lazer partagent la recherche, les tris, les favoris et le lancement. Les modes supplémentaires utilisent un index temporaire qui conserve la source de chaque difficulté. Les conversions standard gardent le favori du fichier source.
- Chaque changement de mode ou de mods reconstruit cet index en arrière-plan. Les résultats obsolètes sont ignorés. Les mods sont retenus par mode pendant la session. En mania, les mods de touches et Dual Stages limitent la liste aux conversions.
- La lecture Realm reste dans tools/lazer du dépôt Rust. Le lecteur partage les métadonnées et le fond de chaque difficulté. Les données de jeu et records restent distincts par mode et profil.
- Les limites de la première version sur les panneaux et le cache sont traitées en 3.14.2.

## 3.13 · Profils locaux avancés

- Page de profil avec avatar, bannière recadrable, ordre persistant des profils, statistiques, historique, maîtrise et comparaison sur les quatre modes. Les historiques natifs n’ont pas tous les champs du standard.
- Speedruns standard à objectif de PP ou de rang estimé. Courbes de novembre 2026 de LocalPriorityPolicy.Profiles pour les quatre modes. Le rang reste une estimation hors ligne.
- Gestion standard des exclusions et règles de PP, recalcul manuel par lot avec le calculateur actuel, transfert confirmé avec sauvegardes. Aucun recalcul automatique lors de l’ouverture. Pas de calculateur historique ni de total pondéré natif pour les modes secondaires.

## 3.12 · Commandes et sessions

Palette locale, simulation standard, rapports du profil, sessions standard par profil, BPM cible, raccourcis des menus, suggestions, dossiers repliables, navigation vers les maps et gestion de la file depuis scores et résultats. Alt + molette change le volume du client. Voir le README pour les commandes et raccourcis.

Les commandes restent locales. Les recommandations utilisent les étoiles disponibles et le calcul sans miss reste une approximation. Les profils de jeu Taiko, Catch et Mania ont encore leurs écrans dédiés. La palette n’est pas disponible en partie.

## 3.11 · Éditeur standard et ateliers locaux

- Création depuis un audio ou copie d’une difficulté UTF-8. Métadonnées, difficulté, tempo, timeline, cercles, sliders et spinners, historique, test isolé et export OSZ. Les sliders utilisent un aperçu polygonal. Les autres modes, les storyboards et les échantillons personnalisés restent hors de cet éditeur.
- Skin Workshop étend l’export Legacy aux images, animations à cadence globale, polices et sons. Les transformations HUD restent locales.
- Interface Workshop ajoute calques, ancrages, origines, guides, historique, aperçu et transfert JSON. L’édition porte sur Song Select. Les résultats, le mélange des versions par composant et les images personnalisées restent à porter.

## 3.10.3 · Mania local

Intégration locale de `f51d3ae` avec le lecteur lazer commun et les entrées clavier sur 32 bits. Voir [Mania](mania.md).

## 3.10.2 · Catch local

Depuis la barre Lazer, les modes Stable ou les options du Song Select, ouvrir osu!catch. La sélection, le chargement, la recherche, la préécoute, les raccourcis de lecture et les historiques utilisent le sélecteur commun de Taiko et Catch. Le lecteur lazer fourni dans le dossier lazer voisin de l’exécutable doit prendre en charge --catch. Les dossiers locaux, OSZ, difficultés natives et conversions standard sont utilisables hors ligne.

- Z et X ou flèches gauche et droite pour se déplacer. Maj gauche, Maj droite ou clic gauche pour accélérer. Les six touches clavier sont réaffectables par profil. Sous Windows, les changements d’état sont horodatés sur le temps audio. Le repli egui utilise le temps de rendu.
- Fruits, gouttes, petites gouttes, bananes, dash, hyperdash, vie, échec, rang, précision, score, étoiles et estimation locale de PP. NF, EZ, HT, HR, SD, PF, DT, NC, HD, FL et MR. Espace pour la pause et Échap pour revenir.
- Historique séparé dans catch-v1 du profil actif. Les fichiers .rct gardent les changements d’état et les positions. Les transferts OSR et ORR utilisent la position horizontale et le dash, avec temps arrondis à la milliseconde. Pendant la lecture les flèches déplacent de cinq secondes. Aucune inscription des lectures dans les classements.
- Validation du 23 décembre 2026 sur profils temporaires. 19 difficultés natives × 12 variantes et 359 conversions standard sous NF. Les relectures à cadence différente reproduisent les jugements, score, combo et PP éventuels du moteur Rust. Les 276 contrôles Taiko sont également passés. La validation de l’interface et des touches physiques, les échanges avec des clients tiers et la parité C# restent ouverts. Le calibrage de la vie, la recharge immédiate EZ, les effets HD/FL et les visuels sont des approximations du MVP.

## 3.10.1 · Taiko local

Depuis la barre Lazer, le sélecteur de modes Stable ou les options du Song Select, ouvrir osu!taiko. Rechercher une difficulté native ou une conversion standard. Les sources sont le dossier local, les imports OSZ et la bibliothèque lazer liée (lecteur mis à jour dans le sous-dossier lazer de la Release). Les sources liées sont lues directement. Le catalogue distant reste centré sur standard.

- D et K jouent le bord bleu, F et J le centre rouge. Les quatre boutons du sélecteur permettent de réaffecter les touches par profil. Espace met en pause et Échap revient à la sélection. Les entrées Windows sont horodatées sur le temps audio. Le repli egui reste dépendant du rendu.
- Les notes doubles, roulements et crescendos participent au jeu. Le moteur gère la vie, les échecs, les jugements, le combo, le score, les étoiles et les PP locaux. Mods disponibles NF, EZ, HR, HD, SD, PF, DT, HT, NC, FL et Swap. Les mods incompatibles s’excluent. Le rendu HD et FL est approximatif, NC utilise le changement de vitesse audio.
- Chaque partie terminée est enregistrée dans taiko-v1/<identité de la difficulté>/ du profil actif. Le fichier .rtk contient le résultat et les pressions et relâchements à précision complète. L’historique sépare les échecs et privilégie les meilleurs scores. Les PP sont estimés par rosu-pp sur les parties réussies. Les statistiques standard et le Ranked standard restent séparés.
- Watch relit une partie sans la soumettre au profil. Les flèches gauche et droite déplacent la lecture de cinq secondes. Les transferts OSR et ORR utilisent quatre bits distincts et des temps arrondis à la milliseconde. Swap reste local. Les paramètres de mods personnalisés des replays externes ne sont pas pris en charge.
- Tests sur profils temporaires le 23 décembre 2026. Sur 23 difficultés natives liées, 276 simulations avec et sans mods produisent des jugements et des PP, puis les mêmes scores, misses et PP après enregistrement et relecture. Le test de capture Windows passe sous DX12. Un essai Vulkan a perdu le périphérique GPU. La parité numérique C#, les replays de clients tiers et la jouabilité au clavier physique restent à contrôler. Les roulements superposés sont traités séquentiellement. Les visuels et sons du skin Taiko restent à approfondir.

## 3.9.6 · Scores imparfaits et Modosu

Les [tests de PP](../tools/ratings-parity/README.md) comparent un miss et un grand tick manqué à demi-combo. Les [tests de géométrie](../tools/modosu-parity/README.md) couvrent huit variantes synthétiques. Les nouvelles configurations utilisent les transformations v2 pour SA, SOT et CG. Les configurations v1 restent lisibles avec leur comportement historique.

## 3.9.5 · Calculateur local osu!standard

Le fork de rosu-pp utilise les formules de difficulté et de performance du client C# 20261109. Le cache a son propre répertoire versionné. Les estimations historiques restent intactes. Les [mesures de parité et de performance](../tools/ratings-parity/README.md) couvrent 359 difficultés, 36 variantes et deux scénarios de score.

## Standard NM · référence feat/mod-badges

Révision C# e38ee37b38, framework Torii 25e68d530, ressources 2a516e45b. Le prototype initial c44f0e4 comptait un seul jugement par objet. Le barème actuel reprend ScoreProcessor, OsuHitWindows, les jugements de sliders et la rotation signée de SpinnerSpinHistory. Les nouveaux scores et replays utilisent le préfixe v2. Les données v1 restent sur disque, sans conversion ni mise en concurrence des deux barèmes.

### Comparaison du score

Depuis la racine, avec le client de référence déjà compilé dans le dépôt voisin en Debug net11.0, exécuter `dotnet run --project tools/reference -- fixtures/pulse.osu fixtures/turns.osu fixtures/warmup.osu`. Le projet accepte aussi la propriété MSBuild RitsuBin. Cet outil de validation séparé utilise les DLL C# locales. L'exécutable Rust ne les charge pas.

Le comparateur C# décode les difficultés et applique les résultats imposés à OsuScoreProcessor. Le test Rust standardised_scores_match_csharp simule les entrées correspondantes et compare les scores et combos maximums à ces valeurs. Chaque cellule donne les points puis le combo.

| Difficulté | Tout réussi, bonus maximum | Premier 100 | Première note ratée | Toutes les fins de sliders ratées |
| --- | --- | --- | --- | --- |
| Pulse | 1 000 320 / 20 | 888 840 / 20 | 801 648 / 19 | 752 054 / 12 |
| Turns | 1 000 000 / 25 | 795 248 / 25 | 680 201 / 24 | 235 628 / 6 |
| Warmup | 1 000 000 / 12 | 847 932 / 12 | 727 665 / 11 | 1 000 000 / 12 |

Douze comparaisons réussies. Warmup ne contient aucun slider. Cette vérification couvre le barème sur ces séquences. Il reste à faire jouer les mêmes mouvements et appuis au client C# pour évaluer son comportement interactif.

### Exécution locale Windows

- Le test graphique Pulse injecte des entrées dans une vraie fenêtre wgpu. Pause, reprise, dix retries puis relecture après reconstruction de l'application dans le même processus. Les deux passages donnent 16 résultats à 300, trois ticks ou répétitions, une fin de slider, 20 de combo et 1 000 070 points. Le spinner réalise ici 70 points de bonus sur les 320 possibles.
- Tests ciblés sur les bornes OD5, le blocage des notes anticipées, les combos et empilements, le second bouton déjà maintenu, le relâchement à 35 et 37 ms de la fin du slider, le changement de direction du spinner et les replays à plusieurs cadences. Les fixtures de relâchement sont synthétiques.
- L'horloge suit la position soumise à rodio. L'exemple du framework a demandé un tampon de 512 échantillons, soit 10,67 ms à 48 kHz. Un essai sur 120 images donne un intervalle p99 de 15,06 ms. Aucune mesure physique clic → son ou clic → pixel.
- La présentation reprend les références Argon en primitives egui. Les captures du jeu montrent les cercles, les indicateurs d'erreur, les sliders, la traînée, le spinner et le détail du résultat. Les polices et effets de lumière restent approximatifs.

### Entrées, santé et skins

- Windows, `cargo run --release -p ritsu-framework --example input_capture` vérifie deux activations du thread Raw Input, sa position initiale et le rétablissement des enregistrements winit à chaque pause. Les tests simulent un blocage de 120 ms et comparent trois frappes de 7 ms traitées ensemble ou séparément. Les six transitions, les jugements, la vie et le score concordent. Les positions sont échantillonnées à la réception.
- Les taux de perte de vie par milliseconde correspondent à OsuHealthProcessor sur Pulse (0,000030517578125), Turns (0,0000457763671875) et Warmup (0,000034332275390625). Le test graphique sans appuis sur Pulse échoue après neuf notes manquées.
- Un dossier de skin legacy externe a été testé en fenêtre sur Pulse, avec relecture à score identique. Un test séparé charge une archive .osk synthétique avec un sous-dossier. La variable RITSU_TEST_SKIN permet de tester un dossier local contenant curseur, cercle et sons. Aucun skin externe n’est fourni.

### Bibliothèques Realm et synchronisation · 23 décembre 2026

- Le lecteur autonome reste en lecture seule. La détection repose sur les propriétés présentes (RealmOnlineAsset, BeatmapSet.OnlineOffset) et sur les fichiers de configuration des clients. Les libellés 52-compatible et 53+ indiquent un ensemble de champs, sans garantir le numéro de version interne ou le dernier client ayant écrit dans la base.
- La bibliothèque propose les dossiers osu, torii et ritsu et leurs redirections storage.ini. Un dossier compatible peut aussi être choisi manuellement. Les fichiers .osu extraits et les imports .osz restent indépendants de Realm.
- Le profil conserve les métadonnées et les empreintes des fichiers dans linked-<clé>.jsonl par chemin canonique de stockage. Le rafraîchissement échoué laisse la liste active intacte. Au redémarrage, la mention Cached indique une lecture de secours. Les fichiers sources doivent rester accessibles. Déconnecter ne supprime pas le cache.
- Référence [FramedBeatmapClock](https://github.com/ppy/osu/blob/2026.1223.1-lazer/osu.Game/Beatmaps/FramedBeatmapClock.cs) et [OffsetCorrectionClock](https://github.com/ppy/osu/blob/2026.1223.1-lazer/osu.Game/Screens/Play/OffsetCorrectionClock.cs). Ritsu soustrait OnlineOffset × vitesse effective à la position audio et aux entrées, en plus de sa calibration locale existante. Les sauts utilisent la conversion inverse. Les frames demeurent en temps de map. Les valeurs sont relues à l’actualisation, sans surveillance de Realm en cours de partie. La simulation commence à zéro. Un saut avant le premier échantillon audio ajoute le silence nécessaire à la vitesse courante.
- Après publication du lecteur, lancer `dotnet run --project tools/realm-check -c Release -- target/release/lazer/Ritsu.Lazer.exe`. Bases synthétiques 52 sans champ, 53 à +20 ms, 54 à −40 ms avec ajout de champ et 55 avec type incompatible. Le refus de la quatrième base est attendu. Les tests Rust couvrent aussi la reprise du cache, les entrées, DT, HT et les sauts de replay. Comparaison audio interactive interclients encore ouverte.

### Liaison avec osu!lazer · contrôles antérieurs

- Sur le dossier Windows de test, 359 difficultés standard visibles indexées et 359 décodées par le moteur. 357 fonds référencés et accessibles. La lecture audio et l’affichage en jeu ont été vérifiés sur une difficulté avec un skin externe. Les autres morceaux n’ont pas tous été joués.
- Le test de liaison vérifie le rafraîchissement, le redémarrage avec la liaison et le retour à la bibliothèque locale. Empreinte de client.realm identique avant et après. Le lecteur fourni utilise Realm .NET 20.1.0, schéma dynamique et accès en lecture seule. La compatibilité avec tous les schémas reste à vérifier.
- Tests de liste virtualisée sur 20 000 difficultés synthétiques, recherche après remplacement à taille égale, lecture de fonds sans extension, contrôle des chemins, échec de liaison et conservation des scores locaux entre dossier extrait et magasin de fichiers.

### Phase 1 · comparaison sur entrées communes

- Le script tools/compare.ps1 compare les événements de la trace Rust à une seconde évaluation par tools/reference/Compare.cs. Les résultats Rust ne sont consultés qu’après la construction des jugements de référence. Les horodatages sont comparés à 0,01 ms près, la vie à 0,0001 près, le score et le combo final à l’unité. Le code de sortie signale aussi les événements manquants.
- Sur Pulse, Turns et Warmup, les cas clean, late, miss et break couvrent 228 jugements. Une première exécution a révélé un bonus de vie attribué à tort à la dernière note. Corrections validées sur ces douze cas. Sur trois difficultés denses de la bibliothèque liée, 8 648 jugements sur traces générées clean concordent après rétablissement de l’arrondi float de LegacyRulesetExtensions sur les vitesses héritées. Les entrées générées peuvent manquer des objets superposés.
- L’adaptateur reproduit le routage en dehors du client interactif. Les blocages de notes, les appuis simultanés, les spinners et les pauses complexes nécessitent une comparaison supplémentaire avec une session C# réelle. Une divergence peut venir de l’adaptateur. Les bonus du spinner sont contrôlés par leur effet cumulé sur le score.
- Avec le jeu au premier plan, le test live a constaté 150 ms de progression pendant 150 ms d’arrêt forcé du rendu. Un essai framework à 120 FPS sans synchronisation verticale a donné un intervalle p99 de 9,23 ms sur 120 images. Aucune mesure physique du délai entre l’entrée et la sortie audio ou vidéo.
- La fenêtre de réglages est accessible en sélection et en pause. Le stylet via curseur OS reste à vérifier sur matériel. La fin de slider peut être validée 36 ms en avance, le son attend maintenant la fin réelle.

## Phase 2 · 2026-12-22

Le framework décrit la scène avec Drawable, Container, Sprite et SpriteText, ancres, dimensions relatives, animations et cache de textures. Le premier adaptateur utilise encore egui sur wgpu. L’en-tête de sélection, les informations de difficulté, le record et les statistiques utilisent cette couche. Le fond de sélection est décodé en tâche de fond avec une seule texture conservée. Les listes, la saisie, les options et le dessin du terrain utilisent encore egui directement.

Les touches se configurent au clic. Ctrl + F11 bascule le graphe en session. Les mesures CPU et Raw Input sont décrites dans le README. Le test live introduit volontairement un blocage de 150 ms.

Le dessin legacy tient mieux compte des dimensions des textures, du rayon et du bord des sliders, du grossissement du curseur et de la traînée. Les effets additifs, certaines animations de la balle et du cercle de suivi, les éléments absents et les réglages de l’atelier peuvent encore différer du C#.

## Clavier et cadence · 2026-12-22

Le profil accepte toujours les anciennes lettres et écrit désormais des codes de touches. La capture utilise les messages de la fenêtre active pendant la réaffectation. Le jeu Windows normalise les codes Raw Input. Certaines touches système peuvent être interceptées. Le plein écran s’applique après création de la fenêtre, pour éviter une surface de 1 280 × 800 malgré un état plein écran positif.

Le test --bench sur RAISE MY SWORD [RAISE MY HOPE] avec WhiteCat en 1 920 × 1 080 a reproduit la chute à environ 350 FPS. Passer la file de présentation de une à deux images n’a pas résolu le problème. Retour à une image. Le client évite désormais de remplir deux fois l’écran derrière un fond opaque, ignore sa texture à 100 % d’assombrissement et précalcule les variantes du skin.

Sur un essai après ces changements, 909–935 FPS puis 415–440 FPS. Le passage coïncide avec une baisse de fréquence mémoire de 6 001 à 810 MHz et une occupation GPU passant de 31–34 % à 96–100 %. Le pilote NVIDIA signalait une limitation thermique pendant les deux phases. Ces mesures locales ne garantissent pas la cadence sur une autre machine ou en jeu manuel. Aucune modification du pilote.

## Profileur local · 2026-12-22

Settings → Debug propose les captures de 30 s, continues ou limitées aux pics. Un rapport HTML autonome et un résumé JSON sont générés en Rust. Les formules des percentiles et des 1 % et 0,1 % low suivent le client C#. Les intervalles mesurés sont ceux de la boucle Rust entre préparations, les pics ne sont donc pas des durées du thread Draw C#. Les métriques GC et allocations managées ne s’appliquent pas. Le format Rust est indépendant du script Python C#.

La chronologie distingue une chute de cadence et un pic isolé. Elle suit notamment la mémoire résidente du processus sous Windows, le nombre et la taille estimée des textures egui, les créations de textures du client, les échantillons audio et, sur option, la température, la charge, les fréquences, la VRAM utilisée et la limitation thermique du GPU NVIDIA 0. Une corrélation seule ne permet pas de conclure à une fuite ou à une cause thermique.

## Limiteur et captures · 2026-12-22

En partie, le mode de précision à 1 000 FPS augmente la durée maximale d’attente active de 300 à 600 µs. Il est facultatif. Un essai isolé avec les durées de travail estimées à partir de la capture a donné 934–939 FPS avec la marge initiale et environ 993 avec la marge étendue. Un test en jeu reste nécessaire pour évaluer la régularité, la consommation et la température.

Les nouvelles captures classent l’image de démarrage d’une partie en Loading. Les anciennes captures incluaient le chargement dans Gameplay, ce qui déformait le maximum et les 1 % low. L’ouverture des profils passe un chemin absolu avec séparateurs Windows à l’Explorateur.

## Prochaines vérifications

1. Enregistrer et comparer les traces d'entrées des deux clients sur des maps denses avec sliders courts et objets simultanés. Mesurer la latence physique à différentes cadences de rendu. Le repli egui reste horodaté à l’image.
2. Comparer la vie sur des maps avec objets superposés et spinners. Compléter les boucles audio des sliders, les options de skin manquantes et les storyboards. L'empilement reproduit la variante moderne à partir du format v6.
3. Vérifier tablette, décalages par périphérique, grandes bibliothèques et replays inter-clients séparément. Nathan garde la validation du rendu et de la compatibilité externe.

## Mesures GPU et panneau de réglages du 22 décembre 2026

Le paquet Windows inclut les mentions et la licence Apache de la copie instrumentée de egui-wgpu 0.31.1 (vendor/egui-wgpu). Les compteurs couvrent les maillages egui. Les horodatages couvrent la passe de rendu, hors présentation et transferts. Le relevé nvidia-smi facultatif ajoute état, puissance, limites et motifs de ralentissement. Le pilote du portable fournit la limite effective et laisse la limite nominale indisponible.

La navigation reprend la maquette de décembre et conserve egui. Les options non portées sont inactives. Les deux styles de spinner sont séparés, avec rotation et compteur de vitesse approximatif. Le tracé des sliders sépare bord et corps et suit les options de progression. Contrôler encore les virages serrés et intersections, les animations, les skins incomplets et les différences avec le client C#.

## Phase 3 · Lot initial du 22 décembre 2026

Les sprites de skin, le fond de map, les cercles, les anneaux, la traînée, les disques et le corps des sliders utilisent les sommets et les indices du framework. Les quadrilatères adjacents de même texture sont regroupés sans trier les objets translucides. Le backend wgpu possède un pipeline WGSL et des buffers réutilisés par emplacement de soumission. Les directions des anneaux sont précalculées. Les sliders sont encore reconstruits sur CPU. Les textures et la passe de présentation restent partagées avec egui. Le texte, les menus et certains tracés et éléments du HUD utilisent son moteur.

Le contrat dans crates/framework/src/render.rs décrit des pixels logiques, UV, couleurs prémultipliées, indices absolus, lots ordonnés et rectangle de découpe. render::set_renderer accepte un autre consommateur de ces commandes. Le test avec enregistreur vérifie le changement de cible hors GPU. Un futur hôte Direct3D 11 devra encore créer le périphérique et la swapchain, fournir les textures par identifiant, compiler ses shaders et composer le reste de l’interface. Aucun pilote Direct3D 11 natif n’est livré.

Sous Windows la préférence de backend est persistée et prise en compte au démarrage. La capture indique le backend effectif. Pour tester dans un profil temporaire, exécuter ritsu-desktop.exe --self-test-live puis --self-test-live --dx12 séparément en conservant le premier plan. Vérifier la ligne Renderer et le nombre de lots natifs. Le compteur de lots sert à confirmer le chemin de dessin. Ce test court plafonné à 120 FPS ne compare pas les performances.

## Phase 3.1 · 22 décembre 2026

Le comparateur Windows lance Vulkan et DirectX 12 dans des processus successifs. Les entrées générées ou enregistrées suivent la même chronologie. Chaque passage contrôle la trace, les jugements imbriqués, le score, le combo et la consommation des événements. Les rapports locaux indiquent les moyennes, les percentiles, les intervalles par seconde et les relevés NVIDIA facultatifs. Continuous ventile les lots natifs par couche. Les limites de mesure sont dans [rendering.md](rendering.md).

Sur ce PC, validation de la séquence à quatre passages sur Pulse puis de deux passages sur Black Rover [Extreme] avec WhiteCat 2.1 new-lite. Les deux API ont produit le même score sur chaque série. La fréquence mémoire a changé en cours d’essai et le pilote a rapporté des limites thermiques. Ces essais précèdent les derniers ajustements visuels du HUD. Ils ne permettent aucun classement général des API ni de comparaison directe des watts avec Torii.

Le HUD legacy dispose d’une disposition distincte d’Argon. Les arrière-plans de vie utilisent la surface complète, les chiffres reprennent les sprites disponibles et le joueur peut afficher la jauge par-dessus le décor. La couleur de combo de la map est configurable. Le tracé d’un slider traite ses intersections comme une seule surface. Des tests couvrent les aller-retours, les croisements, la transparence et les mises à jour partielles.

La référence locale est une partie complète de Black Rover en C# sous Autoplay et une capture Rust à 30 images/s avec le même skin. Le harnais C# utilise un profil isolé. Le lecteur hors ligne permet l’inspection des deux vidéos. Les animations, la trajectoire de visée, les panneaux de replay et certaines couleurs restent à rapprocher. Le contrôle visuel est distinct du comparateur de jugements.

### Phase 3.2 et première édition Legacy · 22 décembre 2026

Le jeu, le replay et l’atelier emploient le même dessin. Deux vues peuvent afficher des instants distincts d’une difficulté sans lire d’audio ni écrire de score. La disposition pilote vie, score, précision, progression, combo, rang, touches et timing. Les ensembles et les pièces de HUD C# connus sont lus sur demande. Les zones v1 absentes héritent du skin et les calques volontairement vides restent vides.

Sur Black Rover [Extreme] et WhiteCat 2.1 new-lite, les contrôles GPU en fenêtre ont utilisé une trace générée. Après retour en arrière, les deux vues à 450 × 253 ont les mêmes statistiques, vie et entrée. Dans chaque passage, Vulkan puis DirectX 12, 4 978 pixels diffèrent entre les deux emplacements d’écran, avec un écart maximal de 3 sur 255 par canal. Le contrôle hors GPU de la barre à 40 % vérifie l’ordre et la géométrie à 1024 × 768, 1280 × 720, 1920 × 1080 et 3440 × 1440 sur une origine décalée.

Le test de déplacement du décor vérifie une seule annulation par glisser. Pour WhiteCat, deux groupes sont reconnus. Le losange est translaté de −125 et +8 unités, puis le test rouvre la recette et une nouvelle archive, compare les pixels SD et HD et vérifie l’empreinte de la source. Une entrée inconnue est conservée à l’export. La jauge de progression du HUD Legacy par défaut peut suivre ce déplacement dans le profil Rust. La copie Legacy ne contient pas cette relation. Le harnais C# local a importé la copie dans un profil isolé, contrôlé sa sélection et capturé Pulse jusqu’aux résultats (437 images). La parité visuelle et les autres clients restent à vérifier.

Le lecteur C# couvre les remplacements d’images et de sons, certaines couleurs fixes et options de visibilité. En 3.2, le rendu simplifiait les rotations, les miroirs et les échelles indépendantes. Il reste à porter les dégradés, des familles complètes, le repli par image des pièces partielles et les animations de rang. Les touches affichent l’état instantané. En 3.2, le catalogue des skins Realm, la séparation manuelle et l’édition générale des calques restaient à faire. Les ateliers utilisent encore egui. Aucun gain de FPS n’est déduit de ces contrôles.

### Phase 3.3 · Éditeur de HUD · 23 décembre 2026

L’atelier reprend les catégories, l’aperçu central, les calques, l’inspecteur et les actions de pied de page de Ritsu C#. Le HUD accepte les transformations, les groupes, les guides d’alignement et le changement d’ordre. Le profil conserve les réglages par skin. Un test simule un glisser, l’annulation, le rétablissement, le regroupement et la réouverture des propriétés. Un autre vérifie la séparation des cinq éléments de gauche de WhiteCat, le regroupement et la copie SD/HD sans modifier la source. Le losange reste entier car ses variantes ne contiennent pas le même nombre de parties.

Le test sur Black Rover [Extreme] avec WhiteCat et Argon produit 15 captures par API. Sur la RTX 3060 Laptop en fenêtre, Vulkan et DirectX 12 redonnent les mêmes pixels après reconstruction de la même vue. Entre les vues synchronisées à 462 × 260, 11 pixels dépassent 4 niveaux par canal, maximum 11 sur 255. Les différences les plus marquées se trouvent sur l’indicateur de timing. Aucun résultat de performance ne se déduit de ces contrôles.

Les contrôles utilisent encore egui. Le sélecteur affiche les composants présents dans la disposition. Les nouveaux groupes et transformations du HUD restent dans Ritsu. La copie .osk intègre les déplacements du décor. Les autres catégories du Skin Workshop et l’Interface Workshop complet restent à porter. La parité visuelle avec le client C# reste à mesurer.

### Cadence, halos et tracés partagés · 23 décembre 2026

Le limiteur reprend le principe de compensation du temps de sommeil de Ritsu C# et borne le rattrapage. Un test déterministe injecte 75 µs de retard pendant 10 000 intervalles de 1 ms. Les retards ne s’accumulent plus dans ce cas. Le mode silencieux `--pacing-worker` ajoute au replay les mesures de temps passé dans et hors du limiteur.

Sur Turns et WhiteCat 2.1 old-blue en Vulkan fenêtré 1280 × 800, la cible de 240 a donné 236,6 FPS avant puis 240,0 après. Sous cible 1 000, un premier passage standard a donné 962 puis 993. D’autres passages ont varié fortement, dont un à 632 FPS avec une baisse prolongée. Avec le détail d’attente actif, un passage standard a donné 964 FPS (p99 de 1,97 ms) et un passage précis 997 (p99 de 1,22 ms). Ces essais courts à charge et température variables ne garantissent pas la cadence. La cause des fortes baisses reste à isoler. Ces relevés précèdent le partage des points de sliders.

La préparation des textures de skins applique désormais la prémultiplication dans l’espace de mélange des surfaces testées. La vérification couvre les 256 valeurs d’alpha sur quatre fonds. Une comparaison visuelle de deux enregistrements du même replay montre des halos plus discrets. La parité exacte avec les captures C# reste à mesurer.

### Phase 3.3.1 · Mesure avant et après le 23 décembre 2026

Les caches et leurs conditions d’invalidation sont décrits dans [le guide du rendu](rendering.md#phase-331--réutiliser-le-travail-entre-images). Les deux maxima du score sont préparés par difficulté chargée. Le bouton Retry recharge encore la difficulté. Le suivi du premier plan et les mesures NVIDIA du comparateur sont facultatifs.

Comparaison Windows release de `8b43f6b` et du paquet 3.3.1. Vulkan sur GeForce RTX 3060 Laptop, WhiteCat 2.1 old-blue, First Light / Turns, replay `2d8408d4c5c98390`, 1 810 entrées, 1 000 000 points, combo 25. Chaque mode utilise quatre passages avant, après, après, avant. Préchauffage de 2 s puis environ 13,65 s sans audio. Moyennes des deux passages par version, en conservant les chutes.

| Mode | FPS avant → après | p99 en ms | Préparation CPU en µs | Géométrie en octets/image | GPU entier en W |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 000 précis, 1280 × 800 | 996,0 → 995,2 | 1,23 → 1,29 | 120,0 → 113,0 | 9 975 → 919 | 38,7 → 38,6 |
| 1 000 standard, 1280 × 800 | 987,2 → 803,4 | 1,51 → 6,43 | 130,7 → 119,1 | 9 975 → 899 | 38,7 → 38,8 |
| Illimité, plein écran 1920 × 1080 | 2 037,1 → 1 853,2 | 1,48 → 2,51 | 104,6 → 88,2 | 9 926 → 429 | 42,4 → 41,9 |
| 1 000 standard, contrôle du focus séparé | 997,2 → 981,6 | 1,43 → 1,58 | 120,6 → 118,6 | 9 974 → 916 | 39,0 → 39,1 |

En standard, le passage 07 descend à 92–94 FPS après 9 s. La quasi-totalité des 10,7 à 10,9 ms par image est passée hors du limiteur. Aucun signal thermique dans cette série. Dans la répétition séparée avec contrôle du premier plan, le passage 03 perd le focus lors de 5 relevés sur 27. Le focus de la première série est inconnu.

En illimité, les 108 relevés ont le signal de limitation thermique logicielle actif. La mémoire descend à 810 MHz sur 13 des 54 relevés après et aucun des 54 avant. Chacune des cinq tranches sous 800 FPS après inclut un tel relevé. Un essai exploratoire antérieur avait aussi rencontré cet état sur l’ancien exécutable. Le temps médian de l’image passe de 0,394 à 0,360 ms mais les images longues pénalisent la moyenne. Ce test montre moins de transferts et une préparation CPU plus rapide. Il ne démontre ni hausse globale des FPS ni baisse reproductible de la consommation. Les octets de textures restent hors mesure. Confirmer sur une map longue, au premier plan et à état thermique comparable, en isolant chaque cache.

Les vérifications couvrent fmt, Clippy strict, 140 tests unitaires hors test pilote, un doctest, test pilote lancé séparément et 12 scénarios du comparateur C# sans divergence. Les MP4 de 411 images issus du même replay ont le même SHA-256. Sur les 15 captures Vulkan du Workshop, les seules différences se situent dans le rectangle du bouton Reset et de son survol, hors des aperçus. Les captures n’établissent pas la parité visuelle avec le client C#.

### Phase 3.3.2 · Chargement et replay long

Le client prépare la difficulté sélectionnée en arrière-plan, partage les médias lors des retries et recrée la simulation. La mise en ligne des textures du skin est progressive. Les objets terminés sortent du parcours actif. Une introduction visuelle couvre les premières notes proches du début de la piste. Voir [rendu et mesures](rendering.md) pour les limites, les variables de contrôle et les marqueurs Continuous.

Sur la démo Pulse, la médiane de dix appels de retry à chaud dans le test local passe de 2,49 à 0,81 ms (−67,5 %). Cette durée couvre la préparation dans le test. La latence entre le clic et le premier son reste à mesurer en jeu.

Le 23 décembre 2026, quatre passages en ordre avant, après, après, avant ont rejoué les mêmes 34 533 entrées sur 215 objets en 67,5 s. Score 617 581 et combo maximal 233 dans les quatre cas. Vulkan en fenêtre 1 280 × 800, RTX 3060 Laptop, même skin, limite précise de 1 000 FPS. Les valeurs sont les moyennes des deux passages par version.

| Mesure | 3.3.1 | 3.3.2 |
| --- | ---: | ---: |
| FPS | 997,38 | 996,25 |
| Temps médian par image en ms | 1,000 | 1,000 |
| 99e percentile en ms | 1,123 | 1,176 |
| 1 % low en FPS | 717 | 700 |
| Préparation CPU en µs | 108,7 | 109,5 |
| Passe GPU échantillonnée en µs | 57,3 | 57,2 |
| Puissance GPU en W | 40,26 | 40,52 |

Le focus a varié pendant les deux premiers passages et le signal de limitation thermique a changé au fil des essais. Sur les 24 secondes communes où tous les relevés confirment le premier plan, la moyenne passe de 995,66 à 998,18 FPS. Aucun gain global de cadence ou de puissance démontré. Le benchmark silencieux isole le rendu du chargement audio. La nouvelle instrumentation relève environ 43 ko par image de mises à jour de textures contre 1,6 ko de géométrie. Les pics de transferts ne suffisent pas à expliquer les images lentes.

Les vérifications couvrent fmt, Clippy strict, 155 tests unitaires, un doctest, le test pilote lancé séparément et 12 comparaisons C#/Rust sans divergence. Le paquet Windows a ouvert en lecture seule 359 difficultés lazer dans un profil de test. Actualisation, redémarrage et déconnexion vérifiés.

### Phase 3.4 · Accueil, barre supérieure et Skin Workshop

L’accueil reprend le logo et le fond animé Silk du client C# de Ritsu. Il donne accès à la sélection musicale, aux paramètres et à l’atelier. L’éditeur de beatmaps est désactivé. La barre commune à l’accueil, à la sélection et à l’atelier affiche l’heure, le temps de session et la piste sélectionnée. Le profil reste local. La cloche affiche un état vide.

Le client partage le dessin des onglets, des titres, des lignes de fichiers, des vignettes, du sélecteur et des modules du pied de page. Les contrôles utilisent encore egui. L’atelier propose sept catégories, une bibliothèque de composants avec filtrage, la copie par calque, l’import PNG et une grille de quinze sons. Voir [le mode d’emploi](../README.md#skin-workshop-et-bibliothèque). Le fichier du profil conserve les copies avec chaque skin. Les transformations du décor restent enregistrées si une copie de scorebar-bg les masque.

**Limites observées.** La bibliothèque Gameplay sélectionne les objets présents dans la disposition. Les variantes graphiques de la barre de vie et des chiffres sont dans Elements. Les vues agrandies bougent au survol et utilisent des composites, sans reproduire toutes les animations ou les réglages de couleurs et dégradés du client C#. L’export .osk reste limité aux déplacements du décor. Les listes et médias des skins lazer n’ont pas été ajoutés au lecteur de beatmaps. Aucune parité interclients revendiquée.

**Vérifications.** Tests du trajet depuis l’accueil, d’une copie depuis une vignette, du changement de skin avec brouillon, de la réouverture après retrait du donneur, des fenêtres étroites et de la liaison des touches. Captures du menu et de l’atelier à 1 280 × 720 et 800 × 600, en profil temporaire. Sur Pulse et WhiteCat, les deux aperçus synchronisés ont les mêmes jugements et la reconstruction à la même position est identique. Ce test contrôle la cohérence interne de Rust. Les repères C# ont été comparés visuellement. Les captures restent locales.

### Phase 3.4.1 · Sous-menus et sélection musicale

Les sous-menus Play et Workshop, la sélection musicale et la recherche locale sont disponibles. Voir [les commandes](../README.md#sélection-musicale). Le carrousel dessine les lignes visibles et regroupe les difficultés par identifiant de set Realm quand il est disponible. Le regroupement de secours par artiste, titre et mapper peut réunir des sets distincts. Les cartes utilisent des dégradés. Les badges LOCAL et LAZER ont été retirés en 3.4.2. Les statuts de set et de difficulté proviennent de la bibliothèque liée en lecture seule. La présentation locale suit Ritsu C# sans les exclusions PP par profil. Le client ne contacte aucun catalogue pour actualiser ces données et ne peut pas attribuer une valeur enregistrée à un serveur précis. Les classements en ligne, les conversions, les collections nommées et l’Interface Workshop restent indisponibles.

Les étoiles sont des estimations locales de rosu-pp 4.0.1. Le calcul asynchrone priorise la sélection et garde un cache en mémoire par contenu et mods. L’index actualise les tris par lots. La préécoute utilise le cache audio du chargement, limité à 320 Mio par sélection. Elle part de PreviewTime ou de 40 % de la piste. La lecture a été testée en mémoire. Les écrans utilisent encore egui.

Contrôle sous Vulkan, profil temporaire et dossier lazer en lecture seule. La sélection retrouve Jump Pack 3, A Match Into Water, avec le fond de la référence et 196 BPM. Rust estime 6,77 étoiles contre 6,90 sur la capture C#. Le fichier local comporte 487 cercles, 227 sliders et un spinner. La bibliothèque de test renvoie 359 difficultés standard. La référence affiche 486 résultats. L’équivalence des catalogues et des calculs de difficulté reste à vérifier.

### Phase 3.4.2 · Du lancement à l’échec

Les réglages rapides utilisent les mêmes préférences que le panneau général, avec un offset local à la difficulté. Le délai de départ de 1,8 s et le fondu de 240 ms précèdent le départ de l’horloge de jeu. Le chargement asynchrone continue pendant les réglages. Les contrôles sans moteur de lecture vidéo, storyboard ou skin intégré restent indisponibles. La lecture des replays suit encore le chemin précédent.

La pause et l’échec affichent le nombre de relances, la progression et la précision. La transition d’échec de 2,5 s arrête les jugements, transforme le terrain et ralentit la piste. La transformation est commune aux objets. La dispersion individuelle et les filtres audio du C# restent à reproduire. Le test `--self-test-launch <dossier-lazer> <nouveau-dossier> [skin]` utilise un profil temporaire, une souris simulée et un échec provoqué. Le test `--self-test-fail` couvre la perte de vie et le maintien du dernier score.

Les boutons inclinés et les dégradés de difficulté utilisent un lissage adapté à la densité de pixels. Les anneaux tiennent compte de la taille physique à l’écran. Le chargement conserve onze niveaux de fond dont dix floutés, préparés hors du rendu. L’interface de sélection et les menus ont des transitions de navigation. La parité image par image avec le C# et le coût GPU à cadence élevée restent à mesurer.

### Phase 3.4.3 · Replays locaux et résultats

[Commandes de lecture](../README.md#revoir-une-partie). L’écran de lancement est partagé. Les contrôles reprennent les intervalles et les raccourcis de ReplayPlayer, avec une barre basse et un volet de réglages à droite. Les résultats présentent le score, les jugements, le combo, la précision et la distribution des écarts de frappe de la partie. Les sauts reconstruisent le suivi des objets, la vie et le score sans rejouer les sons passés. La vitesse modifie la hauteur du son. La latence physique de sortie reste estimée.

Le test `--self-test-replay <dossier-lazer> <nouveau-dossier> <skin-ou-tiret> <fichier-map-lazer> <replay-v2.json>` copie le replay dans un profil temporaire, utilise les médias liés en lecture seule et vérifie le score après des sauts et changements de vitesse. Vérifier la parité visuelle et sonore avec le C# séparément. La lecture des replays externes et des échecs reste à développer.

### Paramètres superposés · avant la phase 3.5

Le panneau reste au-dessus de l’écran actif et conserve la sélection. La recherche, la navigation et les réglages disponibles sont décrits dans [le guide](../README.md#régler-le-jeu). Les contrôles grisés et les différences avec le C# sont suivis dans [la carte des paramètres](settings-parity.md). Le changement de profil local utilise un identifiant indépendant du nom. Les fonctions de serveur et les migrations automatiques restent désactivées.

Test GPU avec `--self-test-select <dossier-lazer> <nouveau-dossier> --settings`. Un profil temporaire ouvre la sélection, parcourt dix catégories et revient à la même difficulté. Les tests de rendu seuls ne valident pas le confinement réel de la souris, la mise à l’échelle sur plusieurs moniteurs ou la fidélité des effets sonores.

### Phase 3.4.5 · Paramètres locaux

[Guide des réglages](../README.md) et [écarts avec le client C#](settings-parity.md). Le profil conserve les commandes, la sortie et le tampon audio, la configuration Windows Ink et la géométrie du terrain. Les réglages du terrain utilisent le même repère pour le dessin, les entrées natives et la lecture. Le stylet reste à valider sur matériel.

### Phase 3.5 · Modèles de sélection et Interface Workshop

Un état de sélection commun alimente les deux dispositions. Les copies versionnées restent dans settings.json du profil. Les positions des neuf composants servent au rendu et à la miniature. Voir [le guide](../README.md) et les tests de bascule dans song_select/tests.rs. Le cache de sélection est lié au skin. La liste lit son image de panneau. Le résolveur expose les autres ressources (statuts, boutons, décors) pour les présentations à venir. Aucun pack Classic intégré. La validation automatique vérifie l’état de préécoute, sans écoute physique.

### Phase 3.5-A · Présentation Lazer de la sélection

Le module `client/src/presentation/lazer.rs` dessine les panneaux, le bloc titre, les onglets, le fondu du fond et le bas de l’écran du modèle Lazer. Les emplacements, les zones de clic, les raccourcis et le dessin de Stable sont inchangés. Rendu validé par Nathan sur captures le 23 décembre 2026, en 1280 × 720, 1920 × 1080, 1920 × 820 et 1024 × 768. Seul le set sélectionné affiche sa jaquette. Les sons de sélection, la pulsation au rythme, la police de référence et les caractères japonais restent à raccorder. Le ressenti, le son, les raccourcis remappés, le changement d’échelle en direct et les performances n’ont pas été contrôlés.

### Phase 3.5-B · Sélection Stable en validation locale

Les boutons utilisent les textures normales et de survol du skin à leur taille logique, alignées en bas à gauche. Les limites visibles sont mesurées au décodage. La coupure de la liste à 108 unités laisse passer la première ligne sous la bordure de recherche. Le profil du bas ouvre le volet de la barre. Le lecteur de préécoute répète le morceau depuis le début sans changer la sélection.

Les tests de clic couvrent quatre formats de fenêtre avec WhiteCat 1.0, les variantes New Lite et Old Blue de WhiteCat 2.1, Rafis 2018 et une fixture synthétique. Un test du mixeur sans périphérique vérifie trois boucles après un départ décalé. L'écoute réelle reste à valider. Les légendes intégrées dans un seul PNG ne contiennent pas de description des actions. La détection des deux rangées repose sur le contraste des libellés, avec une seule rangée par défaut. Les dispositions inédites restent à essayer. F8 indique la disponibilité du chat hors ligne.

### Phase 3.5-B9 · Configuration et mouvements Stable

Dans General, Quick actions ouvre un assistant de cinq étapes. La première propose de garder la bibliothèque ou de choisir une autre installation. Le dossier Skins d’osu!stable peut être indexé séparément, même avec une bibliothèque lazer liée. Les chemins sont enregistrés pour le profil sur demande. L’assistant laisse le skin actif intact. Il n’extrait pas les skins de la base Realm et ne migre aucun score. Voir le [parcours de configuration](../README.md#assistant-de-configuration).

Pour Song Select Stable, le mouvement latéral suit StableCarouselPanel du client C# avec 65 unités au survol et une interpolation exponentielle sur 1 400 ms. Les lignes voisines s’écartent avec une demi-vie de 50 ms. Les zones de clic suivent le dessin. Les pochettes, les scores, les onglets, les menus déroulants et le retour à l’écran ont des transitions distinctes. Menu animations permet de couper ces mouvements. Le fondu du fond est partagé avec Lazer. Le bouton More conserve les filtres locaux. L’image du skin tient lieu de libellé lorsque le décodage repère les traits du texte entre Group et Sort. Cette détection dépend du contraste de l’image.

La pause, l’échec, les contrôles de replay, la barre haute et les statistiques sont dessinés sous le volet des paramètres. Les tests de régression contrôlent l’ordre des textes, les clics et le retour à la pause et à l’échec. La comparaison native avec WhiteCat et le parcours de configuration utilisent des profils temporaires. La correspondance avec toutes les animations C# reste à valider, notamment les transitions entre écrans et l’historique de recherche.

### Phase 3.5-B10 · Sélection, préécoute et échec

- La liste laisse centrer ses extrémités, avec ascenseur à droite et éclair de sélection si les animations sont actives. Stable retire le contour du titre sélectionné et les onglets Details et Ranking. Le bouton de détails bascule entre les deux vues.
- Le bouton de mode garde son image au survol et présente les quatre modes. Seul osu! fonctionne. Le sélecteur utilise les images individuelles compatibles ou un dessin intégré quand le skin fournit une composition indivisible.
- Préécoute après 45 ms de sélection stable et préparation audio, sans attendre le fond. PreviewTime ou 40 % par défaut, continuité si la piste est identique.
- Gameplay permet les ticks intermédiaires (désactivés par défaut) et le son à la première rupture de combo. Les autres ruptures sonnent au-delà de 20. Chute, rotation et fondu individuels à l’échec.
- Validation locale Windows, Contrôles après redimensionnement sur WhiteCat 1.0, Lite, Old Blue et Rafis réussis. 291 tests release, Clippy, captures Vulkan WhiteCat 1.0 et 2.1 Lite. Synchronisation perçue et ressenti de l’échec à confirmer en jeu.

### Phase 3.5-B11 · Ancrage du cercle de progression

Le HUD legacy réserve les dimensions du score initial et de 100,00 % avec les métriques du skin. Le cercle reste fixe quand les compteurs changent, avant application des transformations du Workshop.

### Phase 3.6-B1 · Bibliothèque, file et profils

- Le sous-menu Play, le lecteur et les options de Solo ouvrent Collections, Playlists et Beatmap Search. Le profil de la barre et de la carte Stable donne accès aux profils locaux.
- Collections hiérarchiques du profil, ajout de difficultés ou sets, déplacement, filtre, suppression confirmée, dernière modification annulable. Une collection peut alimenter la file.
- Tab ouvre la file de jeu. Déplacement par glisser-déposer, dédoublonnage par difficulté, mélange, lecture, arrêt, sauvegarde et ajout de playlists. Le retour des résultats sélectionne la prochaine difficulté disponible. La file courante reste temporaire.
- Recherche à la demande sur Torii et Hinai, sans authentification. Pagination, filtres, import dans downloads du profil, ouverture en Solo. Le lien lazer reste en lecture seule. Standard sans vidéo, fichiers à la racine uniquement.
- Statistiques des nouvelles parties standard réussies sans mods. Meilleure performance par difficulté, bonus et pondération, historique, exclusions, rang estimé sur la courbe Ritsu de septembre 2026. Image locale, pays, renommage et archivage confirmé des profils supplémentaires inactifs.
- Aucun transfert implicite de données du C#. La sélection multiple, le transfert des scores entre profils, les règles de profils par mod et les requêtes Twitch dans la file restent à porter. La parité du calcul de PP avec C# sur une même partie reste à mesurer.

### Phase 3.7-B1 · compétition locale

- F1 combine neuf mods standard. Le moteur, le calcul local des PP et les replays utilisent les mods de la partie. Les réglages du joueur sont conservés à la sortie du replay.
- Les résultats présentent le score, les jugements, le timing et la progression locale. Les nouvelles parties réussies conservent leurs détails et leur replay par tentative dans le profil.
- Ranked local regroupe les meilleurs scores par difficulté et par profil sur ce PC. Les classements distants restent désactivés.
- Limites actuelles. Nightcore sans percussions, Perfect sans redémarrage automatique, archives individuelles hors export v2. La comparaison des scores et des PP avec le C# reste à faire.

### Phase 3.8-B1 · imports et bibliothèque

Import .osz manuel par profil, compatible avec une bibliothèque liée. Lecteur v2 et enregistrements v3 avec configuration vérifiée. Historique local, favoris de recherche, épingles avec filtres, tri inversé, sélections multiples, annulation et collections intelligentes. Ajout aux collections manuelles depuis les résultats. Voir README.md pour les limites.

### Phase 3.9.1-B1 · mods standard

Le sélecteur F1, les presets JSON par profil et les replays v3 partagent PlayConfig. La préparation audio et le cache de cartes incluent cette configuration. Le score sauvegarde le multiplicateur effectif de la partie, y compris Difficulty Adjust. Aucun import automatique des presets C#.

Les variantes Modosu sont des adaptations locales. Random V2 ne reproduit ni les motifs avancés ni le générateur du client C#. Espacement sur courbes échantillonnées, DA limitée à 0–10, Flashlight approximatif, seuil manuel pour Miss Challenge, échec sans redémarrage automatique. La compatibilité des fichiers et la parité de jeu avec le client C# restent à tester.

### Phase 3.9.2-B1 · standard

Dix choix supplémentaires. RX, AP, AT et CN sont réservés à l’entraînement. Les trajectoires générées diffèrent du client de référence, en particulier lors des chevauchements. CN montre le fond sans vidéo. CL reprend les seuils de jugement des sliders et un verrouillage simplifié. Le drain classique, le calcul intégral du combo legacy et le fondu des têtes de slider restent à comparer. BL ouvre les panneaux au début des pauses. NS masque progressivement le curseur. HFR divise l’AR après application des autres mods. RD est déterministe dans Rust. CG emploie une subdivision fixe, compte les cercles et s’arrête au dernier départ de note. Les motifs et les placements restent à comparer au client C#.

### Phase 3.9.3-B1 · fichiers, analyse et mods standard

Codec ORR de ritsuniverse/ritsu-server, lecture 0 à 5. Export et ouverture OSR/ORR depuis le client sans écriture de score externe. L’API distante utilise toujours OSR. Recherche de la difficulté par MD5 dans la bibliothèque, en tâche de fond. Pas de correction de timing pour les beatmaps antérieures à v5. Une touche et un clic du même côté simultanés peuvent fusionner à l’export.

F1 ajoute les effets visuels et de mouvement AD, SI, WG, TR, BM, DP, MG, RP, DCY, BU, BR, FR et SY, les mods audio ME, MU et HS, les variantes DFK et TP et un réglage Hidden. Le métronome suppose quatre temps par mesure. DFK est expérimental, les leurres utilisent Argon. TP et WG utilisent des générateurs locaux. Les trajectoires, couleurs, hitsounds, effets et jugements restent à comparer au client C#. Les mods internes non sélectionnables côté C# ne sont pas ajoutés au menu.

### Suite proposée

Valider en interaction les parcours Catch, Taiko, Mania et création locale et vérifier les commandes et les sessions au clavier. Reporter les retouches purement visuelles.

### Vérifications différées

1. Rejouer les mêmes positions de curseur et états de touches dans les deux clients. Comparer les captures aux mêmes instants sur plusieurs skins, avec des seuils séparés par élément.
2. Distinguer les mises à jour de textures des sliders, du HUD et des polices. Comparer les API à cadence plafonnée et à état thermique stable.
3. Affiner les présentations Lazer et Stable, raccorder les autres composants aux ressources du skin et comparer les transitions et les sons au C#. Comparer également le lancement et les résultats.
