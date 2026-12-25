# Roadmap

**Goal: the fastest possible rendering of any game visual, on a CPU, from scenes written as pure math by AI agents.** Time comes before everything else, including file size, memory and the length of a first run.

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
   *Now:* a small model is painting a barn at night from a reference picture, to test the language and the loop.
2. **Lock the decisions.** Language rules, colour, speed targets, and the commands `check`, `image`, `video`, `probe` and `cost`.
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
| First render | 1 s | 1.0 s |
| Nothing changed | 10 ms | 7 ms |
| Recolour one object | 20 ms | 72 ms |
| Move one object | 50 ms | 216 ms |
| Change the sun's colour | 100 ms | 813 ms |
| Move the camera | 250 ms | 779 ms |

Previews at 256x144 should take 15 ms after moving one object. They take 56 ms now.

Changing the light's colour costs almost a full render today, although no ray changes. Saving what each ray found should fix that.

| Video, moving camera | Target | Now, on the simpler garage |
|---|---|---|
| 1080p | 30 fps | 11-13 fps |
| 540p draft | 300 fps | 73-79 fps |

## Open decisions

- **Targets:** one set for all scenes, or by how heavy the scene is?
- **Colour (proposed):** OKLCH for choosing and blending, linear RGB for light, and Display P3 at 10 bits or more as an output choice.
