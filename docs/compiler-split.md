# Language direction

Draft for discussion, second version. The first one proposed a list of built-in shapes; that is dropped. The real build has not started.

## Goal

A general renderer for any game look, described entirely in math. The garage is only a speed test. The engine knows arithmetic, functions and how to follow a ray. It has no idea what a box is.

## Test: does plain math need built-in shapes to be fast?

No. `spikes/mathc` compiles bare arithmetic to machine code (AVX2) and is told nothing about shapes.

| Union of boxes, 8 points at once | Compiled plain math | Hand-written shapes | Plain math, interpreted |
|---|---|---|---|
| 1 | 5 ns | 13 ns | 58 ns |
| 10 | 30 ns | 51 ns | 499 ns |
| 40 | 133 ns | 165 ns | 2,270 ns |

The earlier advice to use whole-shape instructions was only right for an interpreter.

The medium garage was also flattened into one formula of 6,132 operations. From that alone the compiler:

- split it into 334 separate parts;
- found the natural axes of every part;
- found a tight box for all 331 single shapes, at most 1 mm too big;
- compiled it all in about 5 ms.

**Limits of this test.** It times formulas, not whole pictures. Finding the boxes took 83-113 ms on one core, which is too slow for a preview and has to come down. Timings vary between runs.

## What the compiler can't work out by itself

| Formula | Box found | Steepness proven | Steepness seen |
|---|---|---|---|
| Menger sponge | Tight | 1.0 | 1.0 |
| Rippled sphere | Tight | 1.8 | 1.8 |
| Rolling hills | Endless, correct | 1.7 | 1.4 |
| Gyroid lattice in a ball | Tight | 2.1 | 1.0 |
| Three blended blobs | Found | 3.5 | 1.0 |
| Twisted box | **Missed on 2 axes** | **18.8** | 1.3 |
| Quartic surface | Found | 306 | 181 |

Steepness decides how far a ray can safely step. Too high a proven value is safe but slow.

- **Facts fix most of it.** With sine written as bare arithmetic, the hills came out at 26,308. Two facts, "stays between -1 and 1" and "never steeper than its input", brought that to 1.7.
- **The twisted box needs one more fact:** turning something doesn't change its size.
- **Jumps are a hole in the current proof.** Where a repeated pattern doesn't line up at its seams, the steepness check misses the jump.
- **Intent can't be worked out:** which detail matters, or whether an approximation looks acceptable.

Proposal: never reject a formula for being hard. Fall back to range checks, which work on any formula, and have `cost` name the slow line and the fact that would help. In the spike, a formula with no proof uses the steepest slope seen at sample points instead, which can miss.

## Ideas from Lean 4

| Lean | Here |
|---|---|
| `+` and `if ... then ... else` are defined in Lean's own library (`src/Init/Notation.lean`) | Shapes, shaders and effects are library code in our language |
| `@[csimp]` swaps a slow definition for a fast one, given a proof that they are equal | Speed rules can be added without touching the compiler |
| `@[implemented_by]` does the same with no proof, on trust | An unproven fact is allowed but marked, and `check` tests it at sample points |
| Compiler passes are written in Lean | Possible later, not for a first version |

We would not copy its proof system. It is far more than a renderer needs.

## Composing

Everything is a function and `|>` chains them. The syntax here is a sketch; the working version is in [`islands.zs`](../spikes/look/scenes/islands.zs).

```
ball   = p => length(p) - 1
ripple = amount => shape => p => shape(p) + amount * sin(8 * p.x)

rock   = ball |> ripple(0.1) |> twist(0.4) |> surface(stone |> moss(where: up) |> wet(0.6))
world  = rock |> repeat(4) |> join(ground, blend: 0.3)

look   = sunlight |> bounce(2) |> fog(0.02) |> toon(3) |> outline(2) |> bloom(0.3)
detail = p => if distance(p, hero) < 5 then 1 else 0.3

render(world, look, detail)
```

| Stage | Turns | Examples |
|---|---|---|
| Space | a point into a point | twist, repeat, bend |
| Shape | a distance into a distance | ripple, hollow, blend |
| Surface | a surface into a surface | rust, wet, snow |
| Light | a hit into a colour | sun, toon, fog |
| Picture | an image into an image | bloom, outline, grading |
| Settings | anything into a number | bounces, detail, step limit |

The compiler joins a chain into one formula, so the first four stages should add no calling overhead. Picture effects read neighbouring pixels, so they run as separate passes.

`preview`, `draft` and `final` become ordinary library values that a scene can replace.

## Settled

1. **Lighting is written in the language.** The engine offers "follow this ray"; everything else is a library.
2. **Start with pure math.** Leave room for loading data, such as scans or photos, later.

## Tested

One scene with three looks has been rendered from text this way: [look-spike.md](look-spike.md). The approach works. Speed is the open problem.
