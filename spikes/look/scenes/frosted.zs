# A toy grenade in frosted plastic, floating in the dark. Light sinks into the plastic and comes out coloured.
# Built standing up, y along its axis, body radius 1. `leaning` tips the whole thing over.

# ---- shapes
barrel = lathe(polygon([[0, 0], [0.72, 0], [1.0, 0.22], [1.06, 0.8], [1.0, 0.86], [1.0, 1.95], [0, 1.95]], 0.03))
band = lathe(polygon([[0, 1.99], [0.97, 1.99], [0.97, 2.05], [0, 2.05]], 0.02))
shoulder = lathe(polygon([[0, 2.09], [1.0, 2.09], [1.02, 2.5], [0.62, 3.0], [0.5, 3.08], [0, 3.08]], 0.03))
valve_at = [0.56, 2.78, 0.68]
to_valve = p => let q = p - valve_at let a = turn(0.42, [q.x, q.z]) let b = turn(0.12, [q.y, a.y]) [a.x, b.x, b.y]
valve = p => let q = to_valve(p) let r = length(q.xy) max(max(r - 0.3, abs(q.z - 0.05) - 0.3), -max(r - 0.21, 0.27 - q.z)) - 0.02
crystal = p => let q = to_valve(p) let r = length(q.xy) length([max(r - 0.17, 0), q.z - 0.24]) - 0.03 - 0.06 * noise2(q.xy * 22)
upper = shoulder |> blend(0.06, valve)
thread = p => (length([length(p.xz) - 0.33, (fract(p.y * 5.2) - 0.5) / 5.2]) - 0.085)
neck = p => max(soft_min(0.05)(max(length(p.xz) - 0.32, abs(p.y - 3.4) - 0.42), max(thread(p), abs(p.y - 3.42) - 0.38)), abs(p.y - 3.4) - 0.45) * 0.8
plug = rod(0.3, 0.1) |> move([0, 3.72, 0])
strap_line = path([[0.75, 4.05], [-0.42, 4.05], [-0.62, 3.75], [-0.68, 3.1], [-1.2, 2.35], [-1.27, 0.75]], 0.05)
strap = p => strap_flat(facing_us(p))
facing_us = p => let q = turn(0.5, p.xz) [q.x, p.y, q.y]
strap_flat = p => let flat = max(strap_line(p.xy), abs(p.z) - 0.36) + 0.0
  max(flat, -max(abs(p.z) - 0.21, max(abs(p.y - 1.52) - 0.62, p.x + 0.95))) - 0.025
box_at = [0.8, 3.75, 0.45]
case = block([0.4, 0.38, 0.4], 0.05) |> move(box_at)
box_core = block([0.25, 0.24, 0.3], 0.05) |> move(box_at)
studs = p => let q = p - box_at length([abs(q.x) - 0.3, abs(q.y) - 0.28, q.z - 0.44]) - 0.07
veil = p => min(soft_min(0.05)(strap(p), case(p)), studs(p))
pull = p => let q = p - [-0.92, 3.02, 0.75] let a = turn(0.5, q.xz) let b = [a.x, q.y, a.y]
  let gap = max(abs(b.y - 0.62 + 0.15 * b.x) - 0.045, -b.x)
  max(max(abs(length(b.xy) - 0.66) - 0.028, abs(b.z) - 0.08), -max(abs(length(b.xy) - 0.66 - 0.05 * b.x) - 0.012, max(b.y - 0.3, -b.x - 0.7))) - 0.018
hub = rod(0.15, 0.22) |> nod(pi / 2) |> move([-0.5, 3.4, 0.45])
# small oval rings that lie on the skin, at an angle round the body and a height
skin = p => min(barrel(p), shoulder(p))
oval_at = (angle, high) => raised(p => let q = turn(angle, p.xz) let y = p.y - high
  max(abs(length([q.x, y - clamp(y, -0.075, 0.075)]) - 0.06) - 0.026, -q.y), skin, 0.035)
ovals_white = p => min(oval_at(-0.12, 2.72)(p), oval_at(0.5, 0.5)(p))
ovals_pink = oval_at(-0.32, 1.35)
ovals_red = oval_at(0.42, 2.3)
ovals_green = oval_at(-0.4, 0.42)

# ---- colours of the plastic
plastic = (color, soak) => at => { color, soak, glow: [0, 0, 0] }
body_look = at => let y = at.p.y
  { color: mix(mix([0.06, 0.5, 0.5], [0.3, 0.62, 0.64], smooth(0.1, 0.95, y)), [0.42, 0.54, 0.64], smooth(0.9, 1.9, y)), soak: 1.1, glow: [0.004, 0.035, 0.032] * smooth(1, 0, y) }
solids = barrel |> paint(body_look)
  |> join(band |> paint(plastic([0.28, 0.24, 0.5], 2)))
  |> join(upper |> paint(at => { color: mix([0.06, 0.3, 0.62], [0.12, 0.45, 0.72], smooth(2.5, 3.0, at.p.y)), soak: 1.6, glow: [0, 0.01, 0.03] }))
  |> join(crystal |> paint(at => { color: mix([0.2, 0.5, 0.75], [0.8, 0.9, 0.95], smooth(0.4, 0.75, noise2(to_valve(at.p).xy * 22))), soak: 1, glow: [0, 0, 0] }))
  |> join(neck |> paint(plastic([0.45, 0.4, 0.78], 1.2)))
  |> join(plug |> paint(plastic([0.08, 0.05, 0.7], 2)))
  |> join(box_core |> paint(at => { color: [0.95, 0.2, 0.16], soak: 1, glow: [0.3, 0.015, 0.01] }))
  |> join(hub |> paint(plastic([0.9, 0.55, 0.65], 0.8)))
  |> join(pull |> paint(plastic([0.95, 0.97, 1], 0.5)))
  |> join(ovals_white |> paint(plastic([0.75, 0.85, 0.9], 0.5)))
  |> join(ovals_pink |> paint(plastic([0.72, 0.5, 0.8], 0.6)))
  |> join(ovals_red |> paint(plastic([0.5, 0.05, 0.2], 0.8)))
  |> join(ovals_green |> paint(plastic([0.05, 0.7, 0.4], 0.8)))

# ---- light: a big soft lamp from the upper left, a weak rosy one behind on the right
key = normalize([-0.75, 0.6, 0.55])
back = normalize([0.8, 0.35, -0.35])
everything = p => min(solids(p).d, veil(p))
frosty = (m, p, n, dir) =>
  let inside = p - n * 0.05
  let front = seep(everything, inside, key, 1.8, m.soak)
  let rosy = seep(everything, inside, back, 1.8, m.soak * 1.3)
  let wrap = clamp((dot(n, key) + 0.7) / 1.7)
  let edge = (1 - max(-dot(n, dir), 0)) ^ 3
  let sheen = max(dot(n, normalize(key - dir)), 0) ^ 12
  m.color * ([1, 1, 1.02] * (0.05 + 0.2 * wrap * (0.25 + 0.75 * front) + 0.34 * front) + [0.7, 0.75, 1] * rosy * 0.14) + m.glow + [0.8, 0.9, 1] * (0.03 * edge + 0.05 * sheen * (0.3 + 0.7 * front))
leaning = 0.42
tipped = ray => let c = turn(leaning, ray.from.xy) let d = turn(leaning, ray.dir.xy) { from: [c.x, c.y, ray.from.z], dir: [d.x, d.y, ray.dir.z] }
night = d => [0.0035, 0.004, 0.011]
shot = lens_ray => let ray = tipped(lens_ray)
  let a = trace(p => solids(p).d, { ...ray, far: 40 }) let b = trace(veil, { ...ray, far: 40 })
  let an = normalize(slope(p => solids(p).d, a.at)) let bn = normalize(slope(veil, b.at))
  let solid = if a.hit then frosty(solids(a.at).look({ p: a.at, n: an }), a.at, an, ray.dir) else night(ray.dir)
  # the clip and the case are clear enough to show what is behind them, less so near their edges
  let cover = 0.5 + 0.45 * (1 - max(-dot(bn, ray.dir), 0)) ^ 2
  let in_front = b.hit and b.t < a.t
  let color = if in_front then mix(solid, frosty({ color: mix([1.15, 1.12, 1.15], [0.9, 0.36, 0.34], smooth(0.75, 0.35, length(b.at - box_at))), soak: 0.5, glow: [0, 0, 0] }, b.at, bn, ray.dir), cover) else solid
  { color, depth: min(a.t, b.t), n: if in_front then bn else an }
view = camera([0.7, 4.0, 11], [0.7, 1.93, 0], 3.95)
picture = render(view, shot) |> (p => store(p, { smooth: 6 })) |> bloom(0.25, 0.7) |> film(1.15)
