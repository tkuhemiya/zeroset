# Spike: one picture, from text to pixels

The first scene written in the language and rendered end to end. The engine contains no shapes, materials, lights or effects. All of them are in [`lib.zs`](../spikes/look/scenes/lib.zs) (145 lines) and [`islands.zs`](../spikes/look/scenes/islands.zs) (129 lines with all the looks and checks).

| `picture` | `cartoon` | `neon` |
|---|---|---|
| ![Dusk](img/islands-picture.png) | ![Cartoon](img/islands-cartoon.png) | ![Neon](img/islands-neon.png) |

All three use the same world. Only the light and picture effects change.

## What it proves

- **Chaining works.** Space, shapes, surfaces, light and picture effects are all plain functions joined with `|>`.
- **Lighting can live in the language.** The scene code asks to follow a ray and decides what to do with the answer. Soft shadows, dark corners, mirrored water, fog, ink outlines and glow are all written that way.
- **Settings can too.** Bounces, samples for smooth edges and picture sizes are ordinary values in the scene.

## What the compiler worked out alone

- Which part of the world each ray can land on, with a separate small program for each.
- When a ray isn't needed. Only water sends mirror rays, and only surfaces facing the sun send shadow rays.
- A box for each part that has one, and how steep it is along each axis.
- Math shared by several parts, done once.
- Guides that only limit a ray's step, which must not cast shade.
- How sharply a formula can bend, which gives much longer safe steps (see below).
- Which values stay the same all over a forest cell, so they are computed once per cell.

## Speed: better, still far from the target

Four virtual cores, AVX2. "Before" is the first version of this spike, measured back to back with the current one.

| Whole command | Before | Now | Target |
|---|---|---|---|
| 1920x1080 | 836 ms | 699 ms | 50 ms |
| 960x540 | 300 ms | 300 ms | - |
| 256x144 | 74 ms | 80 ms | 2 ms |

| Drawing only, 1080p | Before | Now |
|---|---|---|
| `picture` | 863 ms | 642 ms |
| `cartoon` | 469 ms | 362 ms |
| `neon` | 681 ms | 415 ms |
| `picture` without smooth edges | 560 ms | 427 ms |
| Shapes with simple light | 169 ms | 120 ms |
| The same without the forest | 71 ms | 80 ms |

Timings on this machine vary by 15-20%. This is a heavier scene than the garage, so the two can't be compared directly.

**The picture also got more correct.** This compares 960x540 pictures with a slow reference that skips nothing and takes tiny steps. It counts pixels that are visibly off.

| | Before | Now |
|---|---|---|
| Dusk, without smooth edges | 0.93% | 0.06% |
| `cartoon` | 1.48% | 0.12% |
| `neon` | 0.84% | 0.06% |

### What helped

- **Using the slope, not only the value.** Before, a ray assumed the ground could rise at its steepest right away, so it crept. Now the compiler also proves how sharply a formula can bend. Value, slope and bend together give a much longer step that is still safe. Shapes that only bulge outward, and flat walls, need no allowance at all.
- **Forest cells as four flat walls.** Creeping up to cell walls was about 60% of all shadow steps. Now a ray jumps straight to the wall it will cross.
- **Regions for bundles of rays.** For rays that start close together, such as camera rays, the compiler builds a second program that says how low a formula can get anywhere in a region. This cut camera ray time by about 40%. It is slower for scattered rays, so the engine picks the method per bundle.
- **Computing each tree's own numbers once per cell.** About 10% on the dusk picture.

### What didn't

- Regions for shadow rays: up to 2.3 times slower.
- Guessing the closest approach between two steps: it drew false dark bands.
- Taking longer steps and backing up when they fail.

### What is left

- **Rays are still most of the time,** and shadows are the largest share.
- **Small pictures didn't gain.** Reading, planning and compiling a scene costs 20-25 ms before the first pixel. Previews need that work cached.
- **More tuning like this won't reach 50 ms for this scene.** That needs about 13 times more. Lower-resolution shadows help some (see below). Untried options: 16 values at a time on processors that have it, and fewer rays for smooth edges.

## Quality chosen by the scene

`sparse` in `lib.zs` works out shadows and dark corners for one pixel in 4 or 16. A pixel then uses its neighbours if they lie on the same surface and agree, and follows its own rays if not. It is ordinary library code; the engine did not change.

| Dusk at 1080p, drawing only | Time | Pixels visibly off from full quality |
|---|---|---|
| Full quality | 649 ms | 0 |
| `picture_half`: one in 4 | 564 ms | 0.02% |
| `picture_quarter`: one in 16 | 519 ms | 0.07% |
| One in 16, always trusting same-surface neighbours | 430 ms | 0.34% |
| The same, without smooth edges | 308 ms | 0.92% |

It doesn't help at 640x360 and costs a little at 256x144. Finding the visible surface, mirrored water and smooth edges are now most of the time.

## Cheap looks for checking a shape

![The tower as a drawing, clay, flat colours and a cut](img/tower-checks.png)

`drawing`, `clay`, `facing`, `colours` and `cut_through` are also plain library functions. `sides` shows the front, right side, top and corner in one picture. None of them follows light rays, and `cut_through` follows no rays at all.

| Whole command, tower only | 256x144 | 640x360 | 1920x1080 |
|---|---|---|---|
| `cut_through` | 7 ms | 12 ms | 39 ms |
| `clay` | 13 ms | 19 ms | 56 ms |
| `drawing` | 14 ms | 23 ms | 89 ms |
| `colours` | 16 ms | 25 ms | 91 ms |
| The finished dusk scene, for scale | 87 ms | 216 ms | 689 ms |

## Known faults

- **Speckles in the tower's seams,** found with the views above. The cause hasn't been looked into.
- `picture_quarter` leaves a few small dots along the edges of soft shadows.

- **A faint straight line crosses the large tree's shadow.** The slow reference shows it too. `repeat` only looks at the shape in its own cell, so a tree stops darkening the ground at its cell's edge. The fix belongs in the library.
- **Skipping work still changes 0.02-0.05% of pixels visibly.** It should change none.
- Stars are square, and thin faraway detail is noisy.
- The scene writer still has to add `within` and a few steepness facts for speed.
- Only one scene has been tried, and nobody but its author has written in the language.
- Not tested: see-through glass, bounced light from surfaces, video, 2.5D.
