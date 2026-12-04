# Theme format (Web GUI)

The web frontend accepts **plain JSON themes**. A theme contains two kinds of
settings:

1. **Page scheme** — which CSS colour scheme in `web/src/styles/vars.css`
   colours the header, panels, buttons and text.
2. **Board palette and piece/board styles** — every colour the `<canvas>`
   renderer uses for the 36×36 board, the wooden pieces and the move
   highlights.

No CSS or JavaScript is needed to create a theme. Import one in the sidebar's
**Appearance → Load / share a theme** panel (paste the JSON or choose a
`.json` file), or use **Copy template** there to get a starting point.
The Android legacy app imports and exports the same JSON format, so themes can
be shared between the web and legacy interfaces. Both interfaces preserve
multiple imported themes, and edits to a built-in theme create a separate
`custom-<id>` theme.

## How to create a theme (step by step)

1. Open the web GUI and go to the **Appearance** panel in the sidebar.
2. Pick a built-in theme close to what you want with the **Theme** selector in
   the top toolbar, or choose **Auto** to start from scratch.
3. Open **Appearance → Colours** and change any colour using the colour pickers.
   Each edit automatically creates a custom theme named `<built-in> (custom)`
   with id `custom-<built-in>`, so built-ins are never overwritten.
4. Optionally change **Board** style (Classic / Plain / Contrast) or **Pieces**
   style (Wooden / Flat / Outline) from the dropdowns.
5. When you are happy, click **Download JSON** or **Copy JSON** to save or
   share your theme. The file round-trips exactly through **Load theme**.
6. To load a theme someone sent you, paste the JSON into **Load / share a theme**
   or choose a `.json` file, then click **Load theme**.

## Top-level fields

| Field | Type | Required | Notes |
| ----- | ---- | -------- | ----- |
| `id` | string | yes | Unique id: letters, digits, `-` or `_`, max 64 chars. Ids of built-in themes are reserved. |
| `name` | string | yes | Human-readable name (1–60 chars), shown in the picker. |
| `scheme` | string | yes | One of `auto`, `dark`, `light`, `parchment`, `midnight`, `forest`, `crimson`, `solar`. `auto` follows the OS colour scheme. |
| `boardStyle` | string | yes | `classic` (two wood tones), `plain` (one tone) or `contrast` (darker dark squares). |
| `pieceStyle` | string | yes | `classic` (wooden gradient pentagon), `flat` (solid fill) or `outline` (transparent with a thick border). |
| `colors` | object | yes | The 16 colour values listed below. All are required. |

Colours accept `#rgb`, `#rrggbbaa`-style hex (`#rrggbb` etc.), CSS `rgb()` /
`rgba()` functions, or a CSS colour name such as `black`. Strings are limited
to 64 characters; invalid values are rejected with a readable error in the
panel. The `<input type="color">` editors in the UI only expose the opaque
`#rrggbb` colours; translucency (legal-move markers, hover, last move) is
edited in the JSON.

## `colors` fields

| Key | Used for |
| --- | -------- |
| `boardLight` | Light squares (and the only square colour in `plain` style) |
| `boardDark` | Dark squares |
| `grid` | Thin grid lines drawn over the board |
| `bg` | Canvas background outside the board |
| `pieceLight` | First player's pentagon gradient / flat fill |
| `pieceDark` | Second player's pentagon gradient / flat fill (the piece is rotated, not recoloured by side in the reference style) |
| `pieceInk` | Kanji / abbreviation ink |
| `promotedInk` | Ink for promoted pieces (traditionally red) |
| `pieceBorder` | Pentagon outline |
| `coord` | File/rank coordinate labels |
| `select` | Selected-square highlight |
| `legalEmpty` | Legal move to an empty square |
| `legalCapture` | Legal capture destination |
| `lastMove` | From/to squares of the last move |
| `hover` | Hover highlight |
| `inspect` | Piece-inspector outline |

## Minimal valid theme

Save this as `my-theme.json` and load it in the Appearance panel:

```json
{
  "id": "my-theme",
  "name": "My theme",
  "scheme": "dark",
  "boardStyle": "classic",
  "pieceStyle": "classic",
  "colors": {
    "boardLight": "#d8b87a",
    "boardDark": "#d1ae6d",
    "grid": "rgba(0, 0, 0, 0.65)",
    "bg": "#0a0a1a",
    "pieceLight": "#ddd190",
    "pieceDark": "#d3ae5f",
    "pieceInk": "#000000",
    "promotedInk": "#b40100",
    "pieceBorder": "#000000",
    "coord": "#888888",
    "select": "#ffd700",
    "legalEmpty": "rgba(92, 184, 92, 0.55)",
    "legalCapture": "rgba(217, 83, 79, 0.55)",
    "lastMove": "rgba(74, 144, 217, 0.45)",
    "hover": "rgba(255, 215, 0, 0.20)",
    "inspect": "#4ad9d9"
  }
}
```

## Editing an existing theme

- Pick a built-in theme in **Appearance → Theme**, then change any colour,
  board style or piece style. The UI clones it into a custom theme named
  `<built-in> (custom)` with id `custom-<built-in>`, so built-ins are never
  overwritten.
- Use **Download JSON** or **Copy JSON** to share the active theme. The file
  round-trips exactly through **Load theme**.
- Custom themes are stored in `localStorage` under
  `taikyokushogi.themes.v1`; the selected theme id is part of
  `taikyokushogi.prefs.v1`. The game library and themes are independent.
- **Reset** returns to the `auto` theme but keeps imported themes available
  in the picker. **Delete** removes the selected custom theme.

## Implementation notes (contributors)

- `web/src/game/themes.ts` defines the Zod schema, the built-in palettes and
  `parseTheme()` / `resolveTheme()`. Validation is deliberately strict so a
  malformed file cannot paint an unreadable board.
- `GameState` owns `customThemes`, resolves `activeTheme`, and persists both
  the library and the selected id.
- `web/src/ui/renderer.ts` consumes the resolved theme; `applyTheme()` in
  `web/src/main.ts` maps `scheme` to the `data-theme` attribute and updates the
  `theme-color` meta tag. Custom themes therefore never need CSS of their own.
- `android-legacy/app/src/main/java/com/elgabo45/taikyokushogi/BoardTheme.java`
  validates and parses this same JSON format for the native board and page
  palette.
- Built-in themes live in the same file; adding one means adding a
  `make(...)` entry and, if it introduces a new page scheme, a matching
  `html[data-theme='…']` block in `vars.css`.
