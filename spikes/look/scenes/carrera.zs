# A low blue sports car in a photo studio. Its panels are a few curves: x runs forward, y up, z sideways.

# ---- body
front_wheel = 1.22
rear_wheel = -1.2
spine = curve([[-2.1, 0.62], [-1.75, 0.7], [-0.9, 0.66], [0.6, 0.62], [1.3, 0.57], [1.8, 0.49], [2.14, 0.38]], 0.25)
belly = curve([[-2.1, 0.42], [-1.7, 0.2], [-1, 0.13], [1.5, 0.13], [2.1, 0.22]], 0.15)
plan = curve([[-2.12, 0.62], [-1.8, 0.8], [-1.2, 0.9], [-0.2, 0.83], [0.4, 0.83], [1.2, 0.89], [1.75, 0.8], [2.14, 0.5]], 0.2)
fenders = (x, z) => 0.29 * bump(x - 1.15, 1.05) * bump(z - 0.66, 0.42) + 0.2 * bump(x + 1.2, 1.0) * bump(z - 0.62, 0.42)
lower = hull(-2.05, 2.1, (x, z) => spine(x) + fenders(x, z) - 0.12 * z * z, (x, z) => belly(x) + 0.05 * z * z,
  (x, y) => plan(x) - 0.5 * max(y - 0.42, 0)^2 - 0.35 * max(0.4 - y, 0)^2, 0.13)
roof = curve([[-1.9, 0.6], [-1.3, 0.78], [-0.75, 0.98], [-0.25, 1.06], [0.15, 1.02], [0.85, 0.6]], 0.22)
cabin = hull(-1.9, 1.0, (x, z) => roof(x) - 0.22 * z * z, (x, z) => 0.4, (x, y) => curve([[-1.9, 0.3], [-0.9, 0.6], [0.1, 0.68], [0.9, 0.5]], 0.3)(x) - 0.42 * (y - 0.6), 0.12)
arch = p => min(length([p.x - front_wheel, p.y - 0.34]), length([p.x - rear_wheel, p.y - 0.35])) - 0.385
arches = p => max(arch(p), 0.5 - abs(p.z))
mouth = block([0.12, 0.035, 0.36], 0.02) |> move([2.12, 0.33, 0])
scoop = egg([0.26, 0.1, 0.09]) |> tilt(0.35) |> move([-0.82, 0.72, 0.66]) |> (s => p => s([p.x, p.y, abs(p.z)]))
body = p => max(soft_max(0.03)(soft_min(0.12)(lower(p), cabin(p)), -scoop(p)), -min(arches(p), mouth(p)))

# ---- what is painted where
side_glass = polygon([[-0.42, 0.7], [0.42, 0.68], [0.12, 0.92], [-0.3, 0.95]], 0.02)
lamp = p => length([(p.x - 1.52) / 1.9, (abs(p.z) - 0.6)]) - 0.13
# the name along the door, one pen stroke after another, slanted
stroke1 = path([[0.282, 0.17], [0.259, 0.204], [0.214, 0.217], [0.155, 0.209], [0.092, 0.18], [0.036, 0.13], [-0.005, 0.06], [-0.008, 0.018], [0.014, -0.007], [0.057, -0.017], [0.114, -0.013], [0.18, 0.007], [0.25, 0.04]], 0.014)
stroke2 = path([[0.393, 0.09], [0.346, 0.101], [0.302, 0.084], [0.271, 0.049], [0.263, 0.01], [0.287, 0.002], [0.324, 0.018], [0.364, 0.052], [0.4, 0.1], [0.365, 0.02], [0.38, 0], [0.438, 0.03], [0.427, 0.03], [0.495, 0.1], [0.494, 0.075], [0.54, 0.08], [0.517, 0.03], [0.52, 0.0], [0.577, 0.03], [0.568, 0.03], [0.635, 0.1], [0.634, 0.075], [0.68, 0.08], [0.657, 0.03], [0.66, 0.0], [0.718, 0.03]], 0.014)
stroke3 = path([[0.708, 0.03], [0.76, 0.045], [0.792, 0.069], [0.801, 0.09], [0.785, 0.1], [0.755, 0.087], [0.739, 0.058], [0.746, 0.029], [0.78, 0.014], [0.848, 0.03], [0.838, 0.03], [0.905, 0.1], [0.904, 0.075], [0.95, 0.08], [0.927, 0.03], [0.93, 0.0], [0.988, 0.03], [1.123, 0.09], [1.076, 0.101], [1.032, 0.084], [1.001, 0.049], [0.993, 0.01], [1.018, 0.002], [1.054, 0.018], [1.094, 0.052], [1.13, 0.1], [1.095, 0.02], [1.11, 0], [1.168, 0.03]], 0.014)
script = q => min(stroke1(q), min(stroke2(q), stroke3(q)))
seam = p => min(max(abs(p.x - 0.52 + 0.1 * (p.y - 0.5)), p.y - 0.72), min(max(abs(p.x + 0.45), p.y - 0.98), max(abs(abs(p.z) - 0.42 - 0.05 * p.x), 0.75 - p.x)))
coat = [0.06, 0.2, 0.36]
shell_look = at => let p = at.p let side_on = abs(at.n.z) > 0.35
  let glass = (side_on and side_glass(p.xy) < 0 and p.y > 0.66) or (p.x > 0.05 and p.x < 0.9 and p.y > roof(p.x) - 0.17 and p.y > 0.64 and at.n.y > 0.3 and abs(p.z) < 0.57 - 0.3 * (p.y - 0.6))
  let light = lamp(p) < 0 and at.n.y > 0.2 and p.x > 1.2
  let hole = arches(p) < 0.012 or mouth(p) < 0.015
  let line_ = smooth(0.009, 0.004, seam(p))
  let along = (if p.z > 0 then p.x + 0.52 else 0.6 - p.x) let text = if side_on and script([along, p.y - 0.25]) < 0 then 1 else 0
  { color: if glass then [0.012, 0.018, 0.018] else if hole then [0.01, 0.01, 0.01] else if light then [0.03, 0.03, 0.035] else mix(coat, [0.01, 0.015, 0.02], max(line_ * 0.8, text)), rough: if hole then 1 else 0, mirror: if hole then 0 else if glass or light then 0.9 else 0.6, glow: [0, 0, 0], n: at.n }

# ---- wheels
wheel = p => let q = [p.x, p.y, p.z] let r = length(q.xy)
  let tyre = extrude(a => length(a) - 0.34, 0.13, 0.045)(q)
  max(tyre, -max(r - 0.25, 0.04 - q.z))
spokes = p => let r = length(p.xy) let a = p.xy / max(r, 0.01)
  # five spokes: fold the angle five times over by turning
  let one = k => let q = turn(k * 1.2566, p.xy) block([0.115, 0.03, 0.02], 0.012)([q.x - 0.13, q.y, p.z - 0.07 + 0.12 * r])
  min(fold(5, 99, (d, k) => min(d, one(k))), length([max(r - 0.05, 0), p.z - 0.07]) - 0.02)
lip = p => length([length(p.xy) - 0.235, max(abs(p.z - 0.075) - 0.05, 0)]) - 0.016
at_wheels = shape => p => shape([if p.x > 0 then p.x - front_wheel else p.x - rear_wheel, p.y - 0.34, abs(p.z) - 0.74])
chrome = at => { color: [0.85, 0.87, 0.9], rough: 0, mirror: 2, glow: [0, 0, 0], n: at.n }
black = c => at => { color: [c, c, c], rough: 1, mirror: 0.12, glow: [0, 0, 0], n: at.n }
mirrors = p => let q = [p.x, p.y, abs(p.z)] min(egg([0.07, 0.05, 0.075])(q - [0.72, 0.86, 0.68]), line([0.72, 0.72, 0.66], [0.72, 0.86, 0.68], 0.012)(q))
car = body |> paint(shell_look) |> join(at_wheels(wheel) |> paint(black(0.012))) |> join(at_wheels(lip) |> paint(chrome)) |> join(at_wheels(spokes) |> paint(black(0.02)))
  |> join(mirrors |> paint(chrome))
floor_ = p => p.y
world = car |> join(floor_ |> paint(black(0.3)))

# ---- a studio: big soft lamps overhead and to the sides, dark towards one end
studio = d => [0.06, 0.066, 0.075] * (0.6 + 0.6 * smooth(-0.6, 0.8, d.y)) + [1, 1, 1.03] * (2.2 * softbox(d, [0.1, 1, 0.45], 0.9, 0.16, 0.12) + 1.3 * softbox(d, [-0.4, 0.35, 1], 1.1, 0.12, 0.12) + 0.9 * softbox(d, [1, 0.5, 0.35], 0.5, 0.3, 0.3))
backdrop = d => mix([0.3, 0.32, 0.36], [0.015, 0.015, 0.02], smooth(-0.8, 0.9, dot(normalize([d.x, 0, d.z]), normalize([-1, 0, 0.25])) * 0.75 + d.y * 1.5))
key = normalize([0.35, 1, 0.45])
lit = at => let m = at.m
  let open = trace(world, { from: at.p + at.face * 0.01, dir: normalize(at.face + [0, 0.35, 0]), far: 1.2, soft: 0.7 }).near
  let sun = trace(car, { from: at.p + at.face * 0.01, dir: key, far: 5, soft: 0.35 }).near
  let edge = 0.04 + 0.96 * (1 - max(-dot(at.n, at.dir), 0)) ^ 5
  let bounce = reflect(at.dir, at.n)
  let shiny = if m.mirror > 1.5 then m.color * (studio(bounce) + backdrop(bounce) * 0.5) else [1, 1, 1] * (studio(bounce) * (edge + 0.05 * m.mirror) * min(m.mirror * 2, 1))
  let dull = if m.mirror > 1.5 then 0 else 1
  { color: m.color * dull * (0.75 * max(dot(at.n, key), 0) * sun + (0.35 + 0.35 * at.n.y) * (0.25 + 0.75 * open)) * 1.25 + shiny * (0.35 + 0.65 * open) + m.glow, depth: at.t, n: at.n }
shot = ray => let r = see(world, 40, lit, backdrop)(ray) { ...r, color: mix(r.color, backdrop(ray.dir), smooth(6, 16, r.depth)) }
view = camera([5.2, 1.35, -4.6], [0.1, 0.5, 0], 4)
finish = v => render(v, shot) |> (p => store(p, { smooth: 6 })) |> bloom(0.15, 1.2) |> film(1.1)
picture = finish(view)
from_above = finish(camera([-0.9, 3.4, -6.2], [0, 0.45, 0], 3.7))
from_behind = finish(camera([-5.2, 1.4, 5.0], [0, 0.5, 0], 3.7))
shape_check = clay(body, sides([0, 0.6, 0], 2.2))
