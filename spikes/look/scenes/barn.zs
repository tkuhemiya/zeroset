# A barn at night, a flying saucer and some worried geese. All real 3D, y goes up, one unit is about a metre.

# ---- helpers
# 1 on a thin line every `every`, 0 between the lines
edge_of = (x, every, width) => smooth(0.5 - width, 0.5, abs(fract(x / every) - 0.5))

# ---- the saucer, its light and the moon
saucer_at = [10.8, 18.6, -6.0]
tip = saucer_at + [0, -0.6, 0]
wide = 0.55
beam_color = [0.18, 1.0, 0.12]
moon = normalize([-0.55, 0.6, -0.6])
moon_color = [0.3, 0.45, 1.0]
barn_turn = 0.5
barn_at = [-9.5, 0, -1]

# ---- looks: each takes { p, n } (a point and the surface direction) and gives a material
wall_look = at =>
  let p = at.p
  let groove = edge_of(p.y, 0.42, 0.06)
  let grain = noise2([p.x * 5 + p.z * 2, p.y * 24])
  let base = mix([0.07, 0.14, 0.32], [0.03, 0.07, 0.2], clamp(grain * 1.4))
  { color: base * (1 - 0.55 * groove), rough: 0.9, mirror: 0, glow: [0, 0, 0], n: normalize(at.n + [0, groove * 0.4, 0]) }
roof_look = at =>
  let p = at.p
  let plank = edge_of(p.x * 0.6 + p.y * 0.9, 0.35, 0.07)
  let base = mix([0.04, 0.08, 0.22], [0.05, 0.1, 0.28], noise2([p.x * 3, p.y * 3 + p.z]))
  { color: base * (1 - 0.5 * plank), rough: 0.9, mirror: 0, glow: [0, 0, 0], n: at.n }
trim_look = matte([0.4, 0.8, 0.95]) |> glowing(at => [0.06, 0.12, 0.16])
pane_look = matte([0.1, 0.08, 0.05]) |> glowing(at => [1.0, 0.75, 0.35] * 2.2)
ground_look = at =>
  let p = at.p
  let g = layers(3, noise2)(p.xz * 2.2)
  let blades = noise2([p.x * 30, p.z * 30])
  let path_side = smooth(0.9, 0.4, to_line(p.xz, [2, 4.6], [6, 14]))
  let base = mix(mix([0.015, 0.04, 0.025], [0.06, 0.1, 0.05], g), [0.16, 0.14, 0.2], path_side * 0.6)
  let blades2 = noise2([p.x * 80, p.z * 80])
  let hill = [0.1, 0.12, 0.3]
  { color: if at.p.y > 2.5 then hill else base * (0.75 + 0.25 * blades + 0.15 * blades2), rough: 1, mirror: 0, glow: [0, 0, 0], n: at.n }
hill_look = matte([0.1, 0.12, 0.3])
metal_look = at => matte(if at.p.y > saucer_at.y + 0.35 then [0.2, 0.5, 0.95] else [0.3, 0.7, 0.5])(at)
dome_look = matte([0.15, 0.4, 0.85])
light_look = matte([0.5, 1.0, 0.7]) |> glowing(at => [0.5, 1.0, 0.8] * 0.8)
underside_look = matte([0.05, 0.3, 0.1]) |> glowing(at => [0.2, 0.9, 0.25] * 0.9)
goose_white = matte([0.95, 0.96, 0.92]) |> glowing(at => [0.25, 0.3, 0.25])
beak_look = matte([0.95, 0.45, 0.15]) |> glowing(at => [0.5, 0.2, 0.05])
goose_eye = matte([0.02, 0.02, 0.03])
bush_look = at => matte(mix([0.05, 0.16, 0.07], [0.12, 0.25, 0.1], layers(3, noise2)(at.p.xz * 3)))(at)

# ---- the barn, built along z with its front (the gable) at z = barn_half
# Parts are grouped by look: each look is painted once, because every paint adds a whole formula to the world and the JIT
# runs out of room for too many of them.
wall_profile = polygon([[-4, -0.4], [4, -0.4], [4, 3.1], [2.7, 5.5], [0, 6.9], [-2.7, 5.5], [-4, 3.1]])
roof_line = path([[-4.8, 3.2], [-2.9, 5.8], [0, 7.3], [2.9, 5.8], [4.8, 3.2]], 0.16)
barn_half = 8
zf = barn_half
door_hole = p => block([0.78, 1.45, 0.6])(p - [0, 0, zf])
front_hole = p => block([0.3, 0.45, 0.6])(p - [0, 0, zf])
side_hole = p => block([0.6, 0.45, 0.3])(p)
walls_solid = extrude(wall_profile, barn_half)
  |> cut(door_hole |> move([-2.3, 1.45, 0]))
  |> cut(door_hole |> move([2.3, 1.45, 0]))
  |> cut(front_hole |> move([0, 1.9, 0]))
  |> cut(front_hole |> move([0, 4.2, 0]))
  |> cut(front_hole |> move([-2.0, 3.3, 0]))
  |> cut(side_hole |> move([-4, 2.0, -6.6]))
  |> cut(side_hole |> move([-4, 2.0, 6.6]))
roof_solid = extrude(roof_line, barn_half + 0.3, 0.04)
leanto_walls = extrude(polygon([[-3.8, -0.4], [-6.6, -0.4], [-6.6, 1.9], [-3.8, 3.1]]), 5.5)
leanto_roof = extrude(path([[-6.9, 2.0], [-3.8, 3.35]], 0.14), 5.8, 0.04)
tower_body = lathe(polygon([[0, 5.2], [0.5, 5.2], [0.5, 8.6], [0, 8.6]])) |> move([-1.6, 0, 0])
tower_spire = lathe(polygon([[0, 8.5], [0.62, 8.5], [0, 10.4]])) |> move([-1.6, 0, 0])

# door parts: a leaf set back in each hole, braces on the leaf, and a frame on the face
door_leaf_l = p => block([0.72, 1.2, 0.06])(p - [-2.3, 1.3, zf - 0.3])
door_leaf_r = p => block([0.72, 1.2, 0.06])(p - [2.3, 1.3, zf - 0.3])
door_frame_l = p => max(block([0.98, 1.4, 0.08])(p - [-2.3, 1.45, zf]), -block([0.78, 1.25, 0.3])(p - [-2.3, 1.45, zf]))
door_frame_r = p => max(block([0.98, 1.4, 0.08])(p - [2.3, 1.45, zf]), -block([0.78, 1.25, 0.3])(p - [2.3, 1.45, zf]))

# window parts: a glowing pane set back, and a frame on the face
pane_a = p => block([0.26, 0.41, 0.02])(p - [0, 1.9, zf - 0.4])
pane_b = p => block([0.26, 0.41, 0.02])(p - [0, 4.2, zf - 0.4])
pane_c = p => block([0.26, 0.41, 0.02])(p - [-2.0, 3.3, zf - 0.4])
pane_side_a = p => block([0.02, 0.41, 0.26])(p - [-3.7, 2, -6.6])
pane_side_b = p => block([0.02, 0.41, 0.26])(p - [-3.7, 2, 6.6])
frame_a = p => max(block([0.4, 0.55, 0.08])(p - [0, 1.9, zf]), -block([0.3, 0.45, 0.2])(p - [0, 1.9, zf]))
frame_b = p => max(block([0.4, 0.55, 0.08])(p - [0, 4.2, zf]), -block([0.3, 0.45, 0.2])(p - [0, 4.2, zf]))
frame_c = p => max(block([0.4, 0.55, 0.08])(p - [-2.0, 3.3, zf]), -block([0.3, 0.45, 0.2])(p - [-2.0, 3.3, zf]))
frame_side_a = p => max(block([0.08, 0.55, 0.4])(p - [-4, 2, -6.6]), -block([0.2, 0.45, 0.3])(p - [-4, 2, -6.6]))
frame_side_b = p => max(block([0.08, 0.55, 0.4])(p - [-4, 2, 6.6]), -block([0.2, 0.45, 0.3])(p - [-4, 2, 6.6]))

wall_group = any([walls_solid, leanto_walls, tower_body]) |> paint(wall_look)
roof_group = any([roof_solid, leanto_roof, tower_spire]) |> paint(roof_look)
trim_group = any([door_frame_l, door_frame_r, frame_a, frame_b, frame_c, frame_side_a, frame_side_b]) |> paint(trim_look)
# the X braces are painted on each leaf: a light line where the leaf's diagonals run
door_look = at =>
  # the look gets world points, so turn the point back into the barn's own frame (undo move, spin and scale)
  let q = at.p - barn_at let r = turn(barn_turn, q.xz)
  let lx = r.x / 1.3 let ly = q.y / 1.3
  let u = lx - (if lx < 0 then -2.3 else 2.3)
  let v = ly - 1.3
  let x_lines = smooth(0.07, 0.03, abs(v / 1.7 - u)) + smooth(0.07, 0.03, abs(v / 1.7 + u))
  matte(mix([0.12, 0.25, 0.5], [0.75, 1.0, 1.0], clamp(x_lines) * (if abs(u) < 0.6 and abs(v) < 1.1 then 1 else 0)))(at)
door_group = any([door_leaf_l, door_leaf_r]) |> paint(door_look)
pane_group = any([pane_a, pane_b, pane_c, pane_side_a, pane_side_b]) |> paint(pane_look)

barn_local = wall_group |> join(roof_group) |> join(trim_group) |> join(door_group) |> join(pane_group)
barn = barn_local |> scaled(1.3) |> spin(barn_turn) |> move(barn_at)

# ---- the saucer: a metal disc with a dome, a ring of lights and a green opening underneath
disc = lathe(polygon([[0, -0.2], [1.6, -0.26], [2.9, -0.14], [3.1, 0], [2.9, 0.12], [1.6, 0.22], [0, 0.26]], 0.04))
rim_ring = ring(3.0, 0.1)
dome = lathe(polygon([[0, 0.05],[1.500, 0.150], [1.471, 0.335], [1.386, 0.514], [1.247, 0.678], [1.061, 0.822], [0.833, 0.940], [0.574, 1.028], [0.293, 1.082], [0.000, 1.100]], 0.02))
lights = p => fold(12, 99, (d, i) => min(d, ball(0.12)(p - [2.9 * cos(i * 0.5236), -0.1, 2.9 * sin(i * 0.5236)])))
underside = lathe(polygon([[0, -0.3], [1.9, -0.3], [1.9, -0.24], [0, -0.24]], 0.03))
saucer_model = (any([disc |> blend(0.1, rim_ring), dome]) |> paint(metal_look))
  |> join(lights |> paint(light_look))
  |> join(underside |> paint(underside_look))
saucer = saucer_model |> scaled(1.8) |> nod(0.25) |> tilt(0.1) |> move(saucer_at)

# ---- the ground: uneven grass, a path to the barn, a fence, bushes and far hills
ground_h = q => 0.22 * sin(q.x * 0.4 + 0.5) * sin(q.y * 0.35) + 0.1 * sin(q.x * 0.9 - q.y * 0.6)
ground = p => p.y - ground_h(p.xz)
far_h = p => -20 + 26 * smooth(-25, -45, p.z) * (0.7 + 0.3 * sin(p.x * 0.08 + 1))
hills = p => p.y - far_h(p)

# posts along the fence, one per cell of a row 0.42 apart: only one post is worked out per point, where a fold works out all of them
fence_posts = p =>
  let t = (p.xz - [7.2, 4]) / 0.42
  let cell = round(t)
  let r = (t - cell) * 0.42
  let post = block([0.04, 0.45, 0.04])([r.x, p.y - 0.45, r.y])
  min(post, min(0.23 - abs(r.x), 0.23 - abs(r.y)))
fence_rails = p => min(block([5.3, 0.04, 0.02])(p - [7.2, 0.3, 4]), block([5.3, 0.04, 0.02])(p - [7.2, 0.7, 4]))
fence = within_d(block([5.6, 0.6, 0.2]) |> move([7.2, 0.5, 4]), 0.3)(p => min(fence_posts(p), fence_rails(p)))

bush = p => ball(0.7)(p)
bushes = any([
  ball(0.7) |> move([-7.5, 0.1, 1]),
  ball(0.6) |> move([-6.5, 0.0, 6]),
  ball(0.8) |> move([3.8, 0.1, 9.0]),
  ball(0.5) |> move([12.5, 0.2, 4.5])])

# ---- geese: a plump body, a curved neck, a head, a raised tail and small wings. Head points along +x
goose_body = egg([0.5, 0.36, 0.34])
goose_neck = path([[0.3, 0.2, 0], [0.5, 0.5, 0], [0.52, 0.8, 0], [0.42, 1.0, 0]], 0.13)
goose_head = ball(0.2) |> move([0.44, 1.08, 0])
goose_tail = path([[-0.38, 0.1, 0], [-0.6, 0.42, 0], [-0.72, 0.62, 0]], 0.13)
goose_wing = egg([0.38, 0.08, 0.22]) |> move([-0.05, 0.3, 0.27])
goose_wings = p => min(goose_wing(p), goose_wing([p.x, p.y, -p.z]))
goose_shape = goose_body |> blend(0.18, goose_neck) |> blend(0.12, goose_head) |> blend(0.2, goose_tail) |> blend(0.1, goose_wings)
goose_beak = line([0.6, 1.1, 0], [0.92, 1.02, 0], 0.06)
goose_eyes = p => min(ball(0.045)(p - [0.56, 1.13, 0.1]), ball(0.045)(p - [0.56, 1.13, -0.1]))
# one goose: turned, leaned, scaled and put at `pos`. `part` is any of its shapes
goose_at = (part, pos, turn_y, lean, size) => part |> tilt(lean) |> spin(turn_y) |> grown(size) |> move(pos)
geese_white = any([
  goose_at(goose_shape, [9.4, 10.5, -6.5], 0.4, -0.5, 2.2),
  goose_at(goose_shape, [11.0, 7.0, -4.5], -0.6, 0.7, 2.0),
  goose_at(goose_shape, [7.0, 4.0, -8.0], 1.2, 0.3, 1.8),
  goose_at(goose_shape, [6.3, 0.45, 5.2], 2.6, 0, 0.9)]) |> paint(goose_white)
geese_beaks = any([
  goose_at(goose_beak, [9.4, 10.5, -6.5], 0.4, -0.5, 2.2),
  goose_at(goose_beak, [11.0, 7.0, -4.5], -0.6, 0.7, 2.0),
  goose_at(goose_beak, [7.0, 4.0, -8.0], 1.2, 0.3, 1.8),
  goose_at(goose_beak, [6.3, 0.45, 5.2], 2.6, 0, 0.9)]) |> paint(beak_look)
geese_eyes = any([
  goose_at(goose_eyes, [9.4, 10.5, -6.5], 0.4, -0.5, 2.2),
  goose_at(goose_eyes, [11.0, 7.0, -4.5], -0.6, 0.7, 2.0),
  goose_at(goose_eyes, [7.0, 4.0, -8.0], 1.2, 0.3, 1.8),
  goose_at(goose_eyes, [6.3, 0.45, 5.2], 2.6, 0, 0.9)]) |> paint(goose_eye)

# ---- the whole world, and the light in it
# each big group is only worked out near its box: far away the box's distance is enough
near_barn = within(block([16, 9, 16]) |> move([-9.5, 5, -1]), 0.3)(barn)
near_saucer = within(block([7, 4, 7]) |> move(saucer_at), 0.3)(saucer)
near_geese = within(block([7, 7, 9]) |> move([7.5, 5, -2]), 0.3)(geese_white |> join(geese_beaks) |> join(geese_eyes))
# the ground, the far hills and the bushes share one look; the fence shares the trim look
ground_all = any([ground, hills, bushes]) |> paint(ground_look)
solid = ground_all |> join(fence |> paint(trim_look)) |> join(near_barn) |> join(near_saucer) |> join(near_geese)
# glowing dust in and around the beam: light in the air, not solid
dust = specks(200, i =>
  let r = k => hash2([i, k])
  let y = 1 + 11 * r(1) let away = sqrt(r(2)) * (tip.y - y) * wide * 1.15 let angle = r(3) * 2 * pi
  { at: [tip.x + away * cos(angle), y + 0.3 * sin(time + i), tip.z + away * sin(angle)], r: 0.05 + 0.07 * r(4) })
world = solid
in_beam = p => let down = tip.y - p.y smooth(1, 0.85, length((p - tip).xz) / max(down * wide, 0.01))
reaches = (p, face, dir, far) => trace(solid, { from: p + face * 0.02, dir, far, soft: 0.05 }).near
lit = at =>
  let to = tip - at.p let away = length(to) let dir = to / away
  let inside = in_beam(at.p)
  let green = if inside > 0 and at.p.y < tip.y - 0.3 then inside * max(dot(at.n, dir), 0) * reaches(at.p, at.face, dir, away - 0.6) else 0
  let blue = if dot(at.face, moon) > 0 then max(dot(at.n, moon), 0) * reaches(at.p, at.face, moon, 40) else 0
  let open = trace(solid, { from: at.p + at.face * 0.02, dir: at.face, far: 1.5, soft: 0.9 }).near
  let sky_light = [0.12, 0.18, 0.42] * (0.5 + 0.6 * open) * (0.6 + 0.4 * at.n.y)
  let rim = if at.m.mirror > 0.3 or at.m.rough < 0.95 then (1 - max(-dot(at.n, at.dir), 0)) ^ 2 * [0.4, 0.8, 1.0] * 0.6 else [0, 0, 0]
  { color: at.m.color * (beam_color * 2.4 * green + moon_color * 1.4 * blue + sky_light) + at.m.glow + rim, depth: at.t, n: at.n }
night_sky = d =>
  let deep = mix([0.02, 0.05, 0.16], [0.006, 0.012, 0.05], smooth(0, 0.8, d.y))
  let band = smooth(0.3, 0.0, d.y)
  # stars: one per cell of the sky, placed at a random spot in the cell. Small ones are white dots, big ones yellow with spikes
  let small = d => let q = d * 70 let c = floor(q) let f = q - c let h = hash3(c)
    let at = [hash3(c + 1.7), hash3(c + 3.1), hash3(c + 5.9)] * 0.6 + 0.2
    if h > 0.975 then smooth(0.22, 0.0, length(f - at)) * (0.5 + 0.5 * hash3(c + 9.2)) else 0
  let bright = d => let q = d * 13 let c = floor(q) let f = q - c let h = hash3(c + 4.3)
    let at = [hash3(c + 1.1), hash3(c + 2.7), hash3(c + 8.3)] * 0.4 + 0.3
    let dx = abs(f.x - at.x) let dy = abs(f.y - at.y)
    let spikes = max(smooth(0.06, 0.0, dx) * smooth(0.22, 0.0, dy), smooth(0.06, 0.0, dy) * smooth(0.22, 0.0, dx))
    if h > 0.84 then smooth(0.2, 0.0, length(f - at)) + 0.7 * spikes else 0
  # clouds low on the sky, with warm edges
  let c = layers(4, noise2)(d.xz / (d.y + 0.1) * 1.2 + 3)
  let cloud = smooth(0.66, 0.8, c) * smooth(0.0, 0.03, d.y) * (1 - smooth(0.14, 0.3, d.y))
  let warm = (smooth(0.64, 0.7, c) - smooth(0.7, 0.78, c)) * smooth(0.0, 0.03, d.y) * (1 - smooth(0.14, 0.3, d.y))
  let sky = mix(deep, [0.07, 0.05, 0.16], band * 0.7)
  (mix(sky, [0.16, 0.18, 0.4], cloud) + [1.0, 0.6, 0.4] * warm * 0.8) * (0.85 + 0.3 * layers(3, noise2)(d.xz * 4 + d.y * 3)) + [0.9, 0.95, 1] * small(d) * 1.2 + [1, 0.74, 0.12] * bright(d) * 1.6
beam_air = shaft(tip, wide, 0, p => let down = tip.y - p.y
  if p.y > tip.y - 0.5 then 0 else in_beam(p) * (0.2 + 1.6 * layers(2, noise2)([p.x * 0.7 + p.z * 0.5, p.y * 0.8])) * clamp(1.6 - down / 12, 0.6, 1.6) * 1.2 / max(down, 0.5))
shot = ray => let r = see(world, 150, lit, night_sky)(ray); haze({ ...r, color: r.color + beam_color * beam_air(ray, r.depth) + [0.7, 1, 0.75] * dust(ray, r.depth) })
haze = (r) => { ...r, color: if r.sky > 0.5 then r.color else mix([0.1, 0.1, 0.26], r.color, decay(-r.depth * 0.006)) }

# ---- pictures
view = camera([-2, 7, 34], [1.5, 10.4, -2], 2.1)
finish = p => store(p, { smooth: 6 }) |> bloom(0.3, 1) |> film(1.12)
picture = render(view, shot) |> finish
from_left = render(camera([-22, 6, 14], [0, 6, -2], 1.6), shot) |> finish
from_above = render(camera([14, 26, 22], [2, 6, -3], 1.6), shot) |> finish
