# Roadmap

**Goal: the fastest possible rendering of any game visual, on a CPU, from scenes written as pure math by AI agents.** Time comes before everything else, including file size, memory and the length of a first run.

## Settled

- No built-in shapes, materials, lights or effects. They are all library code in our language, and so are quality settings.
- One Linux program in Rust that makes its own machine code. No GPU.
- Work is saved between runs and kept uncompressed.
- Colours wider than a normal screen are supported.

## Steps

We are at step 1. Everything in `spikes/` is test code.

1. **Prove it's useful.** An agent builds three very different scenes from scratch: a character, a room interior, and fire or smoke.
   *Done when:* the pictures are good, we know what the language is missing, and each scene has a timing. These become the speed tests for every later step.
2. **Lock the decisions.** Language rules, colour, speed targets, and the commands `check`, `image`, `video`, `probe` and `cost`.
   *Done when:* one short spec is agreed.
3. **Build the real engine.** `check`, `image`, `probe`, `cost` and saved work.
   *Done when:* it matches a slow exact version on every test scene and is no slower than the spike.
4. **Make it fast.** Start with whatever costs most across the test scenes.
   *Done when:* the still and preview targets are met.
5. **Video.** Movement, flicker, AV1.
   *Done when:* the video targets are met.
6. **Release.** One file to install, with a guide and examples for agents.
   *Done when:* a fresh agent can use it without help.

## Speed targets

On 4 cores. The targets are from the original spec and get confirmed in step 2.

| | Target | Now | Measured on |
|---|---|---|---|
| Still, 1080p | 50 ms | about 800 ms | islands |
| Preview, 256x144 | 2 ms | about 95 ms | islands |
| Rerun after editing one object, 1080p | none yet | 110-230 ms | islands |
| Video, 1080p, moving camera | 30 fps | 11-13 fps | the simpler garage |
| Draft video, 540p, moving camera | 300 fps | 73-79 fps | the simpler garage |

## Open decisions

- **Which comes first when they conflict:** stills, quick edits, or video?
- **Targets:** one set for all scenes, or by how heavy the scene is?
- **Colour (proposed):** OKLCH for choosing and blending, linear RGB for light, and Display P3 at 10 bits or more as an output choice.
