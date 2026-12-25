# Saving work between runs

25 December 2026. Research, then a working test in `spikes/look` (run with `--save <folder>`). Results are at the end.

**The idea:** treat the whole picture as one graph of math. Take longer on the first run, save each result with the inputs it depends on, and recompute only what a change can reach.

## What stays true when something changes

| Change | Still true | Must be redone |
|---|---|---|
| Camera | Shapes, their boxes and steepness, compiled programs, shadows and dark corners on surfaces | Which surface each pixel sees, reflections, highlights, fog |
| One object's colour | All shapes and shadows | Colour where the object is seen or reflected |
| One object's shape | Every other object, and light the object can't reach | The object, plus its shadow, reflections and dark corners |
| The sun | All shapes, dark corners | Sun shadows and highlights |
| Picture size | Everything about the world | The pixels |

Today the camera, time and size are fixed numbers inside the compiled programs, so nothing survives between runs.

## Measured on the islands scene

**How much of the picture a change touches** (1080p dusk, without smooth edges or glow):

| Change | Pixels changed at all | Changed by more than 2 levels of 255 |
|---|---|---|
| Tower colour | 0.9% | 0.9% |
| Tower made thinner | 0.8% | 0.3% |
| Whole ruin moved | 2.1% | 1.9% |
| Sun moved a little | 55% | 24% |
| Camera moved a little | 69% | 23% |

The ruin is a small part of this view. A large object, or one that shades much of the scene, would touch more. A real system must also redraw a safe margin, because it can't know the exact pixels in advance.

**What known light would save.** With shadows and dark corners replaced by a constant, drawing fell from about 455 to 215 ms without smooth edges, and from about 745 to 425 ms with them. That is the most this part could save on a camera move, because looking up saved light isn't free.

An earlier test on the garage reused shadows between video frames. It matched well but sped a frame up by only 3%, because finding surfaces was the larger cost. Saved light alone won't make camera moves fast.

## Who does this already

| Who | What they save | What we can take from it |
|---|---|---|
| [Lightspeed](https://people.csail.mit.edu/jrk/lightspeed/lightspeed_preprint.pdf) (MIT and Industrial Light & Magic) | The compiler finds which math depends on the lights, runs the rest once and saves it | The closest match, see below |
| [Unreal's distance fields](https://dev.epicgames.com/documentation/en-us/unreal-engine/mesh-distance-fields-in-unreal-engine) and [Lumen](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-technical-details-in-unreal-engine) | A distance grid per object, built ahead of time, and light stored on nearby surfaces | Save per object, and keep light on surfaces instead of in pixels |
| [Dreams on PS4](https://advances.realtimerendering.com/s2015/AlexEvans_SIGGRAPH-2015-sml.pdf) | Sculptures made of math edits, turned into points and bricks | A warning: they called stored grids great for edits but terrible for loading and animation |
| [Unison](https://unison-lang.org/docs/the-big-idea) | Each definition is named by a hash of its content | An unchanged formula keeps its name, so its results stay valid |
| [Salsa](https://rustc-dev-guide.rust-lang.org/queries/salsa.html), used by rust-analyzer | A graph of questions and answers | If a recomputed answer comes out the same, stop there |
| [Bazel](https://bazel.build/remote/caching) | Results named by a hash of all inputs | Every input must be in the name. Bazel warns that untracked tools can cause wrong results |
| [Blood](https://github.com/anomalyco/blood) | Type checks, test results and compiled code | Reuses callers when only a function's body changed. It reports about 0.2 s to recheck a one-line change in 3.6 million lines |
| [Fidget](https://mattkeeter.com/research/fidget-2024.pdf) | Not a cache. It makes shorter programs for each region of space | Shorter per-region programs could be saved with an object |

**Lightspeed's numbers.** A film shot took 3,406 seconds to render. The first run of their system took 931 seconds. After that, changing one light gave a rough picture in 0.1 seconds and the full one in 2.7. They credit about 100x to splitting and saving, and another 20x to the graphics card. Their limits matter: camera and shapes were fixed, and it followed no rays. We would be going further than they did.

## What this could look like here

1. **Name every formula by its content.** The engine already merges equal formulas within a run. The names have to stay the same between runs.
2. **Turn camera, time and size into inputs**, so compiled programs survive a change to them.
3. **Save facts and programs per object:** boxes, steepness, bends, machine code.
4. **Save the world's geometry.** Remember which regions of space are empty and which formulas matter in each. Rays can then skip ahead, and the exact math still decides the final surface, so edges stay sharp.
5. **Save light on surfaces,** each piece with a list of the objects it depends on.
6. **Redraw only what changed** when the camera stays still.

Steps 4 and 5 would be filled in where rays actually go, because the land and forest never end.

**Risks**

- One forgotten dependency gives a wrong picture. Every saved result needs a test that compares it with a clean run.
- Saved light and geometry take memory and time to load.
- Fine shadow edges need fine storage, or a fresh ray where the stored values disagree.
- Reflections depend on the camera and can be saved only in part.

## Test results

Islands at dusk with edge smoothing and glow, whole command, 4 cores, medians in milliseconds. Timings vary by 15-20% on this machine. Each edit was made after a saved run of the original scene.

| | 1920x1080 | 640x360 | 256x144 |
|---|---|---|---|
| Without saving | 819 | 234 | 94 |
| First run, saving | 952 | 253 | 101 |
| Nothing changed | 8 | 3 | 3 |
| Only a comment changed | 29 | 25 | 25 |
| Film brightness | 75 | 32 | 26 |
| Tower colour | 110 | 60 | 38 |
| Ball added | 132 | 68 | 48 |
| Tower made thinner | 225 | 110 | 60 |
| Whole ruin moved | 228 | 108 | 56 |
| Sun moved | 908 | 219 | 70 |
| Camera moved | 867 | 239 | 68 |

Saved files take 135 MB at 1080p, 15 MB at 640x360 and 2 MB at 256x144.

**Accuracy.** 104 random edits, made on top of each other in eight chains (dusk, cartoon, neon, two versions with sparse shadows and a check drawing), were each compared with a clean run at 640x360. The worst had 0.012% of pixels off by more than 8 levels of 255. Those few pixels can be far off: they sit on thin edges, where a ray steps slightly differently when its neighbours aren't drawn with it. Changes to the camera or sun redraw everything.

### What was built

- **Machine code by name.** Plain numbers are left out of the name, so a moved camera or a new colour reuses the same code.
- **Facts by name:** boxes, steepness, bends.
- **The last picture, changed in place.** Every 8x8 block has a note of where its rays went and what they landed on. A block is drawn again only if a changed part lies in that path, or if the colour of something it landed on changed.
- **Changed values only.** Glow, film and the PNG redo only what reads a block whose values really changed.
- Setup also got faster for every run (planning went from about 10 to 3 ms), by no longer copying the whole formula graph.

### What was not built, and why

**Saved empty space.** An experiment told every ray in advance where it would land. That is better than any saved grid could do. Total work fell from about 2,500 to 1,450 ms of core time, and most of that came from sun shadows (about 920 to 340). Camera rays only went from 650 to 470. So for camera moves, saved shadows are worth trying and saved space is not. The limit for a camera move is roughly 1.7x with exact surfaces.

### Known limits

- Changing the camera, the sun, or the shape of the land or forest redraws everything. Changing only their colour redrew 10-37% in the tests.
- Only the last picture is kept for each scene file, look and size. The file of machine code and facts only grows, and nothing trims it.
- The saved folder holds machine code that gets run, so it must be private to the user.
- Saved results are tied to one build of the engine.
