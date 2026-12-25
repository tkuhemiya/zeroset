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
```

- Built in: `+ - * / ^` (whole powers), `< > <= >=`, `and or not`, `abs sqrt floor round min max sum`, and `width height time`.
- In the library: `dot length normalize clamp mix fract smooth(from, to, x) sin cos turn(angle, [x, y]) hash2([x, y]) noise2([x, y]) layers(count, noise2)([x, y])`. `decay(x)` is e to the x, for x at or below 0.
- Comments start with `#`.

## Traps

- **A bracket after a value on the same line is a call.** Write `let u = f(a); (b + c) * u`, with a `;`, or start a new line.
- **A line that starts with `-` continues the line above.** Use `;` or put it on the same line.
- There is no `==`, `%`, `.5` (write `0.5`), `1e-3`, or `v[0]` (write `v.x`). `max(list)` and `min(list)` do work.
- Names can't start with `_`. Redefining a library name such as `ring` or `move` also changes it inside the library, so pick your own names.
- Without a definition that uses it, code is never checked. Errors only show for what `picture` reaches.

## Flat painting

A shape is a function from a point to a distance, below zero inside. Combine with `min` (either), `max` (both), `max(a, -b)` (a without b). Layers go from back to front.

```scene
disc = (at, r) => q => length(q - at) - r
line = (a, b, r) => q => let u = b - a let t = clamp(dot(q - a, u) / dot(u, u)) length(q - a - u * t) - r
# corners of a bulging shape, clockwise on screen. Join several with `either` for shapes with dents
edge = (a, b) => q => let u = normalize(b - a); (q.x - a.x) * u.y - (q.y - a.y) * u.x
corners4 = (a, b, c, d) => q => max([edge(a, b)(q), edge(b, c)(q), edge(c, d)(q), edge(d, a)(q)])
either = (a, b) => q => min(a(q), b(q))
# the same shape somewhere else, turned and resized. Draw it around [0, 0]
placed = (at, angle, size) => shape => q => shape(turn(-angle, q - at) / size) * size
cover = d => clamp(0.5 - d * height / 1500)
lay = (shape, color) => under => q => mix(under(q), color, cover(shape(q)))
# a layer whose colour and strength change from place to place
wash = (shape, color, amount) => under => q => mix(under(q), color(q), cover(shape(q)) * amount(q))

paper = q => [0.1, 0.2, 0.5] + 0.1 * layers(4, noise2)(q / 40)
house = corners4([-100, -60], [100, -60], [100, 60], [-100, 60])
painting = paper
  |> lay(house |> placed([600, 700], 0.3, 1.5), [0.8, 0.2, 0.2])
  |> lay(either(disc([300, 300], 60), line([300, 300], [500, 400], 12)), [1, 0.9, 0.3])
  |> wash(disc([800, 1100], 200), q => [0.3, 0.9, 0.4], q => smooth(900, 1300, q.y) * layers(3, noise2)(q / 30))
picture = xy => painting((xy + 0.5) * (1500 / height))
```

The last line means every point is in the pixels of a picture 1500 high, whatever size is drawn.

## 3D

Here y goes up. A shape takes a 3D point. `paint` gives it a look, and `join` puts painted shapes together. Library shapes: `ball(r) block([x, y, z], round) rod(r, h) ring(big, r)`, changed with `move spin tilt blend(k, other) cut(other) repeat`. `scenes/islands.zs` is a full example with fog, glow, water and soft shadows.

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

`store(p, { smooth: 6 })` smooths jagged edges of the value called `color`. `screen` turns light into what screens expect, so only use it for 3D light and not for colours picked from a picture. A 3D scene can have at most 32 joined parts.

## Trying it

```bash
python3 try.py scenes/barn.zs --ref reference.webp --note "what I changed"
```

It draws the scene beside the reference, prints an average difference, and names the areas that differ most. `--zoom left,top,right,bottom` looks closely at one area. `--pick x,y` prints a reference colour. `--picture name` draws another definition.
