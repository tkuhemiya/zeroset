# A cat-eared glass bottle of green tonic, in a photo studio. Real refraction: rays bend at every boundary they meet.

# ---- shapes
soft_max = k => (a, b) => -soft_min(k)(-a, -b)
# a box with its edges cut at 45 degrees and slightly rounded
gem_box = (size, corner, k) => known(p => let q = abs(p) - size let m = soft_max(k)
  m(m(m(q.x, q.y), q.z), m(m((q.x + q.z + corner) * 0.7071, (q.x + q.y + corner * 0.6) * 0.7071), (q.y + q.z + corner * 0.6) * 0.7071)), { steep: 1 })
size = [1.1, 0.92, 0.86]
# an ear leans out a little and is dished on both faces, so its rim catches the light
ear_flat = polygon([[-0.33, -0.16], [0.3, -0.16], [-0.12, 0.42]], 0.05)
dish_flat = polygon([[-0.2, 0.0], [0.13, 0.0], [-0.1, 0.27]], 0.04)
ear = p => let q = [p.x, p.y, abs(p.z)] soft_max(0.05)(extrude(ear_flat, 0.13, 0.05)(q), -extrude(dish_flat, 0.09, 0.03)(q - [0, 0, 0.15]))
body = gem_box(size, 0.36, 0.05)
ears = p => ear([-abs(p.x) + 0.78, p.y - 0.95, p.z + 0.1])
outer = p => soft_min(0.06)(body(p), ears(p))
cavity = gem_box(size - 0.09, 0.33, 0.05)
level = p => 0.38 + 0.035 * sin(p.x * 3.2 + 0.6) + 0.02 * sin(p.z * 5 + p.x * 2)
bubble_at = i => let r = k => hash2([i * 3.7 + 1, k * 1.9 + 2]) [r(1) * 1.7 - 0.85, r(2) * 1.05 - 0.75, 0.2 + r(3) * 0.3]
bubbles = p => fold(16, 99, (d, i) => min(d, length(p - bubble_at(i)) - 0.012 - 0.03 * hash2([i, 9.3]) ^ 3))

# ---- what floats inside
cat_rows = [[-3, 3, -3], [-4, 4, -2], [-4, 4, -1], [-5, 5, 0], [-4, 4, 1], [-4, 4, 2]]
tile = 0.072
cat_flat = q => let g = q / tile
  let row = (x0, x1, y) => let m = [(x0 + x1) / 2, y] let h = abs(g - m) - [(x1 - x0) / 2 + 0.5, 0.5] max(h)
  let face = fold(cat_rows, 99, (d, r) => min(d, row(r.x, r.y, r.z)))
  let left = min(row(-4, -3, 3), row(-4, -4, 4)) let right = min(row(3, 4, 3), row(4, 4, 4))
  let whiskers = min(row(-6, -5, -1.0), row(5, 6, -1.0))
  let eyes = max([abs(abs(g.x) - 2), abs(g.y - 0.5)] - [0.5, 1])
  let mouth = min(row(0, 0, -0.5), min(row(-1, -1, -1.5), row(1, 1, -1.5)))
  max(min(face, min(min(left, right), whiskers)), -min(eyes, mouth)) * tile
cat = extrude(cat_flat, 0.05, 0.004) |> move([-0.12, -0.16, 0.6])
cat_look = at => let g = abs(fract((at.p.xy - [-0.12, -0.16]) / tile + 0.5) - 0.5) let line_ = smooth(0.5, 0.44, max(g))
  matte([0.93, 0.88, 0.42] * (0.72 + 0.28 * line_))(at)
pill = line([-0.09, 0, 0], [0.09, 0, 0], 0.062)
pill_look = (at_, angle) => at => let x = turn(angle, (at.p - at_).xy).x matte(if x < 0 then [0.95, 0.6, 0.05] else [0.92, 0.9, 0.85])(at)
pill_a = pill |> tilt(0.6) |> move([-0.42, -0.6, 0.62]) |> paint(pill_look([-0.42, -0.6, 0.62], 0.6))
pill_b = pill |> tilt(2.4) |> move([0.42, -0.62, 0.62]) |> paint(pill_look([0.42, -0.62, 0.62], 2.4))
wedge = extrude(polygon([[-0.09, -0.07], [0.09, -0.07], [0, 0.09]], 0.02), 0.03, 0.01)
wedges = any([wedge |> tilt(0.2) |> move([0.5, -0.3, 0.6]), wedge |> move([0.05, -0.68, 0.65])]) |> paint(at => { ...matte([0.2, 0.75, 0.12])(at), glow: [0.05, 0.25, 0.02] + 0.5 * (1 - abs(at.n.z)) })
inside = cat |> paint(cat_look) |> join(pill_a) |> join(pill_b) |> join(wedges)

# ---- outside: the cap and the label
ridges = p => let r = length(p.xz) let a = p.x / max(r, 0.01) let b = p.z / max(r, 0.01)
  let w = fold(5, [a, b], (v, i) => [v.x * v.x - v.y * v.y, 2 * v.x * v.y]) w.x
cap = p => let q = p - [-0.08, 1.05, 0.02] let r = length(q.xz)
  let d = [r - 0.33 - 0.012 * ridges(q) * smooth(0.1, 0.06, q.y), abs(q.y) - 0.13]
  (length(max(d + 0.03, 0)) + min(max(d + 0.03), 0) - 0.03 + 0.012 * smooth(0.004, 0.02, abs(r - 0.25)) * smooth(0.1, 0.12, q.y) - 0.012) * 0.8
gold = at => { color: [1, 0.68, 0.22], rough: 0.3, mirror: 1, glow: [0, 0, 0], n: normalize(at.n + 0.05 * (noise2([length(at.p.xz) * 160, at.p.y * 60]) - 0.5)) }
label = block([0.17, 0.72, 0.012], 0.004) |> move([-0.62, 0.0, 0.872])
label_look = at => let q = at.p.xy - [-0.62, 0.0]
  let dots = min(length(q - [0.1, 0.62]), min(length(q - [0.1, 0.56]), length(q - [0.1, 0.5]))) - 0.02
  matte(if dots < 0 then [0.15, 0.17, 0.15] else if length(q - [-0.1, 0.63]) < 0.03 then [0.2, 0.5, 0.1] else [0.95, 0.93, 0.9])(at)
around = cap |> paint(gold) |> join(label |> paint(label_look))
things = inside |> join(around)

# ---- the studio: soft boxes of light on a grey ground
studio = d => [0.045, 0.045, 0.047]
  + [1, 1, 1] * (3 * softbox(d, [-1, 0.6, 0.35], 0.16, 1.2, 0.2) + 2.6 * softbox(d, [1, 0.3, 0.12], 0.1, 1.2, 0.15) + 1.2 * softbox(d, [0.3, 1, -1.1], 0.7, 0.12, 0.12) + 1.5 * softbox(d, [0.1, -0.5, 1], 1, 0.06, 0.1))
  + [0.9, 0.95, 0.35] * (0.5 * softbox(d, [0.35, -0.35, -1], 0.25, 0.35, 0.5) )

# ---- light through glass and liquid
medium = p => if outer(p) > 0 then { bend: 1, soak: [0, 0, 0], glow: [0, 0, 0] }
  else if cavity(p) > 0 then { bend: 1.5, soak: [0.9, 0.25, 0.85], glow: [0.02, 0.1, 0.03] }
  else if p.y > level(p) or bubbles(p) < 0 then { bend: 1, soak: [0, 0, 0], glow: [0, 0, 0] }
  else { bend: 1.33, soak: [1.1, 0.35, 3], glow: mix([0.006, 0.13, 0.012], [0.8, 0.8, 0.03], smooth(0.2, -1.2, p.y - 0.25 * p.x)) }
walls = p => min(min(abs(outer(p)), abs(cavity(p))), min(max(abs(p.y - level(p)) * 0.95, cavity(p)), abs(bubbles(p))))
all = p => min(walls(p), things(p).d)
key = normalize([-0.6, 0.9, 0.8])
lit = at => let m = at.m
  if m.mirror > 0.5 then m.color * (studio(reflect(at.dir, m.n)) * 0.45 + 0.16 + 0.55 * max(dot(m.n, key), 0) ^ 2) else m.color * (0.42 + 0.9 * max(dot(m.n, key), 0)) + m.glow
ticks = p => let y = (p.y + 0.55) / 0.055 let i = round(y) let long = if abs(fract(i / 5 + 0.5) - 0.5) < 0.05 then 0.13 else 0.07
  if p.x > size.x - 0.02 and p.y > -0.58 and p.y < 0.58 and abs(y - i) < 0.09 and abs(p.z - 0.05) < long then 1 else 0
# 1 on flat faces, less where the surface turns: glass gathers light along its cut edges
turning = p => let n = normalize(slope(outer, p)) let m = o => normalize(slope(outer, p + o)) let a = m([0.05, 0, 0]) let b = m([0, 0.05, 0]) let c = m([0, 0, 0.05]) clamp((length(a - n) + length(b - n) + length(c - n)) * 1.2)
shot = ray =>
  let h = trace(all, { ...ray, far: 14 }) let n = normalize(slope(all, h.at)) let on_thing = things(h.at).d < walls(h.at)
  let c = max(-dot(n, ray.dir), 0) let edge = 0.04 + 0.96 * (1 - c) ^ 5
  let shine = studio(reflect(ray.dir, n)) * edge + [0.85, 1, 0.9] * turning(h.at) * (0.06 + 0.5 * max(dot(n, normalize([-0.5, 0.75, 0.4])), 0) ^ 3)
  let through_ = through(9, walls, medium, things, lit, studio, 14)(ray)
  let color = if not h.hit then [0.045, 0.045, 0.045] else if on_thing then through_ else mix(through_ * (1 - edge) + shine, [0.95, 1, 0.9], ticks(h.at) * 0.8)
  { color, depth: h.t, n: if h.hit then n else [0, 0, 0] }
lens = camera([2.0, 2.75, 5.8], [0.02, 0.1, 0], 3.7)
view = xy => let c = [width / 2, height / 2] lens(turn(-0.03, xy - c) + c)
picture = render(view, shot) |> (p => store(p, { smooth: 6 })) |> bloom(0.15, 1.2) |> film(0.95)
