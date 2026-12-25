# Lessons

Test results that should shape the real engine. Only things the code can't tell you. Timings are from 4 virtual cores and drift by 15-20%.

## Worked

- **Compiled plain math beats hand-written shapes.** Ten boxes took 30 ns against 51. An interpreter took 499.
- **Knowing how sharply a formula can bend** gives much longer safe steps than steepness alone.
- **Region programs for bundled rays** cut camera ray time by about 40%.
- **Redrawing only what an edit can reach** made edits to one object 4-7x faster at 1080p. After 104 random edits, at most 0.012% of pixels were visibly off.
- **Saving values nobody reads yet.** Adding outlines took 105 ms with depth already saved, against 777 ms without.
- **Shadows for one pixel in 16,** with a fallback to full rays, cut drawing from 649 to 519 ms with 0.07% of pixels visibly off.
- **One video segment per core** encodes 540p at 536 fps with SVT-AV1, against 279 fps with its own threading.

- **Adding up small lights along the ray, not tracing them.** Drawing 200 specks of dust as light took a scene from 1.47 s to 0.52 s, together with proven steepness for the library's flat shapes. As tiny solid balls, dust took 70% of the drawing time.
- **A small model can build a 3D scene.** Haiku made the first barn in 43 tries and 24 minutes. It stops early, so it needs specific notes on what looks wrong.

## Didn't work

- **Region programs for shadow rays:** up to 2.3x slower.
- **Guessing the closest approach between steps:** drew false dark bands.
- **Taking longer steps and backing up when they fail.**
- **Reusing whole colours between video frames:** moving the data cost more than it saved. Reusing only shadows gained about 3%.
- **AVX-512:** 0-15% faster in the garage test. AVX2 is enough to start with.
- **Compressing saved work with zlib:** about 3 seconds on one core at 1080p.

## Where the next speed is

- **The engine should find surrounding boxes itself.** `any` hides its shapes in one part, so the barn scene takes 2.6 s without hand-made boxes and 0.5 s with them. A box that is too small silently cuts things off.
- **Shadows are the largest ray cost,** then camera rays. Smoothing edges takes about a third of drawing time for 2% of the pixels.
- **Saved shadows could help camera moves; saved empty space can't.** Telling every ray where it will land cut total work by only 1.7x, mostly from sun shadows. That is about the ceiling while every surface is still found exactly.
- **Saved ray answers work.** For each 8x8 block and kind of ray, the engine keeps a hash of what went in and what came out. A ray is followed again only if its input changed or something moved near its path. At 1080p, before and after: sun colour 879 to 287 ms, sand colour 527 to 164, fog 745 to 282, sun direction 905 to 567, moving the ruin 246 to 175. The camera gains nothing. `check_edits.py` compares long chains of edits with drawing from scratch.
- **`gather` skips and stretches.** A region program proves where a bundle of rays meets nothing. Elsewhere each step looks at three points and is as long as the stuff there allows. Errors against 4096 plain steps: 0.03 levels of 255 on average. My own hand-written loop had the sign of the loss wrong and still looked fine, which is one more reason for the compiler to do it.
- **An average of averages is one average.** With a lens, a rough mirror and a big lamp inside each other, tries multiply. If the inner average is only added and scaled, one inner try for each outer try gives the same answer. The compiler checks that and does it: 6.2 s became 0.97 s at 1280x720, with a stricter limit for stopping.
- **Neighbouring pixels should make the same try together.** Their rays then run side by side and share the work. A small random nudge per pixel hides that the tries are shared.
- **Stopping early shows as contour lines.** Eight tries that agree can still all miss a thin edge. The limit was set by comparing with 1024 tries, not by eye.
- **Work out only what is read.** Depth and facing were averaged through the lens although nothing used them. Leaving them out halved the time.
- **Measure before building.** A `place` primitive for moves sounded right, but analysis was only 14 ms of 220.
- **Setup alone takes 13-25 ms,** several times the whole preview target.

## Known faults in the spike

- Speckles in the tower's seams, cause unknown.
- `repeat` only sees the shape in its own cell, so shade stops at cell edges.
- The steepness proof misses jumps in repeated patterns.
- Skipping work visibly changes 0.02-0.05% of pixels. It should change none.
- Saved machine code is run as it is, so its folder must be private to the user.

## What agents get stuck on

From the full record of two Haiku runs: 297 tool calls and 86 versions of the 3D scene, replayed one by one.

- **Drawing isn't the slow part.** Tools took 5% to 15% of the time. The rest was the model reading, thinking and writing, so fewer and shorter turns beat faster pixels.
- **A picture can't show what's missing.** The barn's doors were hidden inside a wall for 25 versions before a zoom showed it. A goose sat behind the barn for the last 20, and nobody noticed. A list of what can't be seen catches both at once.
- **Why something is dark is a question for numbers.** "The geese are dark" took five more pictures and four changes. The values at one pixel answer it: inside the beam, but facing away from the light.
- **Raw numbers don't help, named ones do.** A full grid of pixels is far longer than the picture. A line for each named thing is short, and it says what to change.
- **Agents write their own tools when ours are missing.** The Python was almost all edits: the same small replace helper was written out 49 times. Pixel statistics were 5 calls, all in the flat round. So changing the scene is now part of the tool.
- **Test a tool the way agents use it.** `| head -1` stopped `try.py` before it wrote its log, so tries went missing for a whole round.
- **Every version of a run is a test case.** Replaying an agent's edits gives real, half-broken scenes to check new ideas on.

With facts and editing built in (round three, a fresh Haiku on the same scene, one run, so a hint and not proof):

- **It stopped writing its own tools.** 88 commands and no Python helpers, against 49 before. 64 edits took 37,000 characters, against 104,000 for 83 edits.
- **It kept going.** All 80 tries, where the round before stopped at about 18 of 100.
- **Facts found causes in one step:** lights buried in a rim, a pale roof from the moon's edge light, orange on walls from a window's spill.
- **Facts can't say "reads as grass".** Grass took about six tries and geese about seven, judged from pictures alone. `--list` now says how far a thing stands out from what is around it, which covers part of this.

From a hatchback in ink (a fresh Haiku, 81 tries, one drawn reference):

- **The language decides the shape.** With only `extrude` for bodies, it made a flat side view pushed out sideways, and wrote that it couldn't do better. `curve` and `hull` now describe a body by a few lines.
- **An overlay of outlines found what eyes didn't.** Errors of 15 to 30 pixels showed at once, after 30 tries without. It's now `--overlay`.
- **The average difference misleads near the end.** It got worse for changes that looked better, and couldn't see lights or lettering.
- **Examples are copied over warnings.** It read that `screen` is wrong for picked colours, then copied an example that used it. Eight tries went by with every colour off.

From the same hatchback again, now with curves and `--overlay` (another fresh Haiku, 64 edits):

- **An extra way to look can replace the main one.** It used `--overlay` for almost every edit and never saw both pictures side by side, because that mode skipped them. Outlines are now a third picture in every try.
- **A thick pen hides good work.** The "6" on the door looked like a smudge, and a thinner line made it readable with no other change.
- **Agents report what they meant to draw.** It said 80 tries and a white 6. The record says 64 edits, and the 6 couldn't be read. Counts come from logs, and results from pictures.
- **Both cars lost tries to a guessed camera.** `--fit` now works it out from a few matching points.

## What glass taught the engine

The first real glass scene drew 17% of its pixels wrong. Three faults, all fixed:

- **Thin skins were stepped through.** Near a surface, the smallest step was longer than the distance that counts as a hit. A solid catches that, because its inside is negative. A skin has no inside.
- **Bounds overflowed.** Five squarings in a row passed what a number can hold, turned into "not a number", and a later `min` hid it. What could overflow is now worked out ahead and held back.
- **A sound bound can still be useless.** One stretch promised a slope no worse than 10^15, so rays crept and gave up. A stretch now never uses a looser slope than the whole part's. This also took the bottle from 7.5 s to 1.2 s.

**The exact picture needs checking too.** The shortcut-free mode stopped short of surfaces when a shape's slope bound was loose, so a right answer looked 5% wrong.

`spikes/look/check.py` compares every scene with its shortcut-free picture. A new kind of scene belongs in `scenes/checks/`.

## Worth going back to

- [Lightspeed](https://people.csail.mit.edu/jrk/lightspeed/lightspeed_preprint.pdf): a compiler that splits work into saved and live parts. The closest to our approach.
- [Cheaper stand-ins for distance functions](https://perso.liris.cnrs.fr/eric.galin/Articles/2025-lod.pdf): best lead for forests and far detail. Not tested.
- [Lipschitz Pruning](https://wbrbr.org/publications/LipschitzPruning/): shorter formulas per region of space.
- [Lean 4](https://github.com/leanprover/lean4): swaps slow definitions for proven faster ones. A model for adding speed rules in our library.

## Third hatchback: what the language lacked

A fresh small model, the same picture, 82 tries. Its car was still rough, but only one try failed to compile. The rest showed what the language and compiler lacked:

- **No way to put a flat drawing on a surface.** It wrote one 30-branch `if` chain that tested positions, repeating the same side test ten times. `stamp` now does this with flat shapes.
- **No angle function,** so no spring, only stacked rings. `angle_of` and `coil` now exist.
- **Silent blank pictures.** Its rays stopped before they reached the car. The compiler now says when every pixel is the same colour.
- **An error that named the symptom.** A camera given as a picture was told "this gives 6 values". It now says that it is a camera and how to use it.
- **It had to read the library to learn what helpers take.** `--print name` now shows a definition with its comment.
- **A distance that changes too fast still tears.** The first `coil` was wrong near its middle, and `check.py` caught it. `scenes/checks/marks.zs` keeps watch.

## Knight and dragon, round one: what the language lacked

A fresh small model, no reference, 30 tries. The dragon was made of sausages.

- **No tapering tube along a curve.** Necks, horns, tails, legs and fingers all need one, and only straight pieces of constant width existed. `limb` is a smooth tube through points that each have their own thickness.
- **No thin skin between points,** so a wing was one flat board. `sheet` hangs between three points, and can sag.
- **Rows of things along a curve: place each copy, don't fold space.** Folding space around the curve tore and took 46 s. Working out each place before drawing is exact, and a creature with 18 spines and two wings draws in 64 ms at 1600x900.
- **`[...point, r]` is what one writes without thinking.** Records had `...` and lists didn't. Now both do.
- **A minimum number of tries becomes the number of tries.** Give a checklist instead.

## Before a photo of a coast with pines: try the hard parts first

Instead of letting a small model find the walls, I built the photo's hardest parts first: needles against the sky and beams of sunlight.

- **One pine took 42 s, and then 0.65 s.** A moved `egg` had no box the compiler could prove, so every ray looked at every clump. The library already promised that its distance changes no faster than you move. One sample in the middle and that promise now prove a whole region empty. Every scene made of eggs gains.
- **More than ten parts without a box crashed the compiler.** The knight had run into this in round two. The limit is now 24, and past it the message says what to wrap.
- **Sunbeams need no new primitive.** `average` over places along the ray, with a `trace` to the sun from each, gives them. Simple stand-ins for the leaves and a quarter-size picture take them from over 60 s to under 1 s.
- **`scattered` and `bristles` fill a shape with small things,** each one different. The rows of the grid show unless each clump turns its own grid.
- **An example in the guide was wrong** (`hash2(...).x`) and cost a small model a try. Lines outside the tested blocks need checking too.
