# Podokes, interactive prototype: design reference

This is the design mockup of Podokes, made in a visual design tool from the brief in
[`docs/internal/design/interface-brief.md`](../../docs/internal/design/interface-brief.md) and the
Adwaita design system, and exported as a standalone page. It is built like the prototype of Cautes.
Treat it as a reference mockup, not as production code: the markup and styles carry the design's
values (colours, font sizes, spacing, radii, layout), which the application reproduces with its own
GTK 4 and libadwaita widgets.

What the review of the prototype settled is recorded under "Interface" in
[`docs/internal/research/README.md`](../../docs/internal/research/README.md).

## Contents

- `Main.dc.html`: the artboard "Podokes, interactive prototype". The window is on the left, the
  review controls on the right; they switch between the drives of the brief and 71 states,
  and simulate plugging drives in, failures, a narrow window, right-to-left, large text, the dark
  style and notifications. The review controls, the drawn top bar, the notification bubbles and the
  file chooser stand-in are not part of Podokes.
- `Notes.dc.html`: the design notes: structure, the rules a screen does not show by itself, the
  elements that are not stock components with how to build them, and what is still open.
- `RunView.dc.html`, `ResultTable.dc.html`, `ResultGrid.dc.html`, `Graph.dc.html`,
  `Compare.dc.html`, `ResultCard.dc.html`: the components `Main.dc.html` uses for a run, the results
  table, the grid of a quick test, every graph, comparisons and the result card. Opened alone they
  show a placeholder.
- `podokes.css`: the styles of the elements that are not stock components.
- `canvas.json`: the position of the artboards on the design canvas; not needed to view them.
- `ds/adw/`: the Adwaita design system the prototype is built on: tokens, components, symbolic
  icons and fonts.
- `assets/`: the one file uploaded to the design, a placeholder for the application icon.
- `support.js`: the runtime that renders the components in a browser; not part of the design.

Each `.dc.html` file is a design component: an `<x-dc>` template followed by a small logic class.

## Export

Exported from the design canvas "Podokes prototype" three times:

- on 2026-10-03, after three review rounds;
- on 2026-12-07, as of round 5 (version `1798111274-6ca0`), which names fio in every shared result;
- on 2027-01-01, as of round 7 (version `1798801536-a976`), which adds the grid, a second view of a
  finished quick test, with 16 states. `ResultGrid.dc.html` is new, and `Main.dc.html`,
  `RunView.dc.html`, `Notes.dc.html`, `podokes.css` and `canvas.json` changed.

The files are replaced by a new export only, never edited by hand. The line numbers that
[`ui.md`](../../docs/internal/ui.md) cites are those of the first export, which commit `bc1ae19`
has. Since then those of `Main.dc.html` have moved from line 472 on, by up to 75, and those of
`RunView.dc.html`, `Notes.dc.html` and `podokes.css` have moved too.

The files are byte-identical to the canvas, with one exception: `Main.dc.html` and
`ResultCard.dc.html` refer to the icon placeholder as `assets/e0928fab1d8981bb3af512ed4541210c.svg`, where the canvas has
`/_blob/e0928fab1d8981bb3af512ed4541210c` (four places). `support.js` is the runtime of the canvas
under the name the pages load it by.

## Viewing

Serve the folder and open `Main.dc.html`; browsers block the scripts over `file://`.

```sh
python3 -m http.server --bind 127.0.0.1 8000
```

Then open <http://127.0.0.1:8000/Main.dc.html>.
