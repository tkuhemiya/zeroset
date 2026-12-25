# The library. Everything here is ordinary code in the language: nothing is special to the engine.

# ---- numbers and vectors
pi = 3.14159265
dot = (a, b) => sum(a * b)
length = v => sqrt(dot(v, v))
normalize = v => v / max(length(v), 0.000001)
clamp = (x, low = 0, high = 1) => min(max(x, low), high)
mix = (a, b, t) => a + (b - a) * t
fract = x => x - floor(x)
smooth = (a, b, x) => let t = clamp((x - a) / (b - a)) t * t * (3 - 2 * t)
cross = (a, b) => a.yzx * b.zxy - a.zxy * b.yzx
reflect = (d, n) => d - n * (2 * dot(d, n))
# e to the x, for x at or below zero
decay = x => max(1 + x / 256, 0)^256
# sine from plain arithmetic, with facts the compiler can use: its range, its slope, and how fast its slope changes
sin = known(x =>
  let t = x / (2 * pi)
  let f = t - round(t)
  let y = f * (8 - 16 * abs(f))
  y + 0.225 * (y * abs(y) - y), { low: -1.01, high: 1.01, steep: 1.02, bend: 1 })
cos = x => sin(x + pi / 2)
# the angle of a direction [x, y], from -pi to pi: 0 along x, a quarter turn along y
angle_of = v =>
  let a = abs(v)
  let t = min(a) / max(max(a), 0.000001)
  let s = t * t
  let r = t * (0.9998660 - s * (0.3302995 - s * (0.1801410 - s * (0.0851330 - s * 0.0208351))))
  let q = if a.y > a.x then pi / 2 - r else r
  let h = if v.x < 0 then pi - q else q
  if v.y < 0 then -h else h
turn = (a, u) => let c = cos(a) let s = sin(a) [c * u.x - s * u.y, s * u.x + c * u.y]

# ---- noise
hash2 = i =>
  let a = fract(i.xyx * [0.1031, 0.1030, 0.0973])
  let b = a + dot(a, a.yzx + 33.33)
  fract((b.x + b.y) * b.z)
hash3 = i =>
  let a = fract(i * [0.1031, 0.1030, 0.0973])
  let b = a + dot(a, a.yzx + 33.33)
  fract((b.x + b.y) * b.z)
noise2 = known(p =>
  let i = floor(p) let f = p - i let u = f * f * (3 - 2 * f)
  mix(mix(hash2(i), hash2(i + [1, 0]), u.x), mix(hash2(i + [0, 1]), hash2(i + [1, 1]), u.x), u.y), { low: 0, high: 1, steep: 2.2 })
noise3 = known(p =>
  let i = floor(p) let f = p - i let u = f * f * (3 - 2 * f)
  let flat = z => mix(mix(hash3(i + [0, 0, z]), hash3(i + [1, 0, z]), u.x), mix(hash3(i + [0, 1, z]), hash3(i + [1, 1, z]), u.x), u.y)
  mix(flat(0), flat(1), u.z), { low: 0, high: 1, steep: 3.3 })
layers = (n, f) => p => fold(n, 0, (sum, i) => sum + f(p * fold(i, 1, (a, k) => a * 2.03) + i * 17) * fold(i, 0.5, (a, k) => a / 2))

# ---- space: a point to a point
move = by => shape => p => shape(p - by)
spin = angle => shape => p => let q = turn(angle, p.xz) shape([q.x, p.y, q.y])
tilt = angle => shape => p => let q = turn(angle, p.xy) shape([q.x, q.y, p.z])
nod = angle => shape => p => let q = turn(angle, p.yz) shape([p.x, q.x, q.y])
# copies on a grid. `shape` also gets the number of its cell and must stay `gap` clear of the cell's edge
repeat = (every, gap) => shape => p =>
  let t = p.xz / every let cell = round(t) let q = (t - cell) * every
  let edge = every / 2 + gap
  let s = shape([q.x, p.y, q.y], cell)
  { ...s, d: min(s.d, min(min(edge - q.x, edge + q.x), min(edge - q.y, edge + q.y))) }

# something in every cell of an endless 3D grid, each one different: needles, leaves, grass, pebbles, bubbles. make(cell) gives a plain
# shape around [0, 0, 0], and hash3(cell) is a random number for it. It must stay inside its cell, which is `every` wide.
# Fill a shape with it: scattered(...) |> within_d(shape). Distances to the cell's walls keep a ray from jumping over a neighbour
scattered = (every, make) => known(p =>
  let cell = round(p / every) let q = p - cell * every
  min(make(cell)(q), every * 0.52 - max(abs(q))), { steep: 1 })
# a random direction and a random turn for number i, for things that shouldn't line up
tumbled = i => shape => p =>
  let a = hash3(i + 3) * 6.283 let b = hash3(i + 7) * 6.283
  let q = turn(a, p.xz) let r = turn(b, [q.x, p.y])
  shape([r.x, r.y, q.y])
# thin points in all directions from one middle: a tuft of needles, a burr, a thistle, a splash. 32 of them, `long` long and `r` thick at the root
bristles = (long, r) => p =>
  let q = abs(p)
  let one = d => let t = clamp(dot(q, d), 0, long) length(q - t * d) - r * (1 - 0.8 * t / long)
  min(min(one([0.93, 0.33, 0.16]), one([0.25, 0.92, 0.3])), min(one([0.2, 0.36, 0.91]), one([0.56, 0.6, 0.57])))
# ---- distances
# work on a costly shape only near a cheap one that surrounds it
within = (outer, margin = 0.1) => shape => p => let o = outer(p) let s = shape(p) { ...s, d: if o > margin then o else max(o, s.d) }
within_d = (outer, margin = 0.1) => shape => p => let o = outer(p) if o > margin then o else max(o, shape(p))
ball = r => p => length(p) - r
block = (size, round = 0) => p => let q = abs(p) - size length(max(q, 0)) + min(max(q), 0) - round
rod = (r, h) => p => length([p.x, max(p.y - h, -p.y, 0), p.z]) - r
ring = (big, r) => p => length([length(p.xz) - big, p.y]) - r
# a flat shape pushed out along z, or spun around the y axis (its x is then the distance from the axis)
extrude = (flat, half, round = 0) => known(p => let q = [flat(p.xy) + round, abs(p.z) - half + round] length(max(q, 0)) + min(max(q), 0) - round, { steep: 1 })
lathe = flat => known(p => flat([length(p.xz), p.y]), { steep: 1 })
# a stretched ball
egg = size => known(p =>
  let s2 = size * size let a = length(p / size)
  # look for the point on the surface closest to p. Five steps are enough, and stopping early only makes the distance smaller
  let t = fold(5, max(length(size * p) - max(s2), 0), (t, i) => let w = 1 / (t + s2) let q = (size * p * w)^2 max(t + (sum(q) - 1) / max(2 * sum(q * w), 0.000001), 0))
  let n = p / (t + s2)
  if a > 1 then (dot(n, p) - length(size * n)) / max(length(n), 0.000001) else (a - 1) * min(size), { steep: 1 })
grown = size => shape => p => shape(p / size) * size
# the same for something already painted
scaled = size => shape => p => let s = shape(p / size) { ...s, d: s.d * size }
mirrored = shape => p => shape([abs(p.x), p.y, p.z])
soft_min = k => known((a, b) => let h = max(k - abs(a - b), 0) min(a, b) - h * h / (4 * k), { steep: 1, average: true })
soft_max = k => (a, b) => -soft_min(k)(-a, -b)
blend = (k, b) => a => p => soft_min(k)(a(p), b(p))
cut = b => a => p => max(a(p), -b(p))
# a raised pattern that follows a surface: `mark(p)` is a flat shape's distance, `skin` the body it lies on
raised = (mark, skin, high = 0.03) => p => max(mark(p), abs(skin(p)) - high)

# a wire wound around the y axis, `gap` apart, with its middle at 0
coil = (r, thick, gap, turns) => p =>
  let far = length(p.xz)
  let a = angle_of(p.xz) / (2 * pi)
  let k = clamp(round(p.y / gap - a), -floor(turns / 2 + a), floor(turns / 2 - a))
  let up = (p.y - gap * (k + a)) * clamp(2 * far / r)
  let end = w => length(p - [r * cos(w), gap * w / (2 * pi), r * sin(w)])
  (min(length([far - r, up]), min(end(pi * turns), end(-pi * turns))) - thick) * 0.85

# ---- curved bodies
# a smooth line through a few points, left to right: curve([[0, 1], [2, 3], [5, 0]])(x) gives y. It is flat beyond both ends.
# `round` is how wide each corner is rounded: small gives creases, large gives long sweeps that pass a little inside the corners.
# Made of ramps that each start at one point. An average of straight lines can't leave their range or be steeper: facts for free
curve = (points, round = 0.2) =>
  let ramp = u => (u + sqrt(u * u + round * round)) / 2
  let parts = f => fold(points, { x: 0, y: 0, was: 0, sum: 0, first: 1 }, (s, q) =>
    let now = if s.first > 0.5 then 0 else (q.y - s.y) / (q.x - s.x)
    { x: q.x, y: q.y, was: now, sum: if s.first > 0.5 then q.y else f(s, now), first: 0 })
  let least = fold(points, 1000000, (m, q) => min(m, q.y)) let most = fold(points, -1000000, (m, q) => max(m, q.y))
  known(x => let s = parts((s, now) => s.sum + (now - s.was) * ramp(x - s.x)) s.sum - s.was * ramp(x - s.x), { low: least, high: most, steep: steep_of(points) })
# the steepest stretch between neighbours
steep_of = points => let s = fold(points, { x: 0, y: 0, most: 0.001, first: 1 }, (s, q) => { x: q.x, y: q.y, most: if s.first > 0.5 then s.most else max(s.most, abs(q.y - s.y) / (q.x - s.x)), first: 0 }) s.most
# 1 at 0, falling smoothly to 0 around `wide`: for bulges and dents added to a line
bump = (x, wide) => let q = max(1 - (x / wide)^2, 0) q * q
# a body lying along x: under the height `top(x, z)`, over `bottom(x, z)`, and `side(x, y)` wide to each side of z = 0.
# z is given as a distance from the middle, so both sides are alike. `round` softens the edges where these meet
hull = (from, to, top, bottom, side, round = 0.1) => p => let z = abs(p.z) let m = soft_max(round)
  m(m(p.y - top(p.x, z), bottom(p.x, z) - p.y), m(z - side(p.x, p.y), max(from - p.x, p.x - to)))

# ---- limbs: necks, tails, horns, fingers, legs, roots, branches, hair
# a smooth tube through a few points [x, y, z, r], where r is how thick it is there. It passes a little inside the corners
limb = points => known(p => along(points)(p).d, { steep: 1 })
# where p is beside such a tube: d, the distance to its skin; long, how far along from the first point; t, the same from 0 to 1;
# r, how thick it is there; dir, which way it runs; out, the direction from its middle to p
along = points => p =>
  let s = bends(points, { d: 99999, long: 0, r: 0, dir: [1, 0, 0], off: [0, 1, 0], sum: 0, slow: 1 }, (s, a, b, c) =>
    let far = piece(p, a, b, c) let near = far.d < s.d
    { d: if near then far.d else s.d, long: if near then s.sum + far.long else s.long, r: if near then far.r else s.r, dir: if near then far.dir else s.dir
    , off: if near then far.off else s.off, sum: s.sum + far.all, slow: min(s.slow, far.slow) })
  { d: s.d * s.slow, long: s.long, t: s.long / s.sum, r: s.r, dir: normalize(s.dir), out: normalize(s.off) }
# each inner point bends one piece, which runs from halfway to its neighbour before to halfway to the one after. f(state, from, bend, to)
bends = (points, start, f) =>
  let count = fold(points, 0, (n, q) => n + 1)
  let first = fold(points, { p: [0, 0, 0, 0], new: 1 }, (s, q) => if s.new > 0.5 then { p: q, new: 0 } else s).p
  fold(points, { i: 0, a: first, b: first, s: start }, (o, c) =>
    let from = if o.i < 2.5 then o.a else (o.a + o.b) / 2
    let to = if o.i > count - 1.5 then c else (o.b + c) / 2
    let s = if count < 2.5 then (if o.i > 0.5 then f(o.s, o.b, (o.b + c) / 2, c) else o.s) else if o.i > 1.5 then f(o.s, from, o.b, to) else o.s
    { i: o.i + 1, a: o.b, b: c, s }).s
# one bent piece: a + 2 t u + t^2 v. The nearest place is found by three steps from where it would be on a straight one
piece = (p, a, b, c) =>
  let u = b.xyz - a.xyz let v = a.xyz - 2 * b.xyz + c.xyz let q = p - a.xyz let w = c.xyz - a.xyz
  let uu = dot(u, u) let uv = dot(u, v) let vv = dot(v, v) let qu = dot(q, u) let qv = dot(q, v)
  let t = fold(3, clamp(dot(q, w) / max(dot(w, w), 0.000001)), (t, i) =>
    let fast = uu + t * (2 * uv + t * vv)
    clamp(t + (qu + t * (qv - 2 * uu - t * (3 * uv + t * vv))) / max(2 * fast - qv + t * (2 * uv + t * vv), fast, 0.000001)))
  let off = q - t * (2 * u + t * v) let r = a.w + t * (2 * (b.w - a.w) + t * (a.w - 2 * b.w + c.w))
  let all = length_of(a, b, c)
  let thin = max(abs(b.w - a.w) / max(length(u), 0.000001), abs(c.w - b.w) / max(length(c.xyz - b.xyz), 0.000001))
  { d: length(off) - r, long: t * all, all, r, dir: u + t * v, off, slow: 1 / sqrt(1 + thin * thin) }
# a place on such a curve, t from 0 to 1: { at, r, dir }
spot = (points, t) =>
  let total = bends(points, 0, (n, a, b, c) => n + length_of(a, b, c))
  let s = bends(points, { at: [0, 0, 0, 0], dir: [1, 0, 0], sum: 0 }, (s, a, b, c) =>
    let all = length_of(a, b, c) let k = clamp((t * total - s.sum) / all)
    if t * total >= s.sum - 0.0001 then { at: a + k * (2 * (b - a) + k * (a - 2 * b + c)), dir: (b.xyz - a.xyz) * (1 - k) + (c.xyz - b.xyz) * k, sum: s.sum + all } else { ...s, sum: s.sum + all })
  { at: s.at.xyz, r: s.at.w, dir: normalize(s.dir) }
length_of = (a, b, c) => (length(c.xyz - a.xyz) + length(b.xyz - a.xyz) + length(c.xyz - b.xyz)) / 2
# put a shape on such a curve. In the shape x runs along the curve, y points away from it towards `up`, and [0, 0, 0] is its middle
fixed = (points, t, up = [0, 1, 0]) => shape =>
  let s = spot(points, t) let z = normalize(cross(s.dir, up)) let y = cross(z, s.dir)
  p => let q = p - s.at shape([dot(q, s.dir), dot(q, y), dot(q, z)])
# many of them in a row: spines, ribs, teeth, chain links, posts. make(i, r) gives number i, where the curve is r thick
strung = (points, count, make, up = [0, 1, 0], from = 0, to = 1) => p =>
  fold(count, 99999, (d, i) => let t = from + (to - from) * (i + 0.5) / count min(d, (make(i, spot(points, t).r) |> fixed(points, t, up))(p)))
# a thin skin hung between three points: wings, sails, cloaks, leaves, webbed feet. `sag` lets its middle hang to one side,
# and `hollow` curves the edge between b and c in towards a
sheet = (a, b, c, thick = 0.02, sag = 0, hollow = 0) =>
  let flat = cross(b - a, c - a) let n = normalize(flat) let area = max(length(flat), 0.000001)
  let edge = (from, to) => { n: normalize(cross(to - from, n)), high: area / max(length(to - from), 0.000001) }
  let ea = edge(b, c) let eb = edge(c, a) let ec = edge(a, b)
  let least = min(ea.high, eb.high, ec.high)
  known(p =>
    let x = dot(p - b, ea.n) let y = dot(p - c, eb.n) let z = dot(p - a, ec.n)
    let wa = clamp(-x / ea.high) let wb = clamp(-y / eb.high) let wc = clamp(-z / ec.high)
    let up = dot(p - a, n) - sag * min(27 * wa * wb * wc, 1)
    let side = max(max(x + hollow * 4 * wb * wc, y), z)
    (length([max(side, 0), up]) - thick) / sqrt(1 + (5 * sag / least)^2 + (3 * hollow / least)^2), { steep: 1 })

# ---- surfaces: a distance plus what it looks like. A look takes { p, n } and gives a record
# `at.own` is the same point before the thing was moved and turned, and `at.shape` the thing itself, so marks stay on it
paint = look => shape => p => { d: shape(p), look: at => look({ ...at, own: p, shape }) }
matte = color => at => { color, rough: 1, mirror: 0, glow: [0, 0, 0], n: at.n }
over = (amount, top) => under => at => let t = amount(at) let a = under(at) let b = top(at)
  { color: mix(a.color, b.color, t), rough: mix(a.rough, b.rough, t), mirror: mix(a.mirror, b.mirror, t), glow: mix(a.glow, b.glow, t), n: mix(a.n, b.n, t) }
# put a mark on a surface: `flat` is a flat shape as seen from the side `from` points to, `top` the mark's own look
stamp = (flat, top, from = [0, 0, 1], edge = 0.002) =>
  let f = normalize(from)
  let right = if abs(f.y) > 0.99 then [1, 0, 0] else normalize([f.z, 0, -f.x])
  let up = cross(f, right)
  over(at => if dot(normalize(slope(at.shape, at.own)), f) > 0.3 then clamp(0.5 - flat([dot(at.own, right), dot(at.own, up)]) / edge) else 0, top)
glowing = light => under => at => { ...under(at), glow: light(at) }
join = b => a => p => let x = a(p) let y = b(p) if x.d < y.d then x else y

# ---- light: a ray to a colour
camera = (from, to, zoom = 1.6) => xy =>
  let f = normalize(to - from) let r = normalize(cross(f, [0, 1, 0])) let u = cross(r, f)
  let s = (xy - [width / 2, height / 2]) * (2 / height)
  { from, dir: normalize(f * zoom + r * s.x - u * s.y) }
# follow a ray, then hand what it found to `shade`, or the sky if it found nothing
see = (world, far, shade, sky) => ray =>
  let h = trace(world, { ...ray, far })
  let n = normalize(slope(world, h.at))
  let m = world(h.at).look({ p: h.at, n, dir: ray.dir })
  if h.hit then { ...shade({ p: h.at, n: m.n, face: n, t: h.t, dir: ray.dir, m }), sky: 0 } else { color: sky(ray.dir), depth: far, n: [0, 0, 0], sky: 1 }
# fill the air with stuff that has no surface, such as smoke, fire, haze or cloud. `stuff(p)` gives { thick, light }: the
# share of light lost per length there, and the light given per length. It is looked for up to `far` from the eye
filled = (stuff, far) => shot => ray => let s = shot(ray) let g = gather(stuff, { from: ray.from, dir: ray.dir, far: min(s.depth, far) })
  { ...s, color: s.color * g.left + g.light }
# a real lens: things `sharp` away from the eye are sharp, and the rest blurs more the wider the lens is. Put it last, before `render`
lens = (wide, sharp) => shot => ray =>
  let r = normalize(cross(ray.dir, [0, 1, 0.001])) let up = cross(r, ray.dir)
  average(u => let out = wide * sqrt(u.x) let off = out * (r * cos(2 * pi * u.y) + up * sin(2 * pi * u.y))
    shot({ from: ray.from + off, dir: normalize(ray.dir * sharp - off) }))
# sunbeams: how much of the way along a ray the sun reaches, 0 to 1. `blocks` is a plain shape that casts the shadows: use simple
# stand-ins such as eggs for leaves, for mist can't show more. `far` is where to stop, such as how far the ray got
sunlit = (blocks, sun, far, reach = 40) => ray =>
  average(u => if trace(blocks, { from: ray.from + ray.dir * (far * u.x), dir: sun, far: reach }).hit then 0 else 1)
# light in the air inside a cone that opens downwards from `tip`. `wide` is its radius one unit below the tip.
# `thick` says how much light a point in it sends back: a number, or a list for colour. Added up at 24 points along the ray
shaft = (tip, wide, bottom, thick) => (ray, depth) =>
  let k = 1 + wide * wide let o = ray.from - tip let d = ray.dir
  let a = 1 - k * d.y * d.y let b = dot(o, d) - k * o.y * d.y let c = dot(o, o) - k * o.y * o.y
  let far = sqrt(max(b * b - a * c, 0)) / max(a, 0.001) let mid = -b / max(a, 0.001)
  let start = clamp(mid - far, 0, depth) let end = clamp(mid + far, 0, depth) let step = (end - start) / 24
  fold(24, 0, (sum, i) => let p = ray.from + d * (start + step * (i + 0.5))
    sum + thick(p) * (if p.y < tip.y and p.y > bottom then step else 0))
# glowing specks in the air, such as dust, sparks or fireflies. `place` takes a number, 0 to count - 1, and gives { at, r }.
# They are light and not things, so they are cheap: no ray has to look for them
specks = (count, place) => (ray, depth) => fold(count, 0, (sum, i) =>
  let s = place(i) let q = s.at - ray.from let t = dot(q, ray.dir)
  sum + (if t > 0 and t < depth then smooth(s.r, s.r * 0.5, length(q - ray.dir * t)) else 0))
render = (camera, light) => xy => light(camera(xy))

# ---- costly light at lower resolution
# Works out `light` (a point to a list of numbers) once per `shrink` x `shrink` pixels. A pixel takes it from its four
# neighbours that lie on the same surface, if those differ by less than `agree`. Otherwise it is worked out in full.
sparse = (world, camera, light, shrink = 2, agree = 0.1, enough = 0.1, far = 160) =>
  let few = store(xy =>
    let h = trace(world, { ...camera(xy), far })
    let n = if h.hit then normalize(slope(world, h.at)) else [0, 0, 0]
    { p: h.at, n, v: if h.hit then light({ p: h.at, face: n }) else light({ p: h.at, face: n }) * 0 }, { shrink })
  xy => at =>
    let q = xy / shrink - 0.5 let i = floor(q) let f = q - i
    let one = o => let c = few((i + o + 0.5) * shrink)
      let side = o * f + (1 - o) * (1 - f)
      let same = if abs(dot(at.face, c.p - at.p)) < 0.004 * at.t and dot(c.n, at.face) > 0.9 then 1 else 0
      { w: side.x * side.y * same, high: if same > 0.5 then c.v else c.v * 0 - 9, low: if same > 0.5 then c.v else c.v * 0 + 9, v: c.v }
    let a = one([0, 0]) let b = one([1, 0]) let c = one([0, 1]) let d = one([1, 1])
    let high = max(max(a.high, b.high), max(c.high, d.high)) let low = min(min(a.low, b.low), min(c.low, d.low))
    let found = a.w + b.w + c.w + d.w
    if found > enough and max(high - low) < agree then (a.v * a.w + b.v * b.w + c.v * c.w + d.v * d.w) / max(found, 0.0001) else light(at)

# ---- flat painting: a shape is a point to a distance, below zero inside. Points are in the pixels of a picture `page` high
page = 1500
painted = under => xy => under((xy + 0.5) * (page / height))
# how much of a pixel a shape covers
cover = d => clamp(0.5 - d * height / page)
disc = (at, r) => q => length(q - at) - r
oval = (at, size, angle = 0) => q => let p = turn(-angle, q - at) let a = length(p / size) a * (a - 1) / max(length(p / (size * size)), 0.000001)
to_line = (q, a, b) => let u = b - a length(q - a - u * clamp(dot(q - a, u) / max(dot(u, u), 0.000001)))
line = (a, b, r) => known(q => to_line(q, a, b) - r, { steep: 1 })
# through all the points, one after another. `line` and `path` also work with 3D points
path = (points, r) => known(q => fold(points, { d: 99999, last: fold(points, { first: 1, p: 0 }, (s, p) => { first: 0, p: if s.first > 0.5 then p else s.p }).p }, (s, p) => { d: min(s.d, to_line(q, s.last, p)), last: p }).d - r, { steep: 1 })
# any outline, dents too, its corners in order. A negative `grow` shrinks it, a positive one also rounds it
polygon = (points, grow = 0) => known(q =>
  let s = fold(points, { d: 99999, side: 1, last: fold(points, [0, 0], (s, p) => p) }, (s, p) =>
    let a = p - q let b = s.last - q
    let left = (b.x - a.x) * a.y - (b.y - a.y) * a.x
    let up = a.y <= 0 and b.y > 0 and left < 0
    let down = a.y > 0 and b.y <= 0 and left > 0
    { d: min(s.d, to_line(q, s.last, p)), side: if up or down then -s.side else s.side, last: p })
  s.d * s.side - grow, { steep: 1 })
any = shapes => q => fold(shapes, 99999, (d, shape) => min(d, shape(q)))
without = b => a => q => max(a(q), -b(q))
rim = r => shape => q => abs(shape(q)) - r
# draw a shape around [0, 0], then put it somewhere, turned and resized
placed = (at, angle = 0, size = 1) => shape => q => shape(turn(-angle, q - at) / size) * size
# edges that wander a little, as if cut or drawn by hand
wobbly = (much, every = 30) => shape => q => shape(q + (([noise2(q / every), noise2(q / every + 40)]) - 0.5) * (2 * much))
# colour over what is there. `amount` says how strong it is from place to place
lay = (shape, color, amount = q => 1) => under => q => mix(under(q), color, cover(shape(q)) * amount(q))
# the same with a colour that changes from place to place
wash = (shape, color, amount = q => 1) => under => q => mix(under(q), color(q), cover(shape(q)) * amount(q))
# paint texture, around 0: grain is dry paper, strokes run along `angle`
grain = (size = 3) => q => layers(3, noise2)(q / size) - 0.44
strokes = (long, wide, angle = 0) => q => layers(3, noise2)(turn(-angle, q) / [long, wide]) - 0.44

# ---- glass, liquid and studio light
# a direction bent by going from one stuff into another: `ratio` is the old bend over the new. Turns back if it can't get out
refract = (d, n, ratio) => let c = -dot(n, d) let k = 1 - ratio * ratio * (1 - c * c)
  if k < 0 then reflect(d, n) else normalize(d * ratio + n * (ratio * c - sqrt(max(k, 0))))
# what a ray sees through clear stuff. `skins(p)`: distance to the nearest boundary, never negative. `medium(p)`: the stuff
# there, { bend, soak, glow }: how much it bends light (air 1, water 1.33, glass 1.5), colour lost per length, colour it gives.
# `solids`: painted things in or around it, lit by `lit({ p, n, dir, m })`. `sky(dir)`: what is beyond
through = (bounces, skins, medium, solids, lit, sky, far = 20) => ray =>
  let all = p => min(skins(p), solids(p).d)
  let hop = s =>
    let h = trace(all, { from: s.from, dir: s.dir, far }) let raw_n = normalize(slope(all, h.at))
    let n = if dot(raw_n, s.dir) > 0 then -raw_n else raw_n
    let was = medium(h.at - s.dir * 0.006) let now = medium(h.at + s.dir * 0.006)
    let kept = decay(-was.soak * h.t) let left = s.left * kept
    let color = s.color + s.left * was.glow * (1 - kept)
    let out = refract(s.dir, n, was.bend / now.bend)
    if s.on < 0.5 then s
    else if not h.hit then { from: s.from, dir: s.dir, left, color: s.color + s.left * sky(s.dir), on: 0 }
    else if solids(h.at).d < skins(h.at) then { from: s.from, dir: s.dir, left, color: color + left * lit({ p: h.at, n: raw_n, dir: s.dir, m: solids(h.at).look({ p: h.at, n: raw_n, dir: s.dir }) }), on: 0 }
    else { from: h.at + out * 0.008, dir: out, left, color, on: 1 }
  let end = fold(bounces, { from: ray.from, dir: ray.dir, left: [1, 1, 1], color: [0, 0, 0], on: 1 }, (s, i) => hop(s))
  end.color + end.left * end.on * sky(end.dir)
# how much light gets from `from` along `dir` through cloudy stuff such as wax, skin, frosted plastic or leaves: 1 is all, 0 none.
# `soak` is the loss per length inside `shape`, `far` how far to look. One rule for thin edges that glow and thick parts that shade
seep = (shape, from, dir, far, soak) => let step = far / 12
  decay(max(-soak * step * fold(12, 0, (s, i) => s + smooth(step * 0.5, -step * 0.5, shape(from + dir * (step * (i + 0.5))))), -200))
# a soft square lamp far away, as a shiny surface sees it: 1 inside, 0 outside. `to` is where it hangs, `edge` how soft
softbox = (d, to, wide, high, edge = 0.1) => let c = normalize(to) let r = normalize(cross(c, [0, 1, 0.01])) let u = cross(r, c) let k = dot(d, c)
  if k > 0 then smooth(wide + edge, wide, abs(dot(d, r)) / max(k, 0.01)) * smooth(high + edge, high, abs(dot(d, u)) / max(k, 0.01)) else 0

# ---- letters
# each letter as pen strokes on a grid 6 high, `w` wide. A new alphabet is another list like this
font = [
  { c: "A", w: 4, s: [[[0, 0], [2, 6], [4, 0]], [[0.7, 2], [3.3, 2]]] },
  { c: "B", w: 3.8, s: [[[0, 0], [0, 6], [2.2, 6], [3.1, 5.6], [3.4, 4.6], [3.1, 3.6], [2.2, 3.2], [0, 3.2]], [[2.2, 3.2], [3.4, 2.7], [3.8, 1.6], [3.4, 0.5], [2.2, 0], [0, 0]]] },
  { c: "C", w: 4, s: [[[4, 4.9], [3.3, 5.7], [2.1, 6], [0.9, 5.5], [0.2, 4.4], [0, 3], [0.2, 1.6], [0.9, 0.5], [2.1, 0], [3.3, 0.3], [4, 1.1]]] },
  { c: "D", w: 4, s: [[[0, 0], [0, 6], [1.7, 6], [3, 5.5], [3.8, 4.4], [4, 3], [3.8, 1.6], [3, 0.5], [1.7, 0], [0, 0]]] },
  { c: "E", w: 3.4, s: [[[3.4, 6], [0, 6], [0, 0], [3.4, 0]], [[0, 3.1], [2.8, 3.1]]] },
  { c: "F", w: 3.3, s: [[[3.3, 6], [0, 6], [0, 0]], [[0, 3.1], [2.7, 3.1]]] },
  { c: "G", w: 4.2, s: [[[4, 4.9], [3.3, 5.7], [2.1, 6], [0.9, 5.5], [0.2, 4.4], [0, 3], [0.2, 1.6], [0.9, 0.5], [2.1, 0], [3.4, 0.4], [4.1, 1.2], [4.1, 2.8], [2.4, 2.8]]] },
  { c: "H", w: 4, s: [[[0, 0], [0, 6]], [[4, 0], [4, 6]], [[0, 3.1], [4, 3.1]]] },
  { c: "I", w: 0, s: [[[0, 0], [0, 6]]] },
  { c: "J", w: 3, s: [[[3, 6], [3, 1.6], [2.6, 0.5], [1.5, 0], [0.4, 0.5], [0, 1.6]]] },
  { c: "K", w: 3.8, s: [[[0, 0], [0, 6]], [[3.7, 6], [0, 2.4]], [[1.3, 3.7], [3.8, 0]]] },
  { c: "L", w: 3.2, s: [[[0, 6], [0, 0], [3.2, 0]]] },
  { c: "M", w: 4.8, s: [[[0, 0], [0, 6], [2.4, 1.8], [4.8, 6], [4.8, 0]]] },
  { c: "N", w: 4, s: [[[0, 0], [0, 6], [4, 0], [4, 6]]] },
  { c: "O", w: 4.4, s: [[[2.2, 0], [0.9, 0.5], [0.2, 1.6], [0, 3], [0.2, 4.4], [0.9, 5.5], [2.2, 6], [3.5, 5.5], [4.2, 4.4], [4.4, 3], [4.2, 1.6], [3.5, 0.5], [2.2, 0]]] },
  { c: "P", w: 3.7, s: [[[0, 0], [0, 6], [2.2, 6], [3.3, 5.5], [3.7, 4.4], [3.3, 3.3], [2.2, 2.8], [0, 2.8]]] },
  { c: "Q", w: 4.4, s: [[[2.2, 0], [0.9, 0.5], [0.2, 1.6], [0, 3], [0.2, 4.4], [0.9, 5.5], [2.2, 6], [3.5, 5.5], [4.2, 4.4], [4.4, 3], [4.2, 1.6], [3.5, 0.5], [2.2, 0]], [[2.7, 1.6], [4.4, -0.4]]] },
  { c: "R", w: 3.8, s: [[[0, 0], [0, 6], [2.2, 6], [3.3, 5.5], [3.7, 4.4], [3.3, 3.3], [2.2, 2.8], [0, 2.8]], [[2.1, 2.8], [3.8, 0]]] },
  { c: "S", w: 3.8, s: [[[3.6, 4.9], [3, 5.7], [1.9, 6], [0.8, 5.7], [0.2, 4.7], [0.6, 3.7], [1.9, 3.1], [3.2, 2.6], [3.8, 1.5], [3.1, 0.4], [1.9, 0], [0.7, 0.3], [0, 1.2]]] },
  { c: "T", w: 4, s: [[[0, 6], [4, 6]], [[2, 6], [2, 0]]] },
  { c: "U", w: 4, s: [[[0, 6], [0, 1.9], [0.4, 0.7], [1.2, 0.1], [2, 0], [2.8, 0.1], [3.6, 0.7], [4, 1.9], [4, 6]]] },
  { c: "V", w: 4, s: [[[0, 6], [2, 0], [4, 6]]] },
  { c: "W", w: 5.6, s: [[[0, 6], [1.4, 0], [2.8, 4.6], [4.2, 0], [5.6, 6]]] },
  { c: "X", w: 4, s: [[[0, 0], [4, 6]], [[0, 6], [4, 0]]] },
  { c: "Y", w: 4, s: [[[0, 6], [2, 3], [4, 6]], [[2, 3], [2, 0]]] },
  { c: "Z", w: 3.8, s: [[[0, 6], [3.8, 6], [0, 0], [3.8, 0]]] },
  { c: "0", w: 3.8, s: [[[1.9, 0], [0.8, 0.4], [0.2, 1.5], [0, 3], [0.2, 4.5], [0.8, 5.6], [1.9, 6], [3, 5.6], [3.6, 4.5], [3.8, 3], [3.6, 1.5], [3, 0.4], [1.9, 0]]] },
  { c: "1", w: 1.6, s: [[[0, 4.8], [1.6, 6], [1.6, 0]]] },
  { c: "2", w: 3.7, s: [[[0.1, 4.6], [0.6, 5.6], [1.8, 6], [3, 5.6], [3.5, 4.5], [3.1, 3.3], [0, 0], [3.7, 0]]] },
  { c: "3", w: 3.7, s: [[[0.2, 5], [0.9, 5.8], [1.9, 6], [3, 5.6], [3.4, 4.6], [3, 3.6], [1.8, 3.2], [1.3, 3.2]], [[1.8, 3.2], [3.2, 2.8], [3.7, 1.7], [3.2, 0.5], [1.8, 0], [0.7, 0.3], [0, 1.1]]] },
  { c: "4", w: 4, s: [[[3, 0], [3, 6], [0, 1.7], [4, 1.7]]] },
  { c: "5", w: 3.7, s: [[[3.3, 6], [0.6, 6], [0.3, 3.2], [1.2, 3.7], [2.1, 3.8], [3.2, 3.3], [3.7, 2], [3.2, 0.6], [1.9, 0], [0.7, 0.3], [0, 1.1]]] },
  { c: "6", w: 3.8, s: [[[3.4, 5.2], [2.7, 5.9], [1.9, 6], [0.8, 5.4], [0.2, 4.1], [0, 2.2], [0.2, 1.1], [0.9, 0.2], [1.9, 0], [3.1, 0.4], [3.8, 1.8], [3.2, 3.2], [2, 3.6], [0.9, 3.2], [0.1, 2.2]]] },
  { c: "7", w: 3.6, s: [[[0, 6], [3.6, 6], [1.2, 0]]] },
  { c: "8", w: 3.8, s: [[[1.9, 3.2], [0.7, 3.7], [0.3, 4.6], [0.8, 5.6], [1.9, 6], [3, 5.6], [3.5, 4.6], [3.1, 3.7], [1.9, 3.2], [0.5, 2.7], [0, 1.6], [0.5, 0.5], [1.9, 0], [3.3, 0.5], [3.8, 1.6], [3.3, 2.7], [1.9, 3.2]]] },
  { c: "9", w: 3.8, s: [[[0.4, 0.8], [1.1, 0.1], [1.9, 0], [3, 0.6], [3.6, 1.9], [3.8, 3.8], [3.6, 4.9], [2.9, 5.8], [1.9, 6], [0.7, 5.6], [0, 4.2], [0.6, 2.8], [1.8, 2.4], [2.9, 2.8], [3.7, 3.8]]] },
  { c: " ", w: 1.6, s: [] },
  { c: ".", w: 0, s: [[[0, 0]]] },
  { c: ",", w: 0.4, s: [[[0.4, 0], [0, -1.1]]] },
  { c: "!", w: 0, s: [[[0, 6], [0, 1.9]], [[0, 0]]] },
  { c: "'", w: 0, s: [[[0, 6], [0, 4.7]]] },
  { c: ":", w: 0, s: [[[0, 0.8]], [[0, 3.6]]] },
  { c: "-", w: 2.2, s: [[[0, 2.9], [2.2, 2.9]]] },
  { c: "+", w: 3, s: [[[0, 2.9], [3, 2.9]], [[1.5, 1.4], [1.5, 4.4]]] },
  { c: "/", w: 2.8, s: [[[0, -0.5], [2.8, 6.5]]] },
  { c: "?", w: 3.4, s: [[[0, 4.7], [0.6, 5.7], [1.7, 6], [2.9, 5.6], [3.4, 4.6], [2.9, 3.6], [1.7, 2.8], [1.7, 1.9]], [[1.7, 0]]] },
  { c: "%", w: 4.6, s: [[[0.4, 0], [4.2, 6]], [[0.9, 4], [0, 5], [0.9, 6], [1.8, 5], [0.9, 4]], [[3.7, 0], [2.8, 1], [3.7, 2], [4.6, 1], [3.7, 0]]] },
  { c: "&", w: 4.2, s: [[[4.2, 0], [0.8, 4.2], [0.8, 5.4], [1.7, 6], [2.6, 5.4], [2.6, 4.3], [0.4, 2.4], [0, 1.3], [0.6, 0.3], [1.8, 0], [3.1, 0.7], [4, 2.4]]] },
  { c: "#", w: 4, s: [[[0.8, 0], [1.6, 6]], [[2.6, 0], [3.4, 6]], [[0.2, 2], [3.8, 2]], [[0.4, 4], [4, 4]]] }
]
no_letter = { w: 3, s: [[[0, 0], [0, 6], [3, 6], [3, 0], [0, 0]]] }
# text in quotes as one flat shape around [0, 0]. Capitals are 1 high and y goes up. `thick` is the pen's width, `gap` the space between letters
letters = (text, thick = 0.14, gap = 0.3, font = font) =>
  let all = fold(text, { x: 0, d: q => 99999 }, (so_far, code) =>
    let big = if code >= 97 and code <= 122 then code - 32 else code
    let g = fold(font, no_letter, (a, g) => if abs(g.c.x - big) < 0.5 then { w: g.w, s: g.s } else a)
    { x: so_far.x + g.w / 6 + gap, d: q => fold(g.s, so_far.d(q), (d, stroke) => min(d, path(stroke, 0)((q - [so_far.x, 0]) * 6) / 6)) })
  let half = (all.x - gap) / 2
  q => all.d(q + [half, 0.5]) - thick / 2
# upside down, for `painted` pictures, where y goes down
flipped = shape => q => shape([q.x, -q.y])
# wrap a flat shape around the y axis like a label, `r` from it, with its middle at the front. For `raised` and `wrap`
around = (flat, r) => p => flat([angle_of([p.z, p.x]) * r, p.y])
wrap = (flat, top, r, edge = 0.002) => over(at => clamp(0.5 - around(flat, r)(at.own) / edge), top)

# ---- pictures: a picture to a picture
# the finished colours of a picture at evenly spread pixels, row by row from the top, for `--print`
pixels = (picture, across = 16, down = 9) => list(down, y => list(across, x =>
  round(picture([floor((x + 0.5) * width / across) + 0.5, floor((y + 0.5) * height / down) + 0.5]) * 100) / 100))
luma = c => dot(c, [0.3, 0.6, 0.1])
# read between pixels
between = (pic, shrink) => xy => let q = xy / shrink - 0.5 let i = floor(q) let f = q - i
  let at = o => pic((i + o + 0.5) * shrink)
  mix(mix(at([0, 0]), at([1, 0]), f.x), mix(at([0, 1]), at([1, 1]), f.x), f.y)
# a picture of soft things, such as mist, drawn small, blurred and read back at full size: `shrink` times fewer pixels each way
softly = (pic, shrink = 4) =>
  let small = store(pic, { shrink })
  let blur = (src, step) => xy => fold([-2, -1, 0, 1, 2], 0, (s, i) => s + src(xy + step * i) * (0.3 - 0.05 * i * i))
  between(store(blur(store(blur(small, [shrink, 0]), { shrink }), [0, shrink]), { shrink }), shrink)
bloom = (amount, from = 1) => pic =>
  let bright = store(xy => let c = pic(xy).color + pic(xy + [2, 2]).color + pic(xy + [2, 0]).color + pic(xy + [0, 2]).color max(c / 4 - from, 0), { shrink: 4 })
  let blur = (src, step) => xy => fold(17, [0, 0, 0], (s, i) => s + src(xy + step * (i - 8)) * decay(-(i - 8)^2 / 24)) / 8.6
  let across = store(blur(bright, [4, 0]), { shrink: 4 })
  let soft = store(blur(across, [0, 4]), { shrink: 4 })
  let wide = store(blur(soft, [16, 0]), { shrink: 4 })
  let wider = store(blur(wide, [0, 16]), { shrink: 4 })
  xy => { ...pic(xy), color: pic(xy).color + (between(soft, 4)(xy) + between(wider, 4)(xy)) * (amount / 2) }
# ink where depth or direction jumps. `width` is in thousandths of the picture's height, about 0.8 (fine) to 2 (bold). `inside` above 0 also draws it where the colour changes: 1 for strong changes only, 5 for faint ones
outline = (width, ink, inside = 0) => pic =>
  let found = store(xy => let a = pic(xy)
    let edge = o => let b = pic(xy + o) let c = pic(xy - o)
      max(max(smooth(0.02, 0.06, abs(b.depth + c.depth - 2 * a.depth) / a.depth), smooth(0.5, 0.9, length(b.n - c.n) / 1.4) * smooth(60, 20, a.depth)), if inside > 0 then smooth(0.3, 0.6, length(b.color - c.color) * inside) else 0)
    { on: max(edge([1, 0]), edge([0, 1])) })
  # then softened and cut off again, which rounds the pixel steps away
  let w = clamp(width * height / 1000, 0.55, 1.6)
  let near = fold(25, 0, (m, i) => let o = [i - 5 * floor(i / 5) - 2, floor(i / 5) - 2] m + decay(-dot(o, o) / (2 * w * w)))
  xy => let ink_here = smooth(0.3, 0.65, fold(25, 0, (m, i) => let o = [i - 5 * floor(i / 5) - 2, floor(i / 5) - 2] m + found(xy + o).on * decay(-dot(o, o) / (2 * w * w))) / near)
    { ...pic(xy), color: mix(pic(xy).color, ink, ink_here) }
# film-like curve, then the encoding screens expect
film = (exposure = 1) => pic => xy => let x = pic(xy).color * exposure
  let c = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)) screen(c)
screen = c => let a = sqrt(clamp(c)) let b = sqrt(a) clamp(0.585122 * a + 0.783140 * b - 0.368262 * sqrt(b))

# ---- checking a shape while building it: cheap looks, no lights
# front, right side, top and corner in one picture, without perspective. `size` is half the height each shows
sides = (at, size) => xy =>
  let half = [width / 2, height / 2] let cell = floor(xy / half)
  let s = (xy - (cell + 0.5) * half) * (4 * size / height)
  let right = cell.x > 0.5 let low = cell.y > 0.5
  let f = if low then (if right then normalize([-1, -0.8, -1]) else [0, -1, 0]) else (if right then [-1, 0, 0] else [0, 0, -1])
  let r = if low then (if right then normalize([1, 0, -1]) else [1, 0, 0]) else (if right then [0, 0, -1] else [1, 0, 0])
  let u = cross(r, f)
  { from: at - f * (size * 4) + r * s.x - u * s.y, dir: f }
# one ray, and no material unless the look asks for it
plain = (shape, color, far = 200) => ray =>
  let h = trace(shape, { ...ray, far }) let n = normalize(slope(shape, h.at))
  if h.hit then { color: color({ p: h.at, n, dir: ray.dir }), depth: h.t, n } else { color: [1, 1, 1], depth: far, n: [0, 0, 0] }
as_shown = p => xy => screen(p(xy).color ^ 2)
drawing = (shape, camera) => render(camera, plain(shape, at => [1, 1, 1])) |> (p => store(p)) |> outline(1, [0.05, 0.05, 0.1]) |> as_shown
clay = (shape, camera) => render(camera, plain(shape, at => [0.8, 0.78, 0.75] * (0.25 + 0.75 * max(-dot(at.n, at.dir), 0)))) |> as_shown
facing = (shape, camera) => render(camera, plain(shape, at => at.n * 0.5 + 0.5)) |> as_shown
colours = (shape, camera) => render(camera, plain(shape, at => let m = shape(at.p).look(at) sqrt(m.color + m.glow))) |> (p => store(p)) |> outline(1, [0.05, 0.05, 0.1]) |> as_shown
# a cut through the shape at height z: inside dark, and a line for every `every` of distance. No rays at all
cut_through = (shape, at, size, every = 0.25) => xy =>
  let s = (xy - [width / 2, height / 2]) * (2 * size / height) let d = shape(at + [s.x, -s.y, 0]).d
  let near = abs(fract(d / every + 0.5) - 0.5) * every / (2 * size / height)
  screen((if d < 0 then [0.25, 0.3, 0.45] else [0.95, 0.93, 0.88]) * (0.6 + 0.4 * clamp(near)) ^ 2)
