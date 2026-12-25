# Saving work between runs

25 December 2026. Research and a few measurements. Nothing here is built yet.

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

[Zerolang](https://zerolang.ai/) is a set of tools for agents that write machine code directly. In the pages read, it had nothing on reusing compiled results.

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

## Suggested first test

Steps 1 to 4 and 6, on the islands scene. Time a first run, an unchanged rerun, a camera move, a colour change and a moved tower. Check that each picture matches a clean run. Add saved light after that, because it is the hardest to keep correct.
