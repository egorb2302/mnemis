# Mnemis UI · refs and directions

Personal project, not a site: a 1440×880 desktop window with three tabs (History, Saved, Settings). The comps cover the main product screen, the History view of a recorded slowdown, at real density.

Sources: `designs/Дизайн-система/Фронт под тип проекта` (Utility, dev-tool, downloadable program), `Рефы — экраны приложений 2026-10`, `Палитры` (App screens), `Сетки и отступы` (App screens: layouts and row heights), `Шрифты` (pair 9), `Тайминги и easing` (Default token set).

## Refs

### 1. Hyperliquid trade — instrument

Image: `designs/Дизайн-система/_media/ds-app-app-hyperliquid-trade-hero.jpg`
Notes: panels `#0f1a1f` over `#1b2429`, border `#273035`, text `#f6fefd`, numbers `#d2dad7`, muted `#949e9c`, teal `#50d2c1` / `#97fce4`. Chart 895, book 266, form 266, gap 3, top bar 56, panel radius 5, row 23–24.
Take: three panes on one field, numbers in mono, teal only where the thing is live. Density without borders: separation by value weight.
Reject: the order form and book columns; gain/loss pairs; header network and wallet clutter.

### 2. DefiLlama — console

Image: `designs/Дизайн-система/_media/ds-app-defillama-hero.jpg`
Notes: sidebar 228, content 1181, surfaces `#1a222c` / `#1c2636`, page `#131516`, borders white 6% and 12%, text `#fff` / `#c6c6c6` / `#989b9c`, accent `#1f67d2`, links `#599aff`, cards 383, radii 6 / 8 / pill.
Take: a rail that holds the library, one row of metric cards over one wide chart, a table under it. Calm, readable, big number first.
Reject: the promo banner, the chain chips row, the ai widget, the second chart grid.

### 3. Codex — hairline grid

Image: `designs/Дизайн-система/_media/sec-codex-io-01.jpg`
Notes: near-black field, 1px hairlines splitting the page into cells, large grotesque heading with a grey second line, small caption column, lime block accent.
Take: the grid itself is the layout. Each cell holds one fact or one control, hairlines instead of cards, one lime accent for the selection.
Reject: the marketing column copy, the product cards with logos, the wordmark as a hero object.

## Anti-slop

- No glass cards, no glow, no gradient text, no purple-blue gradient.
- No rounded card for every block, no single soft shadow.
- No network badges, no fake users or stars.
- No dot grid, no spinner, no emoji, no em dash, no trailing period in labels.
- Numbers must be real: comps use the demo recording that ships with the app (19 samples over 18 s, system CPU 93.1%, worker.exe PID 4101).

## Tokens

Starting set from the notes, resolved per direction. Lines are the text color at 10–25% alpha, never a separate gray.

- Palettes (`Палитры`, App screens): direction A from Hyperliquid, B from DefiLlama, C from the near-black field with one lime accent. 4–6 tokens in `:root`: `--bg`, `--surface`, `--text`, `--muted`, `--line`, `--accent`. Accent flat, small areas only.
- Type (`Шрифты` pair 9): Schibsted Grotesk variable, 400–500 for text, 700–900 for headings and big numbers; Martian Mono at `wdth` 75 for tables, captions and timestamps. `tabular-nums` on every live column.
- Sizes (`Сетки и отступы`, app anchors): nav 13–15, buttons 36–42, table rows 48–56 for lists and 24–36 for terminal feeds, one corner language per comp, no template 12–16 on everything.
- Motion (`Тайминги и easing`): `--dur-micro` 150 ms, `--dur-ui` 300 ms, `--ease-out` `cubic-bezier(.215,.61,.355,1)` for hovers, `--ease-in-out` for tabs and expanders, 1.1 s for the first reveal. Respect `prefers-reduced-motion`.

## Directions

### A. Instrument — Hyperliquid

The window behaves like a measuring instrument: three aligned panes on one dark field, the timeline is the spine, mono values everywhere, teal only for the live sample and the selection. No cards, no shadows. Typicality 2/5. Comp: yes.

### B. Console — DefiLlama

The library is a rail, the recording is a page: a row of four metric cards, one wide chart, then the process table. Blue accent on actions and links, tight radii, readable at 1280 without scrolling the header. Typicality 3/5. Comp: yes.

### C. Grid — Codex

Hairline grid at 1440: header cell, verdict cell with one large number, chart cell, table cell, inspector cell, action cell. No radii, no cards, one lime accent that marks the selected interval and the primary action. Typicality 2/5. Comp: yes.
