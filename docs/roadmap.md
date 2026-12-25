# Roadmap

**Goal: the fastest possible rendering of any game visual, on a CPU, from scenes written as pure math by AI agents.** Time comes before everything else, including file size, memory and the length of a first run.

## What must be true at the end

This project is a language, and a compiler that turns it into images, video and text. Agents are who we expect to write the code. How they are prompted, and their taste, are not our concern, and neither is copying pictures: that's only one way to test.

| # | Requirement | It fails if | December 2026 |
|---|---|---|---|
| 1 | **The language can describe anything you can see.** No built-in shapes, materials or effects. | A new kind of scene needs a compiler change. Test: ten scenes unlike any we've tried. | failing: glass needed engine fixes |
| 2 | **The same code makes images and video.** Time is just another input. | A scene must be rewritten to move, or 1080p video runs below 30 fps. | failing: 11-13 fps on a simple scene |
| 3 | **The compiler never changes the meaning.** | Any visible difference from the slow, exact version. | close: under 1% of pixels differ |
| 4 | **An edit is nearly instant.** | It misses the speed targets below. | failing: 175 ms to move an object, target 50 ms |
| 5 | **The language is small and hard to get wrong.** | It doesn't fit in one short guide, or code written from that guide often fails to compile. | partly: a small model that read the guide and two examples got 1 error in 82 tries, but its code was clumsy where the library had gaps |
| 6 | **The compiler explains itself:** where an error is and how to fix it, why a pixel looks as it does, what makes a scene slow. | Someone has to guess, or write their own script to find out. | partly: says what is hidden, why, and where to look from. Doesn't say what's slow |
| 7 | **Anything a program works out can come out as text,** in the language's own notation. | A named value can't be printed, or its text can't be pasted back into a program. | yes for values, functions, finished pixels, and what the camera sees. Not yet for video |

Every test run of the language names the requirement it tests.

## Settled

- No built-in shapes, materials, lights or effects. They are all library code in our language, and so are quality settings.
- One Linux program that makes its own machine code. No GPU. Rust for steps 1 and 2.
- Work is saved between runs and kept uncompressed.
- **Speed after an edit comes first.** The first render of a scene may be slow if that makes later ones fast. Small models should be able to build complex scenes through many quick tries.
- Colours wider than a normal screen are supported.

## Steps

We are at step 1. Everything in `spikes/` is test code.

1. **Prove it's useful.** An agent builds three very different scenes from scratch: a character, a room interior, and fire or smoke.
   *Done when:* the pictures are good, we know what the language is missing, and each scene has a timing. These become the speed tests for every later step.
   *Now:* a barn, a glass bottle, a car and a frosted plastic object are drawn, and small models test the language by writing scenes in it.
2. **Lock the decisions.** Language rules, colour, speed targets, and the commands `check`, `image`, `video`, `print`, `probe` and `cost`.
   *Done when:* one short spec is agreed.
3. **Build the real engine.** First decide between Rust and [Blood](https://blood-lang.org), which was close to Rust in speed but too young in December 2026. Then `check`, `image`, `probe`, `cost` and saved work.
   *Done when:* it matches a slow exact version on every test scene and is no slower than the spike.
4. **Make it fast.** Start with whatever costs most across the test scenes.
   *Done when:* the edit targets are met.
5. **Video.** Movement, flicker, AV1.
   *Done when:* the video targets are met.
6. **Release.** One file to install, with a guide and examples for agents.
   *Done when:* a fresh agent can use it without help.

## Speed targets

Proposed, on 4 cores, and confirmed in step 2. "Now" is the islands scene in the spike with saved work.

| At 1080p | Target | Now |
|---|---|---|
| First render | 1 s | 1.0-1.1 s |
| Nothing changed | 10 ms | 7 ms |
| Recolour one object | 20 ms | 50 ms |
| Move one object | 50 ms | 175 ms |
| Change the sun's colour | 100 ms | 287 ms |
| Move the camera | 250 ms | 923 ms |

Previews at 256x144 should take 15 ms after moving one object. They take 52 ms now.

Saving what each ray found made light, material and fog changes about three times faster. Most of what is left there is noise textures and light sums. It makes the first render up to 0.3 s slower, because the answers are written to disk.

| Video, moving camera | Target | Now, on the simpler garage |
|---|---|---|
| 1080p | 30 fps | 11-13 fps |
| 540p draft | 300 fps | 73-79 fps |

## Primitives

A primitive is something the compiler knows about, not a library function. It is never an object: balls, cars, letters and lamps stay in the library. Keep the list short, and prefer ones that combine.

Each one answers a question about a formula that the formula can't answer cheaply by itself:

| Question | Primitive | Gives |
|---|---|---|
| Where does it reach zero? | `trace` | surfaces, shadows, mirrors, glass |
| How does it change here? | `slope` | the way a surface faces, light, outlines |
| How much is there along the way? | `gather` | fog, smoke, fire, cloud, glow |
| What is it on average? | `average` | soft shadows, blur from focus, rough mirrors |
| What was it before? | `store`, and **the last frame**, proposed for video | glow and blur; later water, smoke and trails |

`fold` repeats, and `known` promises a fact.

A new one is built only if no combination of the others does the job, with a timing before and after.

**`gather` earned its place.** A campfire at 960x540 takes about 65 ms, and 980 ms with a hand-written loop of 128 steps, which was also less exact. Still missing: a ray or another `gather` that starts inside stuff (shafts of light, exact shadows in smoke), light lost by colour, and remembering answers between edits.

**`average` earned its place by what it makes possible, not by raw speed.** At 960x540, a big lamp's shadow takes 167 ms and a lens 366 ms. Hand-written loops of 16 tries take 172 and 387 ms, but have two to five times as many pixels that are off by more than 2 levels of 255. A loop also can't go much further, because a picture holds 64 kinds of ray. A lens, a brushed floor and a big lamp in one scene (`scenes/checks/soft.zs`) take 0.64 s, and 2.0 s at 1080p, where loops would need hundreds of kinds of ray. Still missing: shapes that move during the average (blur of moving objects), and remembering answers between edits, so an edit seen through a lens redraws everything.

**`copies` is not needed.** Many of one thing is a function called many times, or one that calls itself. The compiler sees that the formulas differ only in their numbers and handles them in groups, so a world can hold thousands. `scenes/checks/many.zs` has 256 beads, each in its own colour, and a tree that calls itself.

**Dropped after measuring:** `place` (move, turn, size). When an object moves, reading and analysing the scene takes about 14 of 220 ms, so knowing about moves would save almost nothing. **Light kept apart from surfaces** needed no primitive: the compiler now remembers what each ray found, by itself.

## Open decisions

- **Targets:** one set for all scenes, or by how heavy the scene is?
- **Colour (proposed):** OKLCH for choosing and blending, linear RGB for light, and Display P3 at 10 bits or more as an output choice.
