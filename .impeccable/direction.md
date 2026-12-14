# Mnemis UI · direction C, grid

Picked by Egor on 2026-12-14: «Берем C, делай братик братиш делай». Comp: `comps/c-grid.html`, shot: `shots/c-grid.png`, built screen: `shots/app-history.png`.

## THESIS

The window is an instrument panel, not a dashboard. One number answers «what happened in the last 20 minutes», and every other cell either proves it or lets you act on it. Density comes from alignment and hairlines, never from cards.

## OWN-WORLD

Measurement. The product records a machine, so the interface reads like a lab readout: Schibsted Grotesk for the statements, Martian Mono at 75% width for every value, one lime marker that behaves like a playhead on a tape. No glass, no gradients, no rounded cards, no colour for decoration.

## STORY

Welcome (what is recorded, what stays local, consent) → live grid (verdict, timeline tracks, process list) → selection (scrub, zoom, quick save) → verdict (peak, average, coverage, busiest process) → process panel (chart, label, at a point) → save → Saved (library, compare, report) → Settings (shortcut, startup, reset).

## FIRST VIEWPORT

Header 56 px: brand, nav with a lime underline, recording state, pause. Under it a two-cell verdict band: the peak number 54/20 px with four stats to the right. Then the toolbar row (title, range pills, zoom, actions) and the timeline tracks at 44–68 px each. The process table starts at the bottom of the first screen and continues below.

## FORM

- Type: Schibsted Grotesk 400–500 text, 700–800 headings and the verdict number; Martian Mono `wdth` 75 for values, timestamps, pager and captions. `tabular-nums` everywhere.
- Colour: `#0a0a0a` field, `#f2f2f2` text, `#8a8a8a` muted, hairlines `#ffffff1f` and `#ffffff12`, one accent `#d6ff3f` (selection, primary action, active range, the playhead label). Charts: CPU lime, memory and commit in two greys, I/O darker grey.
- Radii 0 everywhere; separation by hairlines and value weight only.
- Motion: `--dur-micro` 150 ms for hover, `--dur-ui` 300 ms for tabs and expanders, `ease-out cubic-bezier(.215,.61,.355,1)`; `prefers-reduced-motion` disables transitions.
- States: welcome and consent, no samples, paused, no connection, demo read-only, external report read-only, empty library, error rows with an amber left edge, toast in lime with black text.
