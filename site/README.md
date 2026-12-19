# Mnemis static site

Offline static product site for Mnemis 0.5.0 plus three interactive demos built from deterministic synthetic data. No deployment step, no CDN, no analytics, no external fonts or scripts. Everything is prepared locally and works from `file://`.

## Source layout

| Path | Purpose |
| --- | --- |
| `site/build.mjs` | Build script. Generates fixtures, runs the viewer build if missing, copies assets, inlines fonts, writes `site/dist/` |
| `site/generate-demos.mjs` | Deterministic synthetic datasets in Mnemis report format v1. Validates each dataset with the strict parser in `viewer/src/strict.ts` |
| `site/demos/data/*.mnemis.json` | Generated report fixtures (`build-spike`, `memory-growth`, `missing-data`) |
| `site/src/index.html` | Landing page template and copy |
| `site/src/landing.css`, `site/src/landing.js` | Landing styles, header, mobile menu, interactive glass timeline, scroll-controlled CSS 3D laptop, FAQ, copy button |
| `site/src/demo.html` | Shared demo page template |
| `site/src/demo.css`, `site/src/demo.js` | Shared demo app: playback, timeline scrubber, presence lanes, process table, inspector, question flow |
| `site/src/demo-config.mjs` | Demo titles, questions, options, answer keys, hints, explanations, limitations |
| `site/src/make-og.mjs` | Source for the 1200x630 Open Graph card and one-off PNG generator |
| `site/assets/` | Real screenshots copied from `.impeccable/shots/` (`app-history.png`, `app-welcome.png`, `app-960.png`), `og.png`, `favicon.svg` |
| `site/tests/site.mjs` | Playwright-core Edge checks against the built files |
| `site/dist/` | Build output (generated) |
| `site/shots/` | Screenshots written by the test run (generated) |

## Build

From the repository root (Bun available through `. .\dev.ps1`):

```powershell
. .\dev.ps1
bun site/build.mjs
```

Or from the `site` directory:

```powershell
bun build.mjs
```

The build:

1. Creates the `site/node_modules` junction to `../web/node_modules` when it is missing, following `viewer/build.mjs`.
2. Runs `bun viewer/build.mjs` from the repository root if `viewer/dist/viewer.html` is missing.
3. Generates and strictly validates the three synthetic report fixtures in `site/demos/data/`.
4. Cleans and recreates `site/dist/`:
   - `index.html` (landing page)
   - `viewer.html` (copy of `viewer/dist/viewer.html`)
   - `demos/build-spike.html`, `demos/memory-growth.html`, `demos/missing-data.html`
   - `demos/data/*.mnemis.json` (downloadable synthetic reports)
   - `assets/dm-*.woff2` (DM Sans for the homepage), `assets/fonts.css` (Schibsted Grotesk and Martian Mono embedded as base64 data URLs), `assets/landing.css`, `assets/landing.js`, `assets/demo.css`, `assets/demo.js`, `assets/shots/*.png`, `assets/og.png`, `assets/favicon.svg`
   - `docs/README.md` (local copy of the repository README)
5. Embeds the demo chart samples and each report fixture into its HTML page. No runtime fetch is needed and no page makes an external request.

To regenerate only the Open Graph image from the built homepage (needs Edge and `web/node_modules`):

```powershell
node site/src/make-og.mjs
bun site/build.mjs
```

To regenerate and validate only the fixtures:

```powershell
. .\dev.ps1
bun site/generate-demos.mjs
```

## Tests

After building:

```powershell
. .\dev.ps1
node site/tests/site.mjs
```

The test resolves `playwright-core` from `web/node_modules` and launches Microsoft Edge headless. It opens the built pages over `file://` and checks:

- zero page errors and zero external requests (only `file:`, `data:`, and `blob:` allowed)
- custom scrollbar CSS and `scrollbar-color: auto` on `html`
- meta description, Open Graph and Twitter tags, favicon
- landing sections, verified measurement numbers, limitations, download notes, documentation links, demo links, viewer link
- real screenshots load (`app-history.png`, `app-welcome.png`, `app-960.png`)
- hero fits 100svh at 1440x900, pointer and keyboard selection update simulated process details, keycap snap works, header backs on scroll, FAQ opens and closes, mobile burger menu opens and closes with Escape
- no horizontal overflow at 320, 360, 375, 480, 640, 768, 900, 1024, 1280, and 1440 px
- each demo: synthetic data label, question, hint reveal, play, pause, replay, mobile menu, timeline scrub, gap note for missing data, process table modes and sorting, process inspector, limitations, wrong answer rejected, correct answer accepted with explanation, viewer and fixture links resolve, fixture copies match
- standalone viewer validates a demo fixture in a Web Worker without external requests
- `prefers-reduced-motion` hides the preloader and disables transitions

Screenshots are written to `site/shots/`: `landing-1440.png`, `landing-full.png`, `landing-375.png`, `landing-full-375.png`, `landing-menu-375.png`, `demo-<slug>-1440.png`, `demo-<slug>-full.png`, `demo-<slug>-375.png`.

## Notes

- The site is offline by construction. External anchors (GitHub, repository docs) are plain links and are not requested by any page.
- The download section links to the GitHub Release `v0.5.0-alpha` assets: the Windows installer, the portable ZIP, and the installer SHA-256 checksum. It states that the installer is unsigned and warns about the SmartScreen unknown publisher prompt. Process Watch lets you set rules for automatic local captures in the desktop Watchlist. The What Changed? panel compares equal intervals in one recording. The desktop app exports Incident Cards locally with executable names hidden by default. Source build commands remain below the download links.
- The hero uses Canvas 2D to project each plate onto a curved path. Plates are drawn through cached unit-space gradients and paths with affine transforms instead of rebuilding paths and gradients every frame. If the measured frame cadence drops below 60 fps for 40 frames while the hero is visible, the hero backing resolution steps down to keep motion smooth. The peak travels with the ring. Hover holds a sample until the pointer leaves, and touch holds it for 2.4 seconds. The pause control freezes rotation. Reduced motion keeps the ring still. The header offers light, dark and system themes. The laptop lid follows scroll progress through the capture steps and stays open with reduced motion. The decorative footer panorama loads lazily from a local WebP. Pointer movement, taps and keyboard arrows select a sample. The process names and loads are simulated locally. The initial spike is fixed, and the other labels are randomized once per page load. The recording links below use data from the report fixtures.
- The GitHub mark comes from [Primer Octicons](https://github.com/primer/octicons/blob/main/icons/mark-github-16.svg) under the [MIT license](assets/octicons-LICENSE.txt).
- The three demo fixtures are synthetic data only. They are validated by importing `parseReport` from `viewer/src/strict.ts` under Bun.
- Ignored entries: `/site/node_modules/`, `/site/dist/`, `/site/shots/`.
