# Writing a scene

A scene is a list of definitions. `picture` takes a pixel position `xy` (top left is 0,0, y goes down) and gives `[red, green, blue]`, each 0 to 1, shown exactly as given. You can paint flat shapes, trace real 3D, or mix the two. Everything else is code you write or take from `scenes/lib.zs`.

## The language

```
name = value                          a definition starts at the left edge; its next lines are indented
(a, b = 1) => a + b                   a function; b has a default. f(1, b: 2) works too
let x = 3 x * 2                       a local name, then the result. No `return`
if a < b and not c then 1 else 0      always needs `else`. Both sides must have the same form
[1, 2, 3]   v.x   v.xy   c.rgb        lists; math works on each number: [1, 2] * 3 + [0, 1]
{ d: 1, color }   r.d   { ...r, d: 2 }    records
p |> f(2)                             the same as f(2)(p). Lines may start with |>
fold(8, 0, (so_far, i) => so_far + i) the only loop: i is 0 to 7. The count is fixed, at most 256
fold(points, 0, (so_far, p) => so_far + p.x)   the same, over the items of a list
```

- Built in: `+ - * / ^` (whole powers), `< > <= >=`, `and or not`, `abs sqrt floor round min max sum`, and `width height time`.
- In the library: `dot length normalize clamp mix fract smooth(from, to, x) sin cos turn(angle, [x, y]) hash2([x, y]) noise2([x, y]) layers(count, noise2)([x, y])`. `decay(x)` is e to the x, for x at or below 0.
- Comments start with `#`.

## Traps

- **A bracket after a value on the same line is a call.** Write `let u = f(a); (b + c) * u`, with a `;`, or start a new line.
- **A line that starts with `-` continues the line above.** Use `;` or put it on the same line.
- There is no `==`, `%`, `.5` (write `0.5`), `1e-3`, or `v[0]` (write `v.x`). `max(list)` and `min(list)` do work.
- Names can't start with `_`. Redefining a library name such as `ring` or `move` also changes it inside the library, so pick your own names.
- **`q => a |> f` pipes `a`, not the function.** To add layers to a background, give it a name first, or put brackets around it: `(q => a) |> lay(...)`.
- Syntax errors and unknown names are all listed at once. Other errors show one at a time, and only for what `picture` uses.

## Flat painting

A shape is a function from a point to a distance, below zero inside. Combine with `min` (either), `max` (both), `max(a, -b)` (a without b). Layers go from back to front.

```scene
star = polygon([[0, -1], [0.2, -0.25], [0.95, -0.3], [0.35, 0.15], [0.6, 1], [0, 0.4], [-0.6, 1], [-0.35, 0.15], [-0.95, -0.3], [-0.2, -0.25]])
boot = polygon([[-60, -100], [0, -110], [0, 20], [60, 20], [90, -30], [100, 60], [40, 110], [-40, 90]], 12)
canvas = q => [0.1, 0.2, 0.5] + 0.15 * strokes(200, 12, 0.5)(q) + 0.1 * grain(2)(q)
sunset = q => mix([1, 0.7, 0.3], [0.9, 0.5, 0.8], clamp((q.x - 850) / 200))
picture = painted(canvas
  |> lay(star |> placed([300, 300], 0.2, 120), [1, 0.9, 0.2])
  |> lay(boot |> wobbly(4) |> placed([750, 400], 0.4), [0.95, 0.95, 0.9])
  |> lay(oval([600, 800], [300, 60], 0.3) |> rim(4) |> wobbly(6), [0.4, 0.8, 1])
  |> lay(path([[100, 1000], [300, 1100], [500, 1000], [900, 1300]], 8), [1, 0.5, 0.3])
  |> wash(any([disc([900, 1000], 90), disc([1000, 1050], 60)]) |> without(disc([900, 1000], 40)), sunset, q => 0.7 + 0.6 * grain(6)(q)))
```

- **Shapes:** `disc(at, r)`, `oval(at, [half_width, half_height], angle)`, `line(a, b, r)`, `path(points, r)`, `polygon(points, grow)`. A polygon can have dents, and `grow` rounds its corners. Use many corners for a drawn outline.
- **Changes:** `any([shapes])`, `without(shape)`, `rim(r)` for only the edge, `wobbly(much)` for a hand-drawn edge, `placed(at, angle, size)`.
- **Layers:** `lay(shape, color, amount)` and `wash(shape, color_function, amount)`. `amount` is a function from a point to a strength, so it makes fades and dry-brush edges.
- **Texture:** `grain(size)` and `strokes(long, wide, angle)` vary around 0. Add them to a colour or an `amount`.
- `painted` sets the units: every point is in the pixels of a picture 1500 high (`page` in the library), whatever size is drawn.

## 3D

Here y goes up. A shape takes a 3D point and gives a distance. `paint` gives it a look, and `join` puts painted shapes together. `scenes/islands.zs` is a full example with fog, glow, water and trees.

- **Shapes:** `ball(r)`, `egg([x, y, z])`, `block([x, y, z], round)`, `rod(r, h)`, `ring(big, r)`, and `line(a, b, r)` and `path(points, r)` with 3D points. Sizes are from the middle, so `block([1, 1, 1])` is 2 wide.
- **From flat shapes:** `extrude(flat, half_depth, round)` pushes a flat shape such as `polygon` out along z. `lathe(flat)` spins it around the y axis, with x as the distance from the axis.
- **Combining:** `a |> blend(k, b)` melts two shapes together, which suits bodies and necks. `cut(b)` takes one away. `any([shapes])` puts unpainted shapes together.
- **Placing:** `move([x, y, z])`, `spin(angle)` around y, `tilt(angle)` around z, `nod(angle)` around x, `grown(size)`, or `scaled(size)` for painted things, `mirrored` (a copy on both sides of x = 0).
- **Looks:** a look is a function of `at`, which has the position `at.p` and the direction the surface faces `at.n`. So `at => matte(mix(a, b, grain(0.2)(at.p.xy)))(at)` paints a texture. `glowing(at => color)` gives off light. A painted group can be moved as one thing.
- **Light in the air:** `shaft(tip, wide, bottom, thick)(ray, depth)` is a beam that widens downwards. `scenes/barn.zs` shows how.
- **A light needs a clear path.** If you aim shadow rays at a lamp, aim at a point outside the solid lamp, or the lamp blocks its own light.
- **Glowing dust, sparks, fireflies:** `specks(count, i => { at, r })(ray, depth)` adds them up as light. Never build them as tiny balls: that made one scene three times slower.
- **From the world back to a turned thing,** as a look sometimes needs: after `spin(angle) |> move(at)`, the thing's own point is `turn(angle, (p - at).xz)`, with the same sign.
- **Colours are light, not screen colours.** `film` brightens dark values a lot: 0.05 is already a visible blue. A glow above 1 blooms and turns white.
- **Speed:** wrap a big group in `within(box)`, or `within_d(box)` if unpainted, with a simple shape that surrounds it. Far rays then skip the group. Anything outside the box disappears. `try.py` says so when it happens.
- **Limits:** a world can join 128 painted parts. Fewer is faster, so give things of one colour one `paint`. For a row of posts, use `p => fold(12, 99, (d, i) => min(d, post(p - [i, 0, 0])))`.
- **Steps look torn or have holes?** The shape's distance is too big somewhere. That happens with shapes stretched by your own math, and with noise added to a distance. Multiply the distance by 0.5 or so.

```scene
thing = block([1, 0.3, 1], 0.05) |> spin(0.5) |> paint(matte([0.8, 0.3, 0.2]))
  |> join(ball(0.6) |> move([0, 0.9, 0]) |> paint(matte([0.2, 0.5, 0.9])))
eye = camera([3, 2, 5], [0, 0.4, 0])
sunny = normalize([0.5, 0.8, 0.4])
lit = at =>
  let shadow = trace(thing, { from: at.p + at.face * 0.02, dir: sunny, far: 20, soft: 0.05 }).near
  { color: at.m.color * (0.3 + 0.9 * max(dot(at.n, sunny), 0) * shadow), depth: at.t, n: at.n }
shot = ray => see(thing, 50, lit, d => mix([0.8, 0.8, 1], [0.3, 0.5, 0.9], clamp(d.y)))(ray)
# light in the air, added up at 24 points along the ray
beam = ray => fold(24, 0, (s, i) =>
  let p = ray.from + ray.dir * (2 + i * 0.25)
  s + decay(-8 * max(length(p.xz - [1.5, 0]) - 0.1, 0)) * 0.03)
painting = render(eye, ray => let r = shot(ray); { ...r, color: r.color + [0.2, 1, 0.3] * beam(ray) })
picture = painting |> (p => store(p, { smooth: 6 })) |> (p => xy => screen(p(xy).color))
```

`store(p, { smooth: 6 })` smooths jagged edges of the value called `color`. `screen` turns light into what screens expect, so only use it for 3D light and not for colours picked from a picture.

## Trying it

One command changes the scene, draws it, and says what a picture can't show:

```bash
python3 try.py scenes/barn.zs --note "lower the barn, warmer lamp" --edit <<'END'
barn_at = [-3, 0, 1]
lamp = matte([0.1, 0.1, 0.1])
  |> glowing(at => [1, 0.7, 0.3])
move([8, 0.4, 7]) ==> move([9, 0.4, 7])
END
```

- **Changing:** a whole definition replaces the one with that name, or is added. For a small change inside a long definition, write `old text ==> new text` on one line. If any change doesn't fit, none is made and every reason is listed. `--undo` goes back one edit. There's no need for a script of your own.
- **The first time,** add `--ref reference.webp --out folder`. Both are remembered.
- **`can't be seen: ...`** names things that are hidden, outside the picture, or cut away by a surrounding box. Some are meant to be, like the back of a barn. If one isn't, fix it now, because it won't show in the picture.

Ask for facts before you guess from a picture:

- **Why is it dark, or the wrong colour?** `--at goose_body` or `--at 640,300`. It says what is there, which way it faces, every `let` value from your light and looks that counted there, and whether each light ray got through or what blocked it.
- **Where is it, how big is it, what hides it?** `--list goose saucer`, or `--list` for everything. Places are given on screen (reference pixels) and in the world.
- **A closer look:** `--zoom goose_body` finds the thing by itself. `--zoom left,top,right,bottom` takes an area.
- **Its shape from all sides:** `--picture name` with `clay(shape, sides(...))`. `--views from_left from_above` shows other cameras.
- **Reference colours:** `--pick x,y x,y`.

Pictures are for judging how it looks. Facts are for finding out where things are and why light does what it does. Names come from your definitions, so give things names worth reading.
