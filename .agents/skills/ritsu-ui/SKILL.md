---
name: ritsu-ui
description: Design and implement Ritsu desktop screens, overlays and controls of the Rust client with the visual conventions that Nathan approved. Use for any UI change. For the code of components and screens, use ritsu-framework.
---

- Read [the Ritsu UI guide](references/ui-guide.md) and inspect the closest working screen before editing.
- Design around the player’s next action. Keep map identity, selected mode and mods, and the important result visible in that order when they are relevant.
- Preserve keyboard focus, Escape behavior and existing command entry points. Verify narrow windows and loading, error and empty states.
- Review the result in game where possible. Treat new visual conventions as proposals until Nathan validates them. After his validation, add the reusable decision and its example to the guide.
- Approved reference for settings: see "Approved: settings" in the guide. Reuse its heading levels, danger zones, dependent settings and system file windows.
- Approved reference for scores and for numbers that can be changed: the results and their simulation (see "Approved: scores and simulation" in the guide). Reuse the screen that already shows the numbers, typed over in place, instead of a form.
- Approved reference for an import, a step of the first launch, a warning question and an error: see "Approved: import, first launch and errors" in the guide.
- Approved reference for what moves: see "Approved: interface animations" in the guide. Every new screen follows its four levels.
- Approved reference for the objects, the keys and the skin during a play: see "Approved: during a play" in the guide.
- Approved reference for lists of difficulties: the play queue and Manage collections (see "Approved: list panels" in the guide). Reuse their colours, row layout, text actions, double-click rename, drag and drop and right-click menus.
- Approved reference for editors of gameplay visuals: the Skin Workshop (see "Approved: Skin Workshop" in the guide). Reuse its three columns, the enlarged element view above the settings and its footer actions. In this client, "Approved: 4.0 workshops" in the guide wins.
- Approved reference for a hub screen: the main menu (see "Approved: 4.0 main menu" in the guide). Reuse its states, slanted buttons, cards with right-click menus, keys in tooltips and exit question. The code recipe is in the [ritsu-framework](../ritsu-framework/SKILL.md) skill.
- Approved reference for what surrounds every 4.0 screen: the top bar, its panels, notifications and icons (see "Approved: 4.0 top bar and icons" in the guide). Reuse its icon style, panel behaviour and message wording.
- Approved reference for finding and running things from the keyboard: the 4.0 search (see "Approved: 4.0 search" in the guide). Reuse its rows, its answers while typing and its keys.
- Approved reference for a long list with details: the 4.0 Song Select (see "Approved: 4.0 Song Select" in the guide). Reuse its filters and Advanced panel, its before and after values, and its footer.
- Approved reference for combining options and seeing their effect first: the 4.0 mod screen (see "Approved: 4.0 mod screen" in the guide). Reuse its immediate choices, its strip of values and its dimmed replacements.
- Approved reference for a tree beside a list, and for conditions made of buttons: the 4.0 Library (see "Approved: 4.0 Library and Get beatmaps" in the guide). Reuse its drag and drop, its details and its blocks.
- Approved reference for a page of numbers and sections: the 4.0 Profile (see "Approved: 4.0 Profile and Ranking" in the guide). Reuse its tabs, its layouts and its wording for estimates.
- Approved reference for a first launch, a menu that orders a list, achievements and texts in many languages: see "Approved: 4.0 reading, languages and first launch" in the guide.
- Approved reference for a screen that exists in Ritsu, Lazer and Stable: the results (see "Approved: 4.0 looks" in the guide). Same content in each, images of the skin in Stable.
