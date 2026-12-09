# LogForge-SIEM design decisions

This file records the decisions behind the interface. Every value below also
exists in code, and most of them are checked by a test in `src/ui`. When a
value changes, the table and the test change in the same commit.

The direction in five lines: dense operational text on a neutral canvas, white
or near-black; no brand hue, so the only colour on screen is colour that means
something; flat surfaces at rest and depth only where it says "this floats above
the page"; motion that follows the pointer and never blocks the next action;
every label a sentence case phrase a new analyst can read without a glossary.

## Colour

There is no brand hue. The interface is drawn in neutral grey, and the only
colour on screen is colour that carries meaning: severity, the eight
categorical data colours, and the per-entity colours stored in the database.

### Surfaces and type, per theme

| Token | Light | Dark | High contrast |
| --- | --- | --- | --- |
| `base` (canvas) | `#FFFFFF` | `#1E1E1E` | `#0A0A0A` |
| `rail_sunken` (navigation, darkest) | `#E9E9E9` | `#141414` | `#000000` |
| `surface` (panels) | `#F3F3F3` | `#252526` | `#141414` |
| `raised` (cards, the travelling tile) | `#FFFFFF` | `#2D2D2D` | `#1C1C1C` |
| `hover` | `#E8E8E8` | `#2C2C2C` | `#262626` |
| `selected` | `#E6E6E6` | `#393939` | `#333333` |
| `border` (separators) | `#D4D4D4` | `#3C3C3C` | `#FFFFFF` |
| `component_border` (control outlines) | `#888888` | `#858585` | `#FFFFFF` |
| `text_on_base` / `text_on_surface` / `text_on_raised` | `#1A1A1A` | `#FFFFFF` | `#FFFFFF` |
| `text_secondary` | `#5F5F5F` | `#B8B8B8` | `#D8D8D8` |
| `primary` / `text_on_primary` | `#1A1A1A` / `#FFFFFF` | `#FFFFFF` / `#1A1A1A` | `#FFFFFF` / `#0A0A0A` |
| `focus` | `#1A1A1A` | `#FFFFFF` | `#FFFFFF` |

The navigation rail is always the darkest surface in its theme, and the
travelling lens that marks the selected item is always lighter than the rail it
slides over. The ordering base → surface → raised holds in both themes; a test
asserts it rather than a comment.

Two border tokens exist because one cannot do both jobs: `border` separates
regions at about 1.5 to 1 (visible but quiet), while `component_border` draws
the outline of an input, a switch or a chip and therefore has to reach 3 to 1
against the surface behind it.

### Icons

Icons are monochrome by default and take the surrounding text colour, so the
rail, the toolbar and the tables stay grey. Settings → Appearance offers a
**Colourful** mode with one colour per navigation category:

| Category | Dark default | Light default |
| --- | --- | --- |
| overview | `#4A9EFF` | `#3E86D8` |
| search | `#4A9EFF` | `#3E86D8` |
| saved_queries | `#6FA8FF` | `#4C7FC4` |
| sources | `#3DD6C4` | `#2A9387` |
| schema | `#8FD694` | `#4F8A54` |
| detections | `#C08CFF` | `#9B71CE` |
| alerts | `#FF6B6B` | `#D85A5A` |
| cases | `#FFB454` | `#AA7838` |
| dashboards | `#5ADB7F` | `#3C9255` |
| retention | `#D9A05B` | `#9A6B34` |
| notifications | `#FF9558` | `#BF6F41` |
| audit | `#9AA4B2` | `#7C8490` |
| settings | `#A0A0A0` | `#848484` |
| about | `#B0B0B0` | `#6E6E6E` |

Every entry clears 3 to 1 against the rail, the raised travelling tile and the
hover fill. A colour the user picks is checked against all three surfaces and
lifted towards white (dark themes) or black (light themes) until it clears 3 to
1; it is never silently swapped for something unrelated. **Reset** drops every
override and returns to the table above. The setting lives in the config file,
so the GUI, the TUI and `logforge config icons` all read the same values.

### What is allowed to be coloured

| Meaning | Palette | Fixed or user-controlled |
| --- | --- | --- |
| Severity | `SeverityPalette` | Fixed. Always paired with an icon and a label. |
| Categorical series | `CategoricalPalette` (8) | Fixed meaning per slot. |
| Entities (hosts, users, categories) | `golden_angle_oklch_pair` | User-editable, stored per row in `category_colors`. |
| Navigation icons | `IconColorDefaults` | User-editable, monochrome by default. |

Nothing else is coloured. There are no hue gradients, glows, coloured shadows,
tinted greys or accent palettes, and no theme carries a blue cast: a test reads
every neutral token and fails if a channel spread exceeds 3 of 255.

### Contrast rules, enforced in `src/ui/src/theme.rs`

- Text reaches at least 4.5 to 1 on base, surface and raised, in Light, Dark
  and High contrast.
- Control boundaries and focus rings reach at least 3 to 1 on the surface they
  are drawn on.
- Every icon colour reaches at least 3 to 1 on the rail, the raised tile and
  the hover fill.
- A glass tint composited over the worst-case backdrop keeps body text at
  4.5 to 1 and is itself neutral.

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

The gallery renders the cross product that the rest of the check needs to see:
eight screens, both breakpoints, both materials, both themes and both icon
modes. Icon mode is a rendered axis rather than a setting applied at paint
time, because a rail that reads well in monochrome can lose contrast once each
category takes its own hue, and that failure is only visible as pixels. The
manifest lists the mode beside the theme, and a test compares the two images
of one screen so a mode that stops painting differently fails the build.
`./scripts/render-images.sh` also writes the four README screens in both
themes.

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
