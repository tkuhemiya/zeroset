# Spike: one picture, from text to pixels

The first scene written in the language and rendered end to end. The engine contains no shapes, materials, lights or effects. All of them are in [`lib.zs`](../spikes/look/scenes/lib.zs) (101 lines) and [`islands.zs`](../spikes/look/scenes/islands.zs) (about 105 lines for the scene and all three looks).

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

## Speed: far from the target

Four cores, AVX2.

| Size | Whole command | Target |
|---|---|---|
| 1920x1080 | 0.86-0.96 s | 0.05 s |
| 960x540 | 0.30-0.32 s | - |
| 256x144 | 0.09 s | 0.002 s |

This is a heavier scene than the garage: endless ground and forest, soft shadows, reflections and procedural clouds. The two can't be compared directly.

Drawing time at 1080p as things are removed:

| Version | Time |
|---|---|
| Full picture | 775-820 ms |
| Without smooth edges | 535-565 ms |
| Shapes with simple light, no shadows or reflections | 170-175 ms |
| The same without the forest | 70-85 ms |

- **Following rays was 87% of the time** when last measured; shading was about 7%.
- **It started at 4.0 s.** Finding boxes, using steepness per direction, turning `if` into a real skip and sharing math brought it to about 0.8 s.
- **Reading and planning the scene takes 20-25 ms** before the first pixel, plus about 10 ms of compiling. That alone is over the preview target, so programs need to be cached or built faster.
- Taking longer steps and backing up when they fail made it slower, so it was removed.

## Known faults

- **Repeated patterns can break at cell edges.** A faint straight line crosses the large tree's shadow. The proof of steepness doesn't see these jumps.
- **Skipping work changes 0.06% of pixels visibly,** mostly on the distant shore. It should change none.
- Stars are square, and thin faraway detail is noisy.
- The scene writer still has to add `within` and a few steepness facts for speed.
- Only one scene has been tried, and nobody but its author has written in the language.
- Not tested: see-through glass, bounced light from surfaces, video, 2.5D.
