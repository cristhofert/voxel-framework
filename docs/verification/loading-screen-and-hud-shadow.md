# Loading screen below 100% and the HUD text shadow

Request #119: two points of the `ui-styling` change (0.13.7) that its
verification left unchecked in a window
(`openspec/changes/archive/2026-12-06-ui-styling/archive-report.md`,
"Never verified").

Looked at on 2026-12-08, on the code of 0.13.10 (`dev` at `ffd4d2f`), Linux,
X11, NVIDIA GTX 1050 Ti, window of 1280×720 at scale 1.

## How to repeat it

The `ui_styling` example shows both things and nothing else: a flat plane of
snow seen from above, the loading screen with a `LoadingScreenLayout`, and
one retained HUD text element with a transparent panel in the middle of the
screen.

```sh
cargo run --example ui_styling --features automation -- \
    --automation examples/automation/ui_styling.json --generation-delay-ms 60
cargo run --example ui_styling --features automation -- \
    --automation examples/automation/ui_styling.json --generation-delay-ms 60 --text-shadow
```

Each run leaves in `./automation/`: `loading-early.png` and `loading-mid.png`
(asked for 10 and 70 frames after the heading appears), `hud.png` (after the
world is ready), a `ui_list` next to each, and `report.json`.

`--generation-delay-ms` makes every chunk generation wait, so the loading
screen stays up long enough to be captured. Which value a loading screenshot
shows depends on the speed of the machine: the first frames are slow while
shaders compile, and a screenshot is taken some frames after it is asked for.
In the run with the shadow the world was ready before the first screenshot,
so the loading screenshots of that run show the scene instead. The two
loading screenshots described below come from the run without the shadow.

## Loading screen below 100%

Layout: heading `Charting the field`, progress line
`{percent}% ({loaded}/{total} chunks)` at 18 px, bar 30% of the window wide
and 4 px high.

- `loading-early.png`: the heading on top, under it `43% (390/912 chunks)` in
  the smaller size, under both a thin bar whose green part covers 164 of its
  384 pixels (43%). Nothing overlaps.
- `loading-mid.png`: the same lines with `97% (881/912 chunks)`, the bar
  filled to 371 of 384 pixels. The heading did not move and the line stayed
  centered when its text grew.

The percentage, the counts and the length of the bar agree in both.

Seen on the way, not a defect of the layout: the overlay keeps its default
background, near-black at 95% opacity, and over bright snow the scene shows
through it. The HUD text behind the overlay is faintly visible under the
progress line in `loading-early.png`, and the shape of the terrain in
`loading-mid.png`. A game that wants the scene fully hidden sets an opaque
`LoadingScreenConfig::background_color`.

## Shadow on the text of a retained HUD element

The element is `HudPresentation::Text` with
`background_color: Some([0.0, 0.0, 0.0, 0.0])`, white text at 24 px, over
snow whose pixels are about `(231, 234, 236)`.

- Without `UiTextShadow`: the text is white on near-white. It can be read
  but with little contrast, and no pixel around the letters is darker than
  the snow (the darkest in the area of the text is `(231, 234, 236)`).
- With `UiTextShadow::default()` (black at 75%, offset 1, 1): every letter
  has a dark copy one pixel down and to the right; the darkest pixel in the
  area is `(124, 126, 127)`. The edges of the letters stand out from the
  snow. The text did not move: its rectangle is the same in both runs
  (`x 540, y 354, 216 × 29`).

## Not checked

- The shadow in the hotbar and the pickup notification over bright terrain:
  looked at on the day of the archive with the `minetest` example, not here.
- Hovered and pressed button outlines: request #118.
- Another resolution, scale factor or platform.
