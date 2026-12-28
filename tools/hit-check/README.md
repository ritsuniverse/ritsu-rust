# Hits next to osu!lazer

Plays the same map with the same inputs in the osu!lazer installed on this computer and in Ritsu, then compares them.

```bash
PYTHON=/path/to/python tools/hit-check/run.sh target/release/ritsu-desktop.exe hits
PYTHON=/path/to/python tools/hit-check/run.sh target/release/ritsu-desktop.exe sliders
```

- `hits` takes still images at the same times of the map around a 300, a 100, a miss and a slider, with a test skin and without a skin, with hit animations and lighting on and off. Each sheet has osu!lazer, Ritsu and their difference. Use `RITSU_SHIFT=12` with a build whose playfield is not lowered by 8 units.
- `sliders` follows 179 sliders in different ways, one millisecond at a time, without a mod and with Classic, and lists every judgement that differs.

osu!lazer runs signed out in a profile of its own under `target/hit-check`. Its addresses are replaced by a closed local port, except the public beatmap database that it downloads once per profile. Close nothing and resize nothing while `hits` runs. osu!stable, the cursor and the spinners are not compared.
