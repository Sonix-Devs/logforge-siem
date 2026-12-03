# LogForge-SIEM design decisions

This file records the decisions behind the interface. Every value below also
exists in code, and most of them are checked by a test in `src/ui`. When a
value changes, the table and the test change in the same commit.

The direction in five lines: dense operational text on a near-black canvas;
one accent colour for actions and one for severity; flat surfaces at rest and
depth only where it says "this floats above the page"; motion that follows the
pointer and never blocks the next action; every label a sentence case phrase a
new analyst can read without a glossary.

## Colour

| Role | Value | Where |
| --- | --- | --- |
| Light base | `#F6F7FA` | `ThemeTokens::brand_light` |
| Light surface | `#FFFFFF` | `ThemeTokens::brand_light` |
| Dark base | `#0D1320` | `ThemeTokens::brand_dark` |
| Dark surface | `#121A2B` | `ThemeTokens::brand_dark` |
| Text | near black `#0B0F14` or pure white | `text_on_base`, `text_on_surface` |
| Accent | `#3556BD` dark, `#1E3A8A` light | `brand` |
| Accent visible on the canvas | `#E0A526` | `highlight` |

There is one neutral ramp, three text roles (base, surface, muted border) and
one accent per theme. Text is never a tinted grey; the only greys are the
borders, drawn at 6 to 10 percent of the text colour. There are no hue
gradients, glows, coloured shadows or colour blobs anywhere in the interface.

Contrast is checked by `src/ui/src/theme.rs`: text on base, surface, brand and
highlight reaches at least 4.5 to 1 in all three themes and all five palettes,
non-text borders reach at least 3 to 1, and severity colours reach at least
3 to 1 against their surface.

## Type scale

| Name | Size |
| --- | --- |
| Caption | 12 |
| Label | 13 |
| Body | 14, 15 |
| Title | 17 |
| Headline | 22 |
| Display | 28 |

The canvas renderer draws an 8-pixel bitmap face scaled by whole numbers, so
the sizes above are used for the vector and window targets. Numbers in tables,
durations and counters are tabular so columns do not shift as values change.

## Radii

One scale: 6, 10, 14, 20, 28. A nested surface subtracts the padding of its
parent: `RadiusScale::child(radius, padding)`. A card at radius 20 inside a
panel with 8 units of padding is drawn at 12. This keeps the two curves
concentric instead of crossing, which is what makes a nested surface look
placed rather than stuck on.

Shapes are drawn with a squircle, not a quarter circle. `Squircle::new(width,
height, radius, smoothing)` interpolates from a circular corner
(`smoothing = 0`) to a superellipse with exponent 5 (`smoothing = 1`).
`Squircle::from_radius` maps the radius onto the smoothing so the small radii
stay close to a circle and the large panels get the fuller corner. The
`Canvas` fills and strokes it per scanline from a closed-form half-width, so a
full-window panel costs one loop per row and no allocation.

## Grid, spacing and row heights

Everything sits on a 4-pixel grid: `GRID` is 4 and `snap_to_grid` rounds to it.
Spacing steps are 4, 8, 16, 24 and 32. Row heights are 32, 40 and 48: 32 for a
compact list row, 40 for a standard table row, 48 for a row with two lines.

## Surfaces: Solid and Glass

Two looks. A surface is Solid (opaque fill, one border) until something makes
it float above the page: the command palette, menus, popovers, toasts, the
inspection drawer and the nav rail when it is open. Those may be Glass.

Glass is a stack of six effects, in this order:

1. A real sample of what is behind, downsampled before blurring.
2. A blurred copy of that sample: radius 16 for a backdrop, 20 for a panel,
   24 for a card, 32 on a 5-times downsample for a floating surface.
3. A tint at 96 to 128 alpha, chosen from the theme's own lightness so the
   text painted on top keeps its 4.5 to 1.
4. A specular response that follows the pointer, at 26 to 34 alpha.
5. An edge highlight of 38 to 52 and an inner shadow of 30 to 36, so the
   surface has a lit top edge and a seated bottom edge.
6. A shadow whose size grows with the surface: 8 to 16 units of offset and
   20 to 36 of blur, never a colour, only black at low alpha.

Glass is never placed on glass: `material_for` returns Solid whenever the
parent surface is already Glass, and a backdrop is never glass. Depth comes
from the layer, not from stacking two materials.

Fallbacks, all decided by `choose_look`:

| Situation | Result |
| --- | --- |
| The system asks for reduced transparency | Solid |
| High contrast is on | Solid, and the theme switch already picks it |
| The blur would cost more than half the frame budget | Solid |
| The user pinned Glass and it fits the budget | Glass |
| The user pinned Glass and it does not fit | Solid |

`LookPreference::Automatic` is the default. It asks for Glass only when the
floating recipe measures at or under half of the 8 ms frame budget for the
area being drawn; otherwise the window is Solid. The estimate is
`GlassRecipe::frame_cost_ms`, which counts two blur passes over the
downsampled area.

The GPU shader that draws these materials in the windowed build is described
in `docs/ARCHITECTURE.md`. The CPU canvas in `src/ui` keeps the Solid path; it
exists for the gallery, the screenshots and the tests, and it never tries to
fake a blur.

## Motion

Motion uses springs, not durations, except for the two short fades.

| Motion | Response | Damping |
| --- | --- | --- |
| Move, resize, the travelling lens | 0.4 s | 1.0 |
| Momentum, rubber band back | 0.3 s | 0.8 |

Interruptions start from the current presentation value with the current
velocity, never from the ideal value: `SpringState` carries both, and
`retarget` keeps them. A spring is settled when the displacement and the
velocity are both under 0.001, at which point it snaps to the target.

A drag that ends with velocity projects where the gesture was going:
`project(velocity, 0.998)` and `projected_target` snap to the nearest stop.
A drag past an edge resists with `rubberband`, which is symmetric and
approaches a limit instead of a hard wall. Hysteresis is 10 pixels, so a
selection does not flicker when the pointer sits on a boundary.

Press feedback is drawn in the same frame as the pointer-down: the target
scale is 0.97 over 100 ms. Nothing in the interface waits for pointer-up
before it reacts.

Reduced motion turns every one of these into an instant change: the spring is
not stepped, the rail becomes a solid tile without a lens, and the staggered
label appears in place. Transitions are only on transform, opacity and colour;
no layout property is animated.

## Icons

One set, drawn as lines in code at 1.5-unit stroke on a 20-unit box with
rounded caps. There are no filled icons, no second family, and no icon font.
An icon only appears next to a label, except in the nav rail when collapsed,
where the icon carries an accessible name.

## Writing

Sentence case, no exclamation marks, no "simply", no "just". Buttons name the
action: "Save view", "Export 12 events", not "OK". A toast that can be undone
says what was undone and keeps its undo action for 8 seconds; a confirmation
dialog only appears when the action cannot be undone. Form errors appear
inline under the field that failed, before the form is submitted where the
field can be checked locally.

## What this file does not cover

Screenshots and the social preview are rendered by the `ui-gallery` binary in
CI. The windowed GPU path is verified by the build and its tests; the visual
result of the shader cannot be reviewed in this environment, so it is
described here and in `docs/ARCHITECTURE.md` rather than claimed.
