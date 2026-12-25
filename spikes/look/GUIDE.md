# Writing a scene

A scene is a list of definitions. `picture` takes a pixel position `xy` (top left is 0,0, y goes down) and gives `[red, green, blue]`, each 0 to 1, shown exactly as given. You can paint flat shapes, trace real 3D, or mix the two. Everything else is code you write or take from `scenes/lib.zs`.

## The language

```
name = value                          a definition starts at the left edge; its next lines are indented
(a, b = 1) => a + b                   a function; b has a default. f(1, b: 2) works too
let x = 3 x * 2                       a local name, then the result. No `return`
if a < b and not c then 1 else 0      always needs `else`. Both sides must have the same form
[1, 2, 3]   v.x   v.xy   c.rgb        lists; math works on each number: [1, 2] * 3 + [0, 1]
[...v, 4]                             a list with more added
"OPEN"                                a list of letter codes, for `letters`
{ d: 1, color }   r.d   { ...r, d: 2 }    records
p |> f(2)                             the same as f(2)(p). Lines may start with |>
fold(8, 0, (so_far, i) => so_far + i) the only loop: i is 0 to 7. The count is fixed, at most 256
fold(points, 0, (so_far, p) => so_far + p.x)   the same, over the items of a list
```

- Built in: `+ - * / ^` (whole powers), `< > <= >=`, `and or not`, `abs sqrt floor round min max sum`, and `width height time`.
- In the library: `dot length normalize clamp mix fract smooth(from, to, x) sin cos turn(angle, [x, y]) angle_of([x, y]) hash2([x, y]) noise2([x, y]) noise3([x, y, z]) layers(count, noise2)([x, y])`. `decay(x)` is e to the x, for x at or below 0.
- `hash2` and `hash3` give one random number from 0 to 1 for a pair or a triple of whole numbers. `noise2` and `noise3` give a smooth one.
- Comments start with `#`. Definitions can be in any order.

## Traps

- **A bracket after a value on the same line is a call.** Write `let u = f(a); (b + c) * u`, with a `;`, or start a new line.
- **A line that starts with `-` continues the line above.** Use `;` or put it on the same line.
- **Every second one, or every third:** the remainder of `i` divided by 3 is `i - 3 * floor(i / 3)`.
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

- **Shapes:** `limb` for anything that grows (see below), `ball(r)`, `egg([x, y, z])`, `block([x, y, z], round)`, `rod(r, h)`, `ring(big, r)`, `coil(r, thick, gap, turns)` for springs and wire, and `line(a, b, r)` and `path(points, r)` with 3D points. Sizes are from the middle, so `block([1, 1, 1])` is 2 wide, and `round` is added on the outside.
- **From flat shapes:** `extrude(flat, half_depth, round)` pushes a flat shape such as `polygon` out along z. `lathe(flat)` spins it around the y axis, with x as the distance from the axis.
- **Combining:** `a |> blend(k, b)` melts two shapes together, which suits bodies and necks. `cut(b)` takes one away. `any([shapes])` puts unpainted shapes together.
- **Placing:** `move([x, y, z])`, `spin(angle)` around y (its x side swings away from you), `tilt(angle)` around z (its x side goes down), `nod(angle)` around x (its top leans away from you), one after the other, `grown(size)`, or `scaled(size)` for painted things, `mirrored` (a copy on both sides of x = 0).
- **Looks:** a look is a function of `at`, which has the position `at.p` the direction the surface faces `at.n`, and the direction of the ray that found it `at.dir`. So `at => matte(mix(a, b, grain(0.2)(at.p.xy)))(at)` paints a texture. `glowing(at => color)` gives off light. A painted group can be moved as one thing.
- **Windows, stickers, letters, stripes: `stamp`.** Draw them as flat shapes and put them on a look, one after the other. Don't test positions with `if` inside a look. `from` is the side they are seen from, `[0, 0, 1]` if you leave it out, and each mark has a look of its own.

```scene
glass = polygon([[-0.7, 0.05], [0.5, 0.05], [0.15, 0.5], [-0.6, 0.5]], 0.03)
paper = matte([0.7, 0.66, 0.5])
  |> stamp(glass |> rim(0.03), matte([0.03, 0.03, 0.04]))
  |> stamp(glass, matte([0.05, 0.35, 0.4]))
  |> stamp(disc([0, 0], 0.3), matte([0.9, 0.02, 0.3]), [1, 0, 0])
  |> stamp(line([-0.6, 0], [0.6, 0], 0.08), matte([0.03, 0.03, 0.04]), [0, 1, 0])
toy = block([1, 0.6, 0.5], 0.1) |> paint(paper)
picture = colours(toy, camera([2.6, 1.8, 5], [0, 0, 0], 3))
```

- **Letters:** `letters("OPEN 24/7", thick)` is one flat shape around `[0, 0]`, 1 high. `placed([x, y], angle, size)` moves and sizes it, then `stamp` paints it on. `raised(q => word(q.xy), body)` makes it stand out. In `painted` pictures y goes down, so add `|> flipped`.
- **Around a bottle or can:** `wrap(flat, look, r)` is like `stamp`, but bent around the y axis at radius `r`. `raised(around(flat, r), body)` stands out. `scenes/checks/letters.zs` shows all of these.
- **Marks stay on their thing** when it is moved or turned afterwards. For your own textures, `at.own` is the point before any moving and turning, and `at.p` is the place in the world.
- **Colour or glow?** A look's `color` is multiplied by the light, so a warm colour under blue light turns grey. Its `glow` is added after the light and stays as you wrote it.
- **Light in the air:** `shaft(tip, wide, bottom, thick)(ray, depth)` is a beam that widens downwards. `scenes/barn.zs` shows how.
- **A light needs a clear path.** If you aim shadow rays at a lamp, aim at a point outside the solid lamp, or the lamp blocks its own light.
- **Glowing dust, sparks, fireflies:** `specks(count, i => { at, r })(ray, depth)` adds them up as light. Never build them as tiny balls: that made one scene three times slower.
- **Colours are light, not screen colours.** `film` brightens dark values a lot: 0.05 is already a visible blue. A glow above 1 blooms and turns white.
- **Speed:** wrap a big group in `within(box)`, or `within_d(box)` if unpainted, with a simple shape that surrounds it. Far rays then skip the group. Anything outside the box disappears. `try.py` says so when it happens.
- **Many of one thing:** call its function again: `p => fold(12, 99, (d, i) => min(d, post(p - [i, 0, 0])))`. A few thousand calls work, each with its own size or colour if you like. For an endless grid, `repeat` is far cheaper.
- **A function can call itself,** as long as it counts down with a plain number: `branch = deep => p => if deep > 0 then min(twig(p), branch(deep - 1)(next(p))) else twig(p)`.
- **Limits:** a world can join 128 parts of different kinds. Fewer is faster, so give things of one colour one `paint`.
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
# light in the air has no surface, so say how much of it there is at each point
beam = p => { light: [0.2, 1, 0.3] * (0.12 * decay(-8 * max(length(p.xz - [1.5, 0]) - 0.1, 0))) }
painting = render(eye, shot |> filled(beam, 12))
picture = painting |> (p => store(p, { smooth: 6 })) |> (p => xy => screen(p(xy).color))
```

`store(p, { smooth: 6 })` smooths jagged edges of the value called `color`. `screen` turns light into what screens expect, so only use it for 3D light and not for colours picked from a picture.

### Curved bodies: cars, shoes, animals, ships

Pushing a side view out with `extrude` gives flat sides. Real bodies curve in every direction, so describe them with a few lines instead:

```scene
spine = curve([[-2, 0.7], [-0.9, 0.7], [-0.4, 1.2], [0.5, 1.2], [1, 0.75], [2, 0.5]], 0.2)
plan = curve([[-2, 0.6], [-1.2, 0.85], [1.2, 0.85], [2, 0.5]], 0.3)
wheel_at = [1.2, 0.35]
hull_shape = hull(-2, 2,
  (x, z) => spine(x) - 0.15 * z * z + 0.25 * bump(x - wheel_at.x, 0.8) * bump(z - 0.65, 0.4),
  (x, z) => 0.2,
  (x, y) => plan(x) - 0.3 * max(y - 0.6, 0), 0.12)
arch = p => max(length(p.xy - wheel_at) - 0.38, 0.5 - abs(p.z))
picture = clay(hull_shape |> cut(arch), sides([0, 0.6, 0], 2.2))
```

- **`curve(points, round)`** gives a smooth line through a few `[x, y]` points, left to right. Small `round` leaves creases, large gives sweeps. For an angular body use 0.03 to 0.06, or it turns into an egg.
- **`hull(from, to, top, bottom, side, round)`** is a body lying along x. `top(x, z)` and `bottom(x, z)` are heights, `side(x, y)` is how wide it is at that height. z counts from the middle, so both sides match.
- **Shape it by adding to those lines.** `- 0.15 * z * z` crowns a roof. `+ 0.2 * bump(x - 1, 0.7) * bump(z - 0.6, 0.3)` raises a fender. `- 0.3 * max(y - 0.6, 0)` leans the windows inward.
- Join a cabin to a lower body with `blend(0.1, cabin)`. Cut arches, vents and grilles after that.
- **Paint windows, doors and seams on,** by position in the look. Glass that follows a curved body should be colour, not a separate part. A seam is a thin line: `abs(p.x - 0.5) < 0.006`.
- **Name what several parts share,** like the middle of a wheel, and use the name in the wheel, its arch and its rim.
- Get the body right in grey first: `--picture` with `clay(body, sides(at, size))`.
- `scenes/carrera.zs` is a full example, with glossy paint under studio lamps.

### Creatures and plants: necks, horns, wings, roots, cloth

Never build these from balls, `line` and `path`: they look like sausages. A `limb` is one smooth tube through a few points `[x, y, z, r]`, where `r` is how thick it is there.

```scene
neck = [[0, 0, 0, 0.5], [1, 0.5, 0, 0.4], [1.3, 1.7, 0, 0.17], [0.7, 2.4, 0, 0.14], [1.2, 3.1, 0, 0.2], [1.9, 3, 0, 0.12], [2.9, 2.6, 0, 0.01]]
tail_line = [[0, 0, 0, 0.5], [-1.2, 0.1, 0, 0.42], [-2.4, -0.5, 0.2, 0.2], [-3.6, 0.2, 0.7, 0.02]]
crest = strung(neck, 18, (i, r) => limb([[0, r * 0.8, 0, 0.05], [-0.03, r + 0.12, 0, 0.03], [-0.1, r + 0.3, 0, 0.003]]), [-1, 0.6, 0], 0.15, 0.75)
wrist = [-0.4, 1.9, 1.5]
tips = [[0.4, 3.4, 3.2], [-1.4, 2.4, 3.8], [-2.6, 1.0, 2.8], [-2.2, 0.1, 0.8]]
finger = tip => limb([[...wrist, 0.07], [...((wrist + tip) / 2 + [0, 0.25, 0]), 0.05], [...tip, 0.01]])
web = (a, b) => sheet(wrist, a, b, 0.012, -0.15, 0.6)
half_wing = any([limb([[0.2, 0.3, 0.2, 0.2], [0.3, 1.4, 0.8, 0.12], [...wrist, 0.09]])
  , finger(tips.x), finger(tips.y), finger(tips.z), finger(tips.w), web(tips.x, tips.y), web(tips.y, tips.z), web(tips.z, tips.w)])
wings = p => half_wing([p.x, p.y, abs(p.z)])
bird = any([limb(neck), limb(tail_line), crest, wings])
picture = clay(bird, sides([-0.4, 1.4, 0], 3.6))
```

- **`limb(points)`**: four to seven points are enough for a neck. End with a tiny `r` for a point: horns, claws, tails, tips. `[...tip, 0.01]` adds a thickness to a point you already have.
- **`sheet(a, b, c, thick, sag, hollow)`** hangs a thin skin between three points. `sag` lets the middle hang to one side, and `hollow` curves the edge from `b` to `c` inwards. A wing is a wrist, a few finger tips, a `limb` to each and a `sheet` between neighbours. Cloaks, sails, webs and leaves work the same way.
- **`strung(points, count, make, up, from, to)`** puts things in a row along the same points: spines, ribs, teeth, rings. `make(i, r)` gives number `i`, and `r` is how thick the limb is there. Inside it, x runs along the limb and y points out towards `up`. Each can differ, such as `0.5 + 0.5 * hash2([i, 0])` for uneven teeth.
- **`shape |> fixed(points, t, up)`** puts one thing on a limb, `t` from 0 to 1. `spot(points, t)` gives the place itself: `{ at, r, dir }`.
- **Marks that follow a limb:** `let on = along(points)(at.own)` gives `on.long` (how far along), `on.r`, `on.dir` (which way it runs) and `on.out` (which way this point faces). `fract(on.long / 0.1)` makes rings, and `on.out.y > 0.6` is the back.
- **Melt limbs into a body** with `blend(0.1, ...)`, so that they grow out of it.
- **Give a body its bones first:** name the shoulder, wrist, hip and jaw as points, and build every part from those names. Then moving one point moves everything that hangs on it.

### Trees, needles, grass, rock: thousands of small things

Never build leaves one by one, and never leave a tree as smooth balls. Fill a few simple shapes with small ones:

```scene
tufts = scattered(0.2, cell => bristles(0.13 * (0.5 + 0.5 * hash3(cell + 5)), 0.006) |> tumbled(cell) |> move(([hash3(cell), hash3(cell + 20), hash3(cell + 40)] - 0.5) * 0.09))
clump = (at, i) => p => within_d(egg([0.6, 0.2, 0.5]), 0.06)(tufts |> tumbled([i, i * 3, i * 7]))(p - at)
places = list(9, i => [1.2 * cos(i * 2.4), 1.6 + 0.15 * i, 1.2 * sin(i * 2.4)])
needles = p => fold(places, { d: 99, i: 0 }, (s, at) => { d: min(s.d, clump(at, s.i)(p)), i: s.i + 1 }).d
boughs = p => fold(places, 99, (d, at) => min(d, limb([[0, at.y - 0.5, 0, 0.08], [...at * [0.5, 1, 0.5], 0.04], [...at, 0.01]])(p)))
tree = limb([[0, 0, 0, 0.2], [0.1, 1.5, 0, 0.13], [0, 3.2, 0, 0.03]]) |> join_plain(boughs) |> paint(matte([0.1, 0.06, 0.04])) |> join(needles |> paint(matte([0.05, 0.12, 0.03])))
join_plain = b => a => p => min(a(p), b(p))
lit = at => { color: at.m.color * (0.5 + 2 * clamp(at.n.y)), depth: at.t, n: at.n }
picture = render(camera([0, 1.6, 7], [0, 1.9, 0], 2.2), see(tree, 40, lit, d => [0.5, 0.65, 0.9])) |> (p => store(p, { smooth: 6 })) |> film(1)
```

- **`scattered(every, make)`** puts something in every cell of an endless grid, and `within_d(shape)` keeps only what is inside `shape`. `make(cell)` gives a plain shape around `[0, 0, 0]` that fits in a cell `every` wide. Make cells differ in size, turn and place with `hash3(cell + number)`.
- **`bristles(long, r)`** is a tuft of 32 needles. `tumbled(cell)` turns a thing at random. Turn the grid of each clump too, or its rows show.
- **Many small clumps with sky between them** look like a tree. A few big ones look like broccoli. Put them at the ends of real boughs.
- **Give each clump its own simple outline.** The compiler skips what is far from it: the same tree took 42 s as one big shape and 0.7 s as clumps.
- **Grass:** `scattered` blades, `limb([[0, 0, 0, 0.01], ..., tip])`, inside a thin layer over the ground: `within_d(p => abs(p.y - hill(p.xz)) - 0.1)`. Only near the camera. Further away it is colour.
- **Rough ground and rock:** a height, `p => (p.y - hill(p.xz)) * 0.6`, with `layers(5, noise2)` in `hill`. For steep cliffs add `layers(4, noise3)(p) * 0.5` to the distance itself and multiply all of it by 0.5. Colour by `at.n.y`: grass where it is flat, bare rock where it is steep.

### Sunbeams

`sunlit(blocks, sun, far)(ray)` is the share of the way along a ray that the sun reaches, from 0 to 1. Mix in a warm colour by it, more the deeper the mist:

```
share = softly(xy => let r = eye(xy) sunlit(stand_ins, sun, min(shot(r).depth, 40))(r))
misty = xy => let r = eye(xy) let s = shot(r)
  { ...s, color: mix(s.color, [1, 0.7, 0.4] * share(xy), 1 - decay(-0.03 * min(s.depth, 40))) }
picture = misty |> (p => store(p, { smooth: 6 })) |> film(1)
```

- **`stand_ins`** is a plain shape that casts the shadows: trunks, and balls or eggs where the needles are. Don't use the needles themselves.
- **`softly(picture)`** draws something soft at a quarter of the size and smooths it, which is about 16 times faster.
- Beams show best in front of something dark, with the sun just outside the picture or behind leaves with gaps between them. `share(xy) ^ 2` makes them stronger. `scenes/checks/pine.zs` is a full example.

### Drawn with ink

`outline(width, ink, inside)` adds ink where depth or direction jumps, and with `inside` above 0 also where colours meet. `width` 0.8 is a fine pen, 2 a thick one. Thick ink swallows small things such as letters. Give flat colours without lights, in two or three tones by which way a surface faces. **Colours picked from a picture are already screen colours, so end with `clamp(p(xy).color)` and not with `screen` or `film`.** The background needs `n: [0, 1, 0]` and a floor the same `depth` as the sky, or ink marks the horizon.

### Glass, liquid, polished metal

Shiny things show what is around them, so give them something to show: a dark room with a few `softbox` lamps. `through` follows a ray through clear stuff and bends it at every boundary.

```scene
glass = ball(1)
drink = p => max(ball(0.85)(p), p.y - 0.2)
cherry = ball(0.25) |> move([0.1, -0.2, 0.2]) |> paint(matte([0.9, 0.05, 0.1]))
room = d => [0.05, 0.05, 0.06] + 3 * softbox(d, [-1, 0.8, 0.6], 0.3, 0.8) + 2 * softbox(d, [1, 0.4, 0.2], 0.1, 0.9)
clear = [0, 0, 0]
medium = p => if glass(p) > 0 then { bend: 1, soak: clear, glow: clear }
  else if ball(0.85)(p) > 0 then { bend: 1.5, soak: [0.4, 0.1, 0.4], glow: clear }
  else if drink(p) > 0 then { bend: 1, soak: clear, glow: clear }
  else { bend: 1.33, soak: [0.3, 1.2, 3], glow: [0.7, 0.3, 0.02] }
skins = p => min(abs(glass(p)), min(abs(ball(0.85)(p)), max(abs(p.y - 0.2), ball(0.85)(p))))
inner = at => at.m.color * (0.4 + 0.8 * max(at.n.y, 0)) + at.m.glow
shot = ray =>
  let h = trace(skins, { ...ray, far: 20 }) let n = normalize(slope(skins, h.at))
  let mirror = 0.04 + 0.96 * (1 - max(-dot(n, ray.dir), 0)) ^ 5
  let seen = through(6, skins, medium, cherry, inner, room)(ray)
  { color: if h.hit then mix(seen, room(reflect(ray.dir, n)), mirror) else room(ray.dir), depth: h.t, n }
picture = render(camera([0, 0.8, 5], [0, 0, 0], 3), shot) |> (p => store(p, { smooth: 6 })) |> film(1)
```

- **`skins`** is the distance to the nearest boundary between two kinds of stuff, and is never below zero: `abs` of each surface. **`medium`** says what is at a point: how much it bends light, how fast it soaks up red, green and blue, and the light it gives. The two must agree on where things begin and end.
- Each surface a ray crosses costs one bounce. A glass with drink in it needs 6 to 9. Too few, and the middle goes dark.
- Polished metal: `color * room(reflect(at.dir, at.n))`. Its colour is all reflection, so it needs a `room` with bright and dark in it.
- `scenes/bottle.zs` is a full example.

### Wax, frosted plastic, skin, leaves

Light goes into these and comes out coloured. `seep(shape, from, dir, far, soak)` gives how much light gets through the stuff between a point and a lamp: thin edges glow and thick parts shade, with no shadow rays.

```scene
soap = extrude(polygon([[0, 1], [0.27, 0.37], [0.95, 0.31], [0.43, -0.14], [0.59, -0.81], [0, -0.45], [-0.59, -0.81], [-0.43, -0.14], [-0.95, 0.31], [-0.27, 0.37]], 0.12), 0.25, 0.12) |> spin(0.5)
lamp = normalize([-0.6, 0.6, 0.5])
soft_light = at =>
  let through_ = seep(soap, at.p - at.n * 0.05, lamp, 1.5, 1.5)
  let wrap = clamp((dot(at.n, lamp) + 0.7) / 1.7)
  { color: [0.2, 0.7, 0.6] * (0.05 + 0.25 * wrap * (0.3 + 0.7 * through_) + 0.45 * through_), depth: at.t, n: at.n }
shot = see(soap |> paint(matte([1, 1, 1])), 30, soft_light, d => [0.01, 0.01, 0.02])
picture = render(camera([1, 1, 4.5], [0, 0, 0], 2.8), shot) |> (p => store(p, { smooth: 6 })) |> film(1.2)
```

- Start `from` a little inside the surface. A higher `soak` is denser stuff.
- A thin see-through cover, such as a clear case: trace it on its own beside everything else. Where it is nearest, `mix` what is behind it with its own colour. `scenes/frosted.zs` shows how.
- **A mark that follows a curved surface,** such as a rim, a letter or a button: `raised(mark, skin, high)`. `mark` is a flat shape, `skin` the body.

### Smoke, fire, cloud, haze

These have no surface. Say what is at each point and `gather` adds it up along the ray: `gather(stuff, { from, dir, far })` gives `{ light, left }`, the light that arrives and the share of what lies behind that still shows. `stuff(p)` gives `{ thick, light }`: the share of light lost per length, and the light given per length. Leave one out and it is 0. **`shot |> filled(stuff, far)`** does this in front of a whole picture.

```scene
sun = normalize([-0.6, 0.5, 0.35])
puff = p => clamp(3.2 * (layers(5, noise3)(p * 0.9 + 3) - 0.28) - 0.75 * length(p / [2.4, 1.05, 1.5]) ^ 2) * 4
lit = p => decay(-0.35 * fold(4, 0, (sum, i) => sum + puff(p + sun * (0.12 + 0.35 * i))))
cloud = p => let d = puff(p)
  { thick: d, light: d * ([1, 0.9, 0.75] * (1.1 * lit(p)) + [0.18, 0.24, 0.36]) }
sky = ray => { color: mix([0.5, 0.65, 0.85], [0.12, 0.28, 0.62], clamp(ray.dir.y * 1.6 + 0.3)), depth: 100, n: [0, 1, 0] }
picture = render(camera([0, -0.6, 7], [0, 0.1, 0], 2), sky |> filled(cloud, 14)) |> (p => store(p, { smooth: 6 })) |> film(1)
```

- **Start from a soft outline and take noise away from it,** then `clamp`, so that most of the air is exactly 0. Empty air is skipped and costs almost nothing.
- **Smoke and cloud send light back,** so their `light` is `thick` times a colour. Fire makes its own, so it needs little `thick`.
- **Shadow inside a cloud:** a short `fold` that looks at a few points towards the lamp, like `lit` above. A `trace` or `gather` can't start inside stuff yet.
- **Movement:** slide the noise with time, `p - [0, time * 2, 0]`, and leave the outline where it is.
- Don't step along the ray yourself with `fold`. It is slower by ten times or more, and thin things fall between the steps.
- `scenes/checks/fire.zs` is a full campfire.

### Soft shadows, rough mirrors, blur: averages

`average(u => value)` is the average of `value` over everything `u` can be. `u` is four numbers, `u.x u.y u.z u.w`, each evenly spread from 0 to 1. Use them to pick one of the many places light can come from or go to, and say what is seen in that one case. The value can be a number, a list, a record, or a yes/no, which gives the share of yes.

```scene
world = block([0.4, 0.9, 0.4], 0.05) |> move([0, 0.9, 0]) |> paint(matte([0.75, 0.3, 0.15])) |> join((p => p.y) |> paint(matte([0.35, 0.35, 0.35])))
sky = d => mix([0.5, 0.55, 0.65], [0.1, 0.15, 0.3], clamp(d.y * 2))
# a square lamp, 1.6 across: how much of it can this place see?
lit = at =>
  let light = average(u =>
    let to = [-3 + 1.6 * (u.x - 0.5), 4.5, 3 + 1.6 * (u.y - 0.5)] - at.p let far = length(to) let d = to / far
    if trace(world, { from: at.p + at.face * 0.01, dir: d, far }).hit then 0 else clamp(dot(at.n, d)) * 24 / (far * far))
  { color: at.m.color * ([1, 0.92, 0.8] * light + [0.12, 0.15, 0.2]), depth: at.t, n: at.n }
shot = see(world, 60, lit, sky)
picture = render(camera([0, 1.7, 7], [0, 0.6, 0], 2), shot |> lens(0.05, 7)) |> (p => store(p, { smooth: 6 })) |> film(1)
```

- **A lens:** `shot |> lens(wide, sharp)`, last before `render`. Things `sharp` away from the eye are sharp. Start with `wide` at 0.05. Leave it out while you build, because every edit then redraws everything, and `--see` can't look through it.
- **A rough mirror:** `average(u => shot({ from: at.p + at.face * 0.01, dir: normalize(reflect(at.dir, at.n) + 0.1 * (u.xyz * 2 - 1)) }).color)`. A bigger number is rougher.
- **Averages can be inside each other,** and that costs little as long as you only add and scale the inner one. `max`, `if` or a power of an inner average is far slower: do that outside, or last.
- **The compiler picks how many tries each place needs,** up to 256. Don't loop over tries yourself.
- **Only rays can depend on `u`, not shapes.** So blur from a moving camera works and blur from a moving object doesn't yet.
- `trace(..., { soft })` is cheaper than an average and good enough for most sun shadows.
- `scenes/checks/soft.zs` has all three at once.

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

- **Changing:** a whole definition replaces the one with that name, or is added. For a small change inside a long definition, write `old text ==> new text`. For several lines, put the old lines, a line with only `==>`, and the new lines, with a blank line after. If any change doesn't fit, none is made and every reason is listed. `--undo` goes back one edit. There's no need for a script of your own.
- **The first time,** add `--shape 1200x800 --out folder`. Both are remembered. Each try is shown beside the one before, so you can see whether a change helped. If not, `--undo`.
- **`can't be seen: ...`** names things that are hidden, outside the picture, or cut away by a surrounding box. Some are meant to be, like the back of a barn. If one isn't, fix it now, because it won't show in the picture.

### Answers as text

A program is a set of named values, and a picture is only one way to see them. `--print` works out any expression that uses your names, and writes the answer the way the language writes it. Nothing is drawn, so it takes a few milliseconds.

```bash
target/release/look-spike scenes/frosted.zs --size 600x600 --print 'view([300, 300])' --print 'list(5, i => barrel([i * 0.3, 1, 0]))'
```

- `--print stamp` shows a function's definition and what it's for, from your scene or the library.
- `list(count, i => ...)` makes a table: a value for each `i`, counting from 0.
- `--time 1.5` asks at that moment.
- A distance below 0 is inside the shape. `trace` says where a ray lands.
- `picture([320, 200])` is the finished colour of that pixel, and `pixels(picture, 16, 9)` is a grid of them. These do draw the picture first.
- A `false` that never depended on a ray prints as `0`.

**What does the camera see, and what not?** `--see` draws the picture as letters, one for each named thing. Then it lists what is not in sight, what is in the way, and where a camera would see it best. `--see 320,200` lists everything behind that pixel, front to back, as if it were all glass.

```
not seen:
  world > lamp: behind wall. Best seen from [0.31, 7.38, 2.55] looking at [0.31, 0.01, -1.2]: 100% in sight
  world > coin: behind safe. No camera around it would see it: it is closed in
```

### Values from the command line

`--set name=value` uses another value for one of the scene's definitions, without changing the file. Any definition can be set, to anything the language can say, and what you wrote in the scene is the value when you don't. So give a name to whatever you want to try out:

```
turned = 0.6
words = "OPEN"
view = camera([7 * sin(turned), 2, 7 * cos(turned)], [0, 0, 0], 2)
```

```bash
target/release/look-spike scene.zs --size 800x500 --set turned=2.9 --set 'words = "CLOSED"' --see
```

Ask for facts before you guess from a picture:

- **Why is it dark, or the wrong colour?** `--at goose_body` or `--at 640,300`. It says what is there, which way it faces, every `let` value from your light and looks that counted there, and whether each light ray got through or what blocked it.
- **Where is it, how big is it, what hides it?** `--list goose saucer`, or `--list` for everything. Places are given on screen and in the world. `stands out` is how different a thing's colour is from what is around it: under 0.1 is hard to see.
- **A closer look:** `--zoom goose_body` finds the thing by itself. `--zoom left,top,right,bottom` takes an area.
- **Its shape from all sides:** `--picture name` with `clay(shape, sides(...))`. `--views from_left from_above` shows other cameras.
- **Two ideas at once:** give each its own name, such as `picture_night` and `picture_dawn`, and draw them in one sheet with `--views picture_night picture_dawn`. Keep the better one.
- **Movement:** `--times 0 0.5 1` shows those moments side by side, for a scene that uses `time`.
- **Before you say it's done,** `--zoom` on every small thing you made. Lettering and lamps are often a smudge that only looks right in your notes.

Pictures are for judging how it looks. Facts are for finding out where things are and why light does what it does. Names come from your definitions, so give things names worth reading.

### Matching a picture (only when you have one)

Start with `--ref picture.webp --out folder` instead of `--shape`. To let go of the picture later and carry on freely, give `--shape` again.

- **Right place, right size?** Every try then shows three pictures: the reference, ours, and both outlines on top of each other. Read all three. `furthest off` names the areas to `--zoom`. The average difference can't judge small things, so trust your eyes there.
- **The camera:** don't guess it. `--fit 640,700=1.2,0.3,0.8 ...` takes at least 4 reference pixels, each with the point of your model that belongs there, and prints the camera. Wheels' middles, roof corners and lamps are good points. If one point stays far off, move that part. A bigger zoom number makes things bigger.
- **Its colours:** `--pick x,y x,y`.
