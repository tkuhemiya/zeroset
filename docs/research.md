# Zeroset: research and spike results

25 December 2026

## Answer

Zeroset looks feasible on a CPU, but not every target holds. The camera decides it.

- **Fixed camera: both video targets are met.** Finals run at 55-68 fps and drafts at 376-459 fps, encoding included, when only a small part of the picture moves. A one-minute draft took about 4 seconds.
- **Moving camera: video is too slow today.** The medium garage renders and encodes at 11-13 fps against a target of 30. Drafts reach 73-79 fps against 300.
- **Preview and stills are close.** The preview renders in about 1.4 ms. The medium final still takes about 60 ms against 50.
- **AV1 is not the main risk.** Rendering is.

Everything below was measured on 4 virtual cores (Intel Xeon, about 3.75 GHz under load) unless marked as untested. The scene is a stand-in garage I wrote by hand: 131 shapes for light, 340 for medium and heavy.

![Heavy garage](img/garage-heavy.png)

## Results against the targets

| Output | Target | Light | Medium | Heavy |
|---|---|---|---|---|
| Final still, 1080p | 50 ms | 39 ms | 57-62 ms | 82 ms |
| Final video, moving camera | 30 fps | 20-21 fps | 11-13 fps | 8 fps |
| Final video, fixed camera | 30 fps | not run | **55-68 fps** | not run |
| Draft video 540p, moving camera | 300 fps | not run | 73-79 fps | not run |
| Draft video 540p, fixed camera | 300 fps | not run | **376-459 fps** | not run |
| Preview, 256x144, render only | 2 ms | not run | **1.4 ms** | not run |

- Video figures include encoding. Clips were 2 to 10 seconds, except one full-minute fixed-camera draft, which gave the 459 fps.
- In the fixed-camera test, moving parts touched 9% of the screen. More motion means less gain.
- As a complete command, a preview took 6.3 ms, of which 1.4 ms is the cost of starting any program here. That is unoptimised.
- "Heavy" has reflections but no see-through glass, so real glass will cost more.
- These are AVX-512 timings. On AVX2, the medium still takes 64 ms and the heavy one 95 ms.

The draft target is the hardest one in the spec. It asks for 2.5 times as many pixels per second as the final. Encoding alone tops out near 540 fps, so 10x realtime leaves less than half the machine for rendering.

## What made it fast

Medium still, 1080p, 4 cores:

| Step | Time |
|---|---|
| Brute force, no shadows or smooth edges | 1,388 ms |
| World grid that prunes the scene per cell, with shadows and smooth edges | 138 ms |
| Reuse the grid for still parts, clear shadow rays by block, reuse colour at edges | 105 ms |
| Replace the grid with shape lists per 8x8 pixel tile | 90 ms |
| Narrow the shadow casters in two steps, vectorise edge smoothing | 57 ms |

**The tile lists are the core idea.** For each small tile, find the shapes whose boxes the view cone crosses. Each ray then jumps to a shape's box and marches that one shape. The same method finds what can shade a tile. The grid is still needed for reflections, whose rays scatter.

The lists also record what each tile depends on. That is what makes the fixed-camera mode work: a tile is redrawn only if a moving shape crosses its view cone or its light cones. In the frame compared, the result matched a full redraw except for 0.0003% of values.

## Decisions this supports

1. **Give the engine whole shapes, not single math operations.** An interpreter with box, cylinder and torus instructions ran within about 15% of compiled code on small shape lists. One instruction per math operation was 6 to 10 times slower.
2. **Start without a JIT compiler.** It would only help scene math that isn't built from known shapes. If that matters later, it needs a hand-written AVX2 emitter: [Cranelift](https://github.com/bytecodealliance/wasmtime), the usual Rust choice, is [reported to emit only 128-bit vectors](https://github.com/theSherwood/temen/issues/3418).
3. **Have the compiler derive two facts for every function:** a bounding box, and how fast its value can change. Tile lists need the first. Safe marching needs the second. A function without a known box would land in every tile's list.
4. **Have the compiler mark what depends on time.** The fixed-camera mode and grid reuse both rest on this.
5. **Use SVT-AV1 4.3, linked in, and split clips into one segment per core.** At 540p this encoded at 536 fps against 279 fps with the encoder's own threading, for 1% more data. At 1080p the encoder's own threading gives about 160 fps, roughly a fifth of the realtime budget.
6. **Target AVX2 and treat AVX-512 as a bonus.** It gained 0 to 15%. The one frame compared was identical on both.

Repeat runs and different thread counts also gave identical pictures, and repeat encodes gave identical files.

## Suggested changes to the spec

- **Split the video targets by camera.** Keep today's numbers for fixed cameras. For moving cameras, realtime finals are a goal for the medium garage, not a promise.
- **Lower the moving-camera draft target,** or shrink the draft. 540p runs at about 2.5x realtime today and 360p at 5.3x.
- **State the preview target as a full command,** because that is what an agent waits for.

## What the published research offers

| Work | Finding | Use here |
|---|---|---|
| [Lipschitz Pruning](https://wbrbr.org/publications/LipschitzPruning/) (Eurographics 2025) | Prunes a scene per cell using slope limits, without interval arithmetic. Up to 629x on a GPU | Built and measured: this is the grid |
| [Synchronized tracing](https://arxiv.org/abs/2304.09673) (Zanni, 2023; [journal version](https://doi.org/10.1145/3702227)) | Shape lists per screen tile, no preprocessing when shapes move | Close to the tile lists, which I reached separately |
| [Accelerating Signed Distance Functions](https://perso.liris.cnrs.fr/eric.galin/Articles/2025-lod.pdf) (2025) | Cheap stand-ins and detail levels inside the scene tree. 4x to over 1,000x on a CPU | Untested. Best lead for forests and far detail |
| [The Prospero Challenge](https://www.mattkeeter.com/projects/prospero/) (2025) | The fastest CPU entry uses whole-shape instructions | Agrees with decision 1 |
| [Render-context encoding](https://iphome.hhi.de/eisert/papers/icip10b.pdf) (2010) | Passing the renderer's motion to the encoder saved about 25% of encoding time in H.264 | Low priority, since encoding is not the bottleneck |
| [Occlusion-point reuse](https://arxiv.org/abs/2607.23122) (July 2026) | Shares shadow samples between neighbouring pixels, on a GPU | Untested. Aimed at soft shadows |
| [Frontier3DBench](https://arxiv.org/abs/2611.09017) (November 2026) | Agents' interactive worlds score 83/100 on single mechanisms but 21/100 on motion clearance | See below |

I found no published CPU renderer that meets these video targets with a moving camera.

**An opportunity from the last row.** Distance functions can measure gaps between shapes directly. `check` could report shapes that overlap, float or collide during a clip, without rendering. Agents appear to need exactly that. This is my inference and is untested.

## Closing the moving-camera gap

Finals need to be about 2.5 times faster on the medium garage. In order of expected value, all untested:

1. **Reuse shading between frames.** Normals, shadows and colour take about 65% of the main pass. For matte surfaces they don't change when only the camera moves. The risk is blur or flicker.
2. **Solve flat and round shapes directly.** Boxes, spheres and cylinders have exact ray formulas, so they need no marching.
3. **Skip shadow work across whole tiles** that are fully lit or fully dark.
4. **Tune edge smoothing,** which is 29% of the medium still.

Even together these may not reach realtime on the heavy garage.

## Not settled

- **Edge quality.** The fast method smooths most edges but leaves some very thin lines dashed. Retracing those pixels fully looks better and costs more.
- **Not tested:** see-through glass and bending, frosted blur, scatter and fog at forest scale, configurable style, 2.5D scrolling, MP4 writing, PNG speed, and scene math outside the built-in shapes.
- **The language and the agent loop** have not been tried at all.

## Recommended next step

Spike shading reuse with a moving camera before designing the engine. It is the one result that could change the video promise. Then freeze the engine's instruction set and start on the language.

To rerun the numbers, see [spikes/README.md](../spikes/README.md).
