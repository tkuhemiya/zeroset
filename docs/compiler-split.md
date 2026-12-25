# What the compiler works out, and what we build in

Draft for discussion. Nothing here is built.

## The rule I suggest

**The compiler may do anything on its own that can't change the picture. Anything that can change the picture is a setting someone chose.**

## Three sources of information

### 1. Built in: we write it once

| What | Why it can't be worked out |
|---|---|
| Fast shapes: box, sphere, cylinder and so on | Each needs hand-tuned code. In the spike this was 6 to 10 times faster than general math |
| Ways to combine: union, subtract, intersect, blend | The compiler needs exact rules for each |
| Placement: move, rotate, scale, scatter | Same |
| Defaults for the six surface values | A matter of taste |
| Presets: preview, draft, final | A trade between speed and quality |

### 2. Worked out by the compiler from the functions

| What | Example | What it buys |
|---|---|---|
| The box each shape fits in | `cylinder(r: 0.2, h: 2)` fits in 0.4 x 2 x 0.4 | Tiles skip shapes that aren't there. The largest gain in the spike |
| How fast a distance can change | `sphere(p, r: 1) + 0.1 * sin(8 * p.x)` can change 1.8 times too fast, so steps shrink to match | No holes in the surface |
| What depends on time | The fan moves and the shelf doesn't | Redrawing only what moved |
| Surface values that are always zero | Nothing has `clear` above 0 | No glass work at all |
| Style effects that aren't used | No `outline` | No cost |
| Shapes that repeat | 500 trees from one function | One copy in memory |

In the spike, boxes were written by hand for each built-in shape, and moving parts were found by comparing two moments. Working these out from any function is untested.

### 3. Said by the scene's author

- The world, camera, surfaces and style.
- Bounces, if the preset's number is wrong for the scene.
- A hint, only when the compiler asks for one.

## Decisions for you

### A. Can scenes use their own distance math?

1. Built-in shapes only. Always fast, but limits what agents can make.
2. **Any math (recommended).** Built-in shapes stay fast. Custom math works but runs slower, and `cost` says so.

### B. What happens when the compiler can't work something out?

For example, it can't find a box for a custom shape.

1. Render anyway, slowly.
2. **Stop with an error that names the line and the fix (recommended).** Such as: "`wave` has no known size. Wrap it: `within(wave, box: [2, 1, 2])`."

A wrong hint would cut the shape off. `check` can test hints at sample points, which catches most mistakes but not all.

### C. How many fast shapes?

1. A few, about 6.
2. **About 12 (recommended):** box, sphere, cylinder, capsule, cone, torus, tube, ground, prism, wedge, plus a flat outline pulled straight or spun around an axis.
3. Many, 30 or more.

Everything else, such as bolts, wheels and shelves, would be a library written in the language. Agents can read it and add to it.

### D. What can a scene change in a preset?

1. Nothing.
2. **Bounces only (recommended),** as the spec says. Everything else is chosen on the command line, so a draft is always quick.
3. Everything.

### E. Who controls shortcuts that change the picture?

These include dropping far detail, approximate frosted blur, and counting only the nearest few glowing shapes.

1. The compiler decides silently.
2. **The preset decides, and `cost` lists what was applied (recommended).**
