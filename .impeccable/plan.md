# Build plan · direction C

## page · History, the main product screen

- Base: `designs/Дизайн-система/Сетки и отступы` · [[Сетки и отступы#App screens: layouts and row heights]] · «terminal data 23–36, leaderboards and token lists 48–56».
- Quote: «Row 34–40 for data, 56 for the header, hairlines instead of cards» — taken from the same section, applied as 34 px process rows, 56 px header and 26 px table head.
- Ref: `D:\Vibecoding\designs\Дизайн-система\_media\sec-codex-io-01.jpg` · Take: the page is a grid of cells divided by 1px hairlines; each cell holds one fact; one saturated accent block marks the selection and the primary action.
- World: the verdict number and the timeline answer together; the table below proves them. Hover on a row raises it to white on the same hairline, no fill. The playhead label is the only element allowed to sit in accent fill.
- Eye path: peak number → peak time and share (right block) → the selected band on the tracks → the busiest process row → Save. Three planes: front, the playhead and selection band; middle, all values; back, gridlines and track labels.

## section · Timeline tracks

- Take: four tracks share one time axis; the selected band crosses all of them, so a person compares CPU, memory, commit and I/O in one glance. Gaps are diagonal hatch, not a colour.
- World: hovering the chart moves a hairline cursor with a mono timestamp label; the label is lime with black text, everything else on the track stays quiet.

## section · Processes

- Take: fixed columns, 34 px rows, mono numbers, sortable by contribution; the row opens the process panel instead of a new page.
- World: the fold control is a hairline square; ancestor rows are muted; the selected row carries a 2 px lime edge.

## light rows

- `button-hover`: hairline border, transparent fill; hover raises the text to white and the border to 1f; primary is lime with black text, hover 150 ms.
- `states`: empty library, no samples, paused, no connection, read-only demo and read-only report, error row (amber edge), toast (lime, black text).
- `welcome`: one hairline frame on the black field, 34 px statement, lime primary, details block for what stays on disk.
- `footer`: not applicable, the app has a status row on Save/Cancel screens only, no marketing footer.

## done

- `page` History: done, `web/src/main.tsx`, `web/src/main.css`
- `section` Timeline: done, `main.tsx` track colours and `ProcessChart.tsx`
- `section` Processes: done, `main.css` row/table styles
- `welcome`: done, `main.css` `.welcome`
- `button-hover`: done, `main.css` buttons, `.row:hover`
- `states`: done, `main.css` `.error`, `.notice`, `.empty`, `.demoBar`
- Saved and Settings screens: styled through the same tokens, not captured yet
