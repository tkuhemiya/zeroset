# A barn at night, a flying saucer and some worried geese. All real 3D, y goes up, one unit is about a metre.

# ---- helpers
# 1 on a thin line every `every`, 0 between the lines
edge_of = (x, every, width) => smooth(0.5 - width, 0.5, abs(fract(x / every) - 0.5))

# ---- the saucer, its light and the moon
saucer_at = [5.5, 12.6, -6.0]
tip = saucer_at + [0, 3.6, 0]
# where the light comes out: the green opening under the saucer
opening = saucer_at + [0, -0.9, 0]
wide = 0.95
beam_color = [0.18, 1.0, 0.12]
moon = normalize([-0.55, 0.6, -0.6])
moon_color = [0.25, 0.42, 1.0]
barn_turn = 0.5
barn_at = [-8, 0, -3]

# ---- looks: each takes { p, n } (a point and the surface direction) and gives a material
wall_look = at =>
  let p = at.p
  let board = floor(p.y / 0.42)
  let groove = edge_of(p.y, 0.42, 0.06)
  let grain = noise2([p.x * 5 + p.z * 2, p.y * 24])
  # each board a little different in colour, and the stone base low down
  let base = mix([0.07, 0.14, 0.32], [0.03, 0.07, 0.2], clamp(grain * 1.4)) * (0.9 + 0.2 * hash3(board))
  let stone = mix([0.22, 0.26, 0.34], [0.14, 0.17, 0.24], noise2([p.x * 9, p.y * 9]))
  let mortar = max(edge_of(p.x, 0.5, 0.05), edge_of(p.y, 0.3, 0.05))
  let low = smooth(0.8, 0.6, p.y)
  { color: mix(base * (1 - 0.7 * groove), stone * (1 - 0.4 * mortar), low), rough: 0.9, mirror: 0, glow: [0, 0, 0], n: normalize(at.n + [0, groove * 0.4, 0]) }
roof_look = at =>
  let p = at.p
  # shingles in rows up the roof, every other row shifted half a shingle
  let s = p.x * 0.6 + p.y * 0.9
  let row = floor(s / 0.3)
  let shingle = edge_of(p.x + 0.5 * (row - 2 * floor(row / 2)) + 0.22 * (p.z - floor(p.z)), 0.44, 0.07) + edge_of(s, 0.3, 0.08)
  let base = mix([0.02, 0.04, 0.12], [0.03, 0.06, 0.16], noise2([p.x * 3, p.y * 3 + p.z])) * (0.85 + 0.3 * hash3(row))
  { color: base * (1 - 0.5 * clamp(shingle)), rough: 0.9, mirror: 0, glow: [0, 0, 0], n: at.n }
trim_look = matte([0.4, 0.8, 0.95]) |> glowing(at => [0.14, 0.3, 0.4])
# the glass has glazing bars: a light bar across the middle and a cross of them
pane_look = matte([0.1, 0.08, 0.05]) |> glowing(at => [1.0, 0.78, 0.4] * 2.7 * (1 - 0.8 * max(edge_of(at.p.x, 0.26, 0.04), edge_of(at.p.y, 0.41, 0.04))))
ground_look = at =>
  let p = at.p
  let g = layers(3, noise2)(p.xz * 2.2)
  let blades = noise2([p.x * 30, p.z * 30])
  # a worn path that curves from the barn's doors towards the camera
  let path_side = smooth(1.3, 0.5, min(to_line(p.xz, [-4.5, 11], [-2, 15]), to_line(p.xz, [-2, 15], [1, 22])))
  # grass is lighter near the camera and in patches, darker far away
  let near = smooth(-20, 10, p.z)
  let base = mix(mix([0.03, 0.08, 0.05], [0.08, 0.17, 0.08], g), [0.06, 0.13, 0.07], near * 0.5)
  let base2 = mix(base * (0.7 + 0.6 * smooth(0.3, 0.7, fract(p.z * 0.22 + 0.6 * noise2(p.xz * 0.25)))) * (1 - 0.35 * smooth(18, 30, p.z)), [0.42, 0.36, 0.27], path_side * 0.85)
  let blades2 = noise2([p.x * 80, p.z * 80])
  let hill = [0.1, 0.12, 0.3]
  { color: if at.p.y > 2.5 then hill else base2 * (0.6 + 0.6 * layers(2, noise2)(p.xz * 0.8)) * (0.75 + 0.25 * blades + 0.15 * blades2), rough: 1, mirror: 0, glow: [0, 0, 0], n: at.n }
hill_look = matte([0.1, 0.12, 0.3])
metal_look = at => matte(if at.p.y > saucer_at.y + 0.35 then [0.3, 0.6, 1.0] else [0.3, 0.7, 0.5])(at)
dome_look = matte([0.15, 0.4, 0.85])
light_look = matte([0.5, 1.0, 0.7]) |> glowing(at => [0.3, 1.0, 0.6] * 1.6)
underside_look = matte([0.05, 0.3, 0.1]) |> glowing(at => [0.2, 0.9, 0.25] * 0.9)
goose_white = matte([1.0, 1.0, 0.97]) |> glowing(at => [0.5, 0.5, 0.46])
beak_look = matte([0.95, 0.45, 0.15]) |> glowing(at => [0.5, 0.2, 0.05])
goose_eye = matte([0.02, 0.02, 0.03])
bush_look = at => matte(mix([0.06, 0.26, 0.13], [0.16, 0.4, 0.17], layers(3, noise2)(at.p.xz * 3)))(at)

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
  |> cut(front_hole |> move([0, 5.7, 0]))
roof_solid = extrude(roof_line, barn_half + 0.3, 0.04)
leanto_walls = extrude(polygon([[-3.8, -0.4], [-6.6, -0.4], [-6.6, 1.9], [-3.8, 3.1]]), 5.5)
leanto_roof = extrude(path([[-6.9, 2.0], [-3.8, 3.35]], 0.14), 5.8, 0.04)
tower_body = lathe(polygon([[0, 6.0], [0.55, 6.0], [0.55, 8.9], [0, 8.9]])) |> move([0, 0, -3])
tower_spire = lathe(polygon([[0, 8.8], [0.68, 8.8], [0, 11.2]])) |> move([0, 0, -3])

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

# a small square base under the tower, which sits on the ridge
tower_base = block([0.7, 0.5, 0.7]) |> move([0, 6.2, -3])
wall_group = any([walls_solid, leanto_walls, tower_body, tower_base]) |> paint(wall_look)
roof_group = any([roof_solid, leanto_roof, tower_spire]) |> paint(roof_look)
# thicker boards at the corners and along the eaves, and a frame round the hayloft door
loft_frame = p => max(block([0.56, 0.66, 0.08])(p - [0, 5.7, zf]), -block([0.42, 0.52, 0.2])(p - [0, 5.7, zf]))
corner_boards = any([block([0.18, 1.65, 0.18]) |> move([4, 1.6, 8]), block([0.18, 1.65, 0.18]) |> move([-4, 1.6, 8]), block([0.18, 1.65, 0.18]) |> move([4, 1.6, -8]), block([0.18, 1.65, 0.18]) |> move([-4, 1.6, -8])])
eaves_boards = any([block([0.22, 0.22, 8.3]) |> move([4.8, 3.2, 0]), block([0.22, 0.22, 8.3]) |> move([-4.8, 3.2, 0])])
trim_group = any([door_frame_l, door_frame_r, frame_a, frame_b, frame_c, frame_side_a, frame_side_b, loft_frame, corner_boards, eaves_boards]) |> paint(trim_look)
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
# a lantern glowing by the right-hand door
lantern = ball(0.16) |> move([3.3, 2.7, zf + 0.25])
pane_group = any([pane_a, pane_b, pane_c, pane_loft, pane_side_a, pane_side_b, lantern]) |> paint(pane_look)

barn_local = wall_group |> join(roof_group) |> join(trim_group) |> join(door_group) |> join(pane_group)
barn = barn_local |> scaled(1.3) |> spin(barn_turn) |> move(barn_at)

# ---- the saucer: a metal disc with a dome, a ring of lights and a green opening underneath
disc = lathe(polygon([[0, -0.2], [1.6, -0.26], [2.9, -0.14], [3.1, 0], [2.9, 0.12], [1.6, 0.22], [0, 0.26]], 0.04))
rim_ring = ring(3.0, 0.1)
dome = lathe(polygon([[0, 0.05],[1.500, 0.150], [1.471, 0.335], [1.386, 0.514], [1.247, 0.678], [1.061, 0.822], [0.833, 0.940], [0.574, 1.028], [0.293, 1.082], [0.000, 1.100]], 0.02))
lights = p => fold(12, 99, (d, i) => min(d, ball(0.14)(p - [2.9 * cos(i * 0.5236), 0.1, 2.9 * sin(i * 0.5236)])))
underside = lathe(polygon([[0, -0.3], [1.9, -0.3], [1.9, -0.24], [0, -0.24]], 0.03))
saucer_model = (any([disc |> blend(0.1, rim_ring), dome]) |> paint(metal_look))
  |> join(lights |> paint(light_look))
  |> join(underside |> paint(underside_look))
saucer = saucer_model |> scaled(1.8) |> nod(-0.4) |> tilt(0.1) |> move(saucer_at)

# ---- the ground: uneven grass, a path to the barn, a fence, bushes and far hills
ground_h = q => 0.22 * sin(q.x * 0.4 + 0.5) * sin(q.y * 0.35) + 0.1 * sin(q.x * 0.9 - q.y * 0.6)
ground = p => p.y - ground_h(p.xz)
far_h = p => -20 + 26 * smooth(-25, -45, p.z) * (0.7 + 0.3 * sin(p.x * 0.08 + 1))
hills = p => p.y - far_h(p)
# a paler range far behind the others, so the hills get paler with distance
far_hills = p => p.y + 4 - 34 * smooth(-90, -110, p.z) * (0.6 + 0.4 * sin(p.x * 0.07 + 1))
far_hill_look = at => matte(mix([0.3, 0.34, 0.6], [0.22, 0.26, 0.46], clamp(-at.p.z / 60 - 0.8)))(at)

# posts along the fence, one per cell of a row 0.42 apart: only one post is worked out per point, where a fold works out all of them
# pickets: each one a little taller or shorter than the next, and leaning a touch
fence_posts = p =>
  let t = (p.xz - [7.2, 4]) / 0.42
  let cell = round(t)
  let r = (t - cell) * 0.42
  let hh = 0.9 + 0.4 * hash2(cell)
  let lean = 0.1 * (hash2(cell + [5, 2]) - 0.5)
  let post = block([0.05, hh, 0.04])([r.x - lean * p.y, p.y - hh, r.y])
  # the point: a rounded-off triangle over the top
  let tip = max(abs(r.x - lean * p.y) * 2 + p.y - hh - 0.1, -(hh + 0.02 - p.y))
  min(post, tip)
fence_rails = p => min(block([5.3, 0.06, 0.03])(p - [7.2, 0.45, 4]), block([5.3, 0.06, 0.03])(p - [7.2, 0.95, 4]))
fence = within_d(block([5.6, 1.0, 0.25]) |> move([7.2, 0.9, 4]), 0.3)(p => min(fence_posts(p), fence_rails(p)))

# a bush is a cluster of balls melted together, so it has lumps and no clean edges
bush_at = (at, size) => any([ball(size) |> move(at), ball(size * 0.7) |> move(at + [size * 0.6, size * 0.2, size * 0.3]), ball(size * 0.6) |> move(at + [-size * 0.5, size * 0.1, -size * 0.4])]) |> blend(0.25, ball(size * 0.5) |> move(at + [0, size * 0.5, 0]))
bushes = within_d(block([20, 1.6, 9]) |> move([1, 0.7, 7]), 0.3)(any([
  bush_at([-7.5, 0.5, 1], 0.7),
  bush_at([-6.5, 0.4, 6], 0.6),
  bush_at([3.8, 0.5, 9.0], 0.8),
  bush_at([12.5, 0.5, 4.5], 0.6),
  bush_at([-13, 0.5, 12], 0.8),
  bush_at([-3.5, 0.4, 14], 0.7),
  bush_at([15, 0.5, 13], 0.9)]))

# grass tufts: one blade per cell of a grid, each with its own height and lean, only in the foreground box
tuft = p =>
  let cell = floor(p.xz / 0.4)
  let c = (cell + 0.5) * 0.4
  let loc = p.xz - c
  let h1 = hash2(cell)
  let h2 = hash2(cell + [7.1, 3.3])
  let hgt = 0.06 + 0.12 * h1
  let keep = if h1 > 0.45 then 1 else 0
  let y = p.y - ground_h(c)
  let t = clamp(y / hgt, 0, 1)
  let lean = (h2 - 0.5) * 0.3
  if keep > 0.5 then max(length(loc - [lean, lean * 0.6] * t) - 0.03 * (1 - t) - 0.006, max(-y, y - hgt)) else 99
# stones: one in some cells of a coarse grid, flattened
stone = p =>
  let cell = floor(p.xz / 2.5)
  let c = (cell + 0.5) * 2.5
  let h = hash2(cell + [1, 9])
  let q = p - [c.x + (h - 0.5) * 1.2, ground_h(c) + 0.05, c.y + (h - 0.5) * 1.0]
  if h > 0.88 then (length(q * [1, 2.2, 1]) - 0.14) * 0.45 else 99
grass_all = within_d(block([24, 1.2, 12]) |> move([0, 0.5, 17]), 0.3)(p => min(tuft(p), stone(p)))
tuft_look = at =>
  let stone_here = hash2(floor(at.p.xz / 2.5) + [1, 9]) > 0.88
  { color: if stone_here then [0.3, 0.33, 0.38] else [0.14, 0.36, 0.15] * (0.6 + 0.8 * hash2(floor(at.p.xz / 0.35))), rough: 1, mirror: 0, glow: [0, 0, 0], n: at.n }

# ---- geese: a plump body, a long curved neck, a head with a crest, a raised tail, wings (folded, or spread in a panic), feet.
# Head points along +x, the body is 0.5 long, one unit is about a metre
goose_body = egg([0.5, 0.36, 0.34])
goose_neck = path([[0.3, 0.22, 0], [0.5, 0.55, 0], [0.56, 0.85, 0], [0.48, 1.06, 0]], 0.12)
goose_head = ball(0.21) |> move([0.56, 1.14, 0])
goose_crest = ball(0.1) |> move([0.4, 1.36, 0])
goose_tail = path([[-0.4, 0.2, 0], [-0.62, 0.46, 0], [-0.72, 0.62, 0]], 0.12)
goose_wing_fold = p => min(egg([0.38, 0.08, 0.22])(p - [-0.05, 0.3, 0.27]), egg([0.38, 0.08, 0.22])(p - [-0.05, 0.3, -0.27]))
goose_wing_one = egg([0.44, 0.05, 0.4]) |> nod(0.9) |> move([-0.1, 0.42, 0.4])
goose_wing_spread = p => min(goose_wing_one(p), goose_wing_one([p.x, p.y, -p.z]))
goose_model = wings => goose_body |> blend(0.2, goose_neck) |> blend(0.12, goose_head) |> blend(0.1, goose_crest) |> blend(0.2, goose_tail) |> blend(0.12, wings)
goose_plain = goose_model(goose_wing_fold)
goose_fly = goose_model(goose_wing_spread)
goose_beak = line([0.7, 1.1, 0], [1.0, 1.05, 0], 0.07)
goose_eyes = p => min(ball(0.075)(p - [0.6, 1.18, 0.18]), ball(0.075)(p - [0.6, 1.18, -0.18]))
goose_feet = p => min(block([0.14, 0.03, 0.07])(p - [0.0, -0.36, 0.12]), block([0.14, 0.03, 0.07])(p - [0.0, -0.36, -0.12]))
# one goose: turned, leaned, scaled and put at `pos`. `part` is any of its shapes
goose_at = (part, pos, turn_y, lean, size) => part |> tilt(lean) |> spin(turn_y) |> grown(size) |> move(pos)
# where each goose is, and the way it turns: [position, turn, lean, size, flying]
goose_places = [
  [[9.4, 10.5, -6.5], 0.4, -0.5, 2.2, true],
  [[11.0, 7.0, -4.5], -0.6, 0.7, 2.0, true],
  [[7.0, 4.0, -8.0], 1.2, 0.3, 1.8, true],
  [[6.3, 0.45, 5.2], 2.6, 0, 0.9, false]]
# the placements: where each goose is, how it turns and leans, and its size. The three in the air are in the beam under the opening
geese_white = any([
  goose_at(goose_fly, [9.0, 6.9, -2.6], 0.2, -0.3, 2.0),
  goose_at(goose_fly, [3.4, 5.8, -2.0], -0.4, 0.4, 1.9),
  goose_at(goose_fly, [9.6, 3.6, -1.0], 0.5, 0.2, 1.7),
  goose_at(goose_plain, [8.6, 0.4, 7.6], 2.6, 0, 1.3)]) |> paint(goose_white)
geese_beaks = any([
  goose_at(any([goose_beak, goose_feet]), [9.0, 6.9, -2.6], 0.2, -0.3, 2.0),
  goose_at(any([goose_beak, goose_feet]), [3.4, 5.8, -2.0], -0.4, 0.4, 1.9),
  goose_at(any([goose_beak, goose_feet]), [9.6, 3.6, -1.0], 0.5, 0.2, 1.7),
  goose_at(any([goose_beak, goose_feet]), [8.6, 0.4, 7.6], 2.6, 0, 1.3)]) |> paint(beak_look)
geese_eyes = any([
  goose_at(goose_eyes, [9.0, 6.9, -2.6], 0.2, -0.3, 2.0),
  goose_at(goose_eyes, [3.4, 5.8, -2.0], -0.4, 0.4, 1.9),
  goose_at(goose_eyes, [9.6, 3.6, -1.0], 0.5, 0.2, 1.7),
  goose_at(goose_eyes, [8.6, 0.4, 7.6], 2.6, 0, 1.3)]) |> paint(goose_eye)

# ---- far clouds: a few puffs, each several balls melted together, flat underneath
cloud_puff = (c, s) => any([
  ball(s) |> move(c),
  ball(s * 0.7) |> move(c + [s * 0.9, s * 0.2, s * 0.3]),
  ball(s * 0.6) |> move(c + [-s * 0.8, -s * 0.1, s * 0.2]),
  ball(s * 0.5) |> move(c + [s * 0.4, s * 0.55, -s * 0.2]),
  ball(s * 0.45) |> move(c + [-s * 0.35, s * 0.5, s * 0.1]),
  ball(s * 0.4) |> move(c + [s * 1.5, -s * 0.1, -s * 0.3]),
  ball(s * 0.35) |> move(c + [-s * 1.4, -s * 0.2, -s * 0.2])]) |> blend(0.35, ball(s * 0.5) |> move(c + [0, s * 0.4, 0]))
cloud_flat = (c, s) => cut(block([s * 4, s * 0.8, s * 4]) |> move(c + [0, -s * 1.1, 0]))(cloud_puff(c, s))
cloud_look = at =>
  let warm = smooth(-0.2, 0.6, dot(at.n, normalize([0.6, 0.6, 0.4])))
  let fluff = noise2(at.p.xy * 1.5 + at.p.z)
  let col = mix([0.2, 0.26, 0.46], [0.3, 0.34, 0.52], fluff)
  { color: col * (0.75 + 0.35 * at.n.y), rough: 1, mirror: 0, glow: [1.0, 0.6, 0.35] * warm * 0.35, n: at.n }
clouds = within_d(block([50, 6, 13]) |> move([5, 9, -42]), 0.3)(any([cloud_flat([-26, 9, -40], 3.5), cloud_flat([30, 10, -44], 4.5), cloud_flat([-6, 9, -50], 3), cloud_flat([40, 8, -46], 4.5)])) |> paint(cloud_look)

# ---- the whole world, and the light in it
# each big group is only worked out near its box: far away the box's distance is enough
near_barn = within(block([20, 9, 20]) |> move([-3.5, 5, -1]), 0.3)(barn)
near_saucer = within(block([8, 6, 8]) |> move(saucer_at), 0.3)(saucer)
near_geese = within(block([16, 14, 16]) |> move([4, 5, -1]), 0.3)(geese_white |> join(geese_beaks) |> join(geese_eyes))
# the ground, the far hills and the bushes share one look; the fence shares the trim look
ground_all = any([ground, hills]) |> paint(ground_look) |> join(bushes |> paint(bush_look))
solid = ground_all |> join(far_hills |> paint(far_hill_look)) |> join(fence |> paint(trim_look)) |> join(grass_all |> paint(tuft_look)) |> join(near_barn) |> join(near_saucer) |> join(near_geese) |> join(clouds)
# glowing dust in and around the beam: light in the air, not solid
dust = specks(120, i =>
  let r = k => hash2([i, k])
  let y = 1 + 11 * r(1) let away = sqrt(r(2)) * (tip.y - y) * wide * 1.15 let angle = r(3) * 2 * pi
  { at: [tip.x + away * cos(angle), y + 0.3 * sin(time + i), tip.z + away * sin(angle)], r: 0.13 + 0.2 * r(4) * r(4) })
world = solid
in_beam = p => let down = tip.y - p.y smooth(1.1, 0.75, length((p - tip).xz) / max(down * wide, 0.01))
reaches = (p, face, dir, far) => trace(solid, { from: p + face * 0.02, dir, far, soft: 0.05 }).near
lit = at =>
  let to = opening - at.p let away = length(to) let dir = to / away
  let inside = in_beam(at.p)
  # inside the beam, a surface gets the light that faces it, plus a base amount scattered from the beam itself
  let green = if inside > 0 and at.p.y < tip.y - 0.3 then inside * (max(dot(at.n, dir), 0) * reaches(at.p, at.face, dir, away - 0.6) + 0.7) else 0
  let blue = if dot(at.face, moon) > 0 then max(dot(at.n, moon), 0) * reaches(at.p, at.face, moon, 25) else 0
  let open = trace(solid, { from: at.p + at.face * 0.02, dir: at.face, far: 1.5, soft: 0.9 }).near
  let sky_light = [0.06, 0.1, 0.24] * (0.4 + 0.6 * open) * (0.5 + 0.5 * at.n.y)
  # a cool edge on every surface that faces the moon and turns away from the camera
  let rim = (1 - max(-dot(at.n, at.dir), 0)) ^ 2 * max(dot(at.n, moon), 0) * (1 - at.n.y * at.n.y) * [0.5, 0.8, 1.2] * 0.7
  { color: at.m.color * (beam_color * 4.2 * green + moon_color * 0.5 * blue + sky_light) + at.m.glow + rim + window_spill(at), depth: at.t, n: at.n }
night_sky = d =>
  let deep = mix([0.02, 0.05, 0.16], [0.006, 0.012, 0.05], smooth(0, 0.8, d.y))
  let band = smooth(0.3, 0.0, d.y) * (0.6 + 0.4 * sin(d.x * 9 + 1))
  let star = polygon([[0, 1], [-0.247, 0.34], [-0.951, 0.309], [-0.399, -0.13], [-0.588, -0.809], [0, -0.42], [0.588, -0.809], [0.399, -0.13], [0.951, 0.309], [0.247, 0.34]])
  # stars: one per cell of the sky, at a random spot well inside the cell. Small ones are white dots; big ones are crisp
  # five-pointed stars, warm yellow, with a soft halo. Nothing is placed near a cell's edge, so no star is cut
  let small = d => let q = d * 70 let c = floor(q) let f = q - c let h = hash3(c)
    let at = [hash3(c + 1.7), hash3(c + 3.1), hash3(c + 5.9)] * 0.6 + 0.2
    if h > 0.975 then smooth(0.22, 0.0, length(f - at)) * (0.5 + 0.5 * hash3(c + 9.2)) else 0
  let bright = d => let q = d * 9 let c = floor(q) let f = q - c let h = hash3(c + 4.3)
    let at = [hash3(c + 1.1), hash3(c + 2.7)] * 0.4 + 0.3
    let dist = star((f.xy - at) / 0.13) * 0.13
    if h > 0.4 then smooth(0.012, -0.004, dist) + 0.05 * smooth(0.07, 0.0, dist) else 0
  let sky = mix(deep, [0.1, 0.1, 0.26], band)
  sky * (0.85 + 0.3 * layers(3, noise2)(d.xz * 4 + d.y * 3)) + [0.9, 0.95, 1] * small(d) * 1.2 + [1, 0.7, 0.05] * bright(d) * 0.85
beam_air = shaft(tip, wide, 0, p => let down = tip.y - p.y
  # slow swirls of mist, brighter near the saucer
  if p.y > saucer_at.y - 0.4 then 0 else in_beam(p) * (0.15 + 0.9 * layers(2, noise2)([p.x * 0.45 + p.z * 0.3 + time * 0.03, p.y * 0.35 - time * 0.02]) + 1.6 * (0.5 + 0.5 * sin(9 * (p.x - tip.x) / max(down, 0.5) + 3 * noise2([p.y * 0.3, p.z * 0.2 + time * 0.02])))) * clamp(p.y / 10, 0.5, 2.2) * 2.0 / max(down, 0.5))
# dust of several sizes: most in the beam, some outside it and dimmer
dust_out = specks(40, i =>
  let r = k => hash2([i + 300, k])
  let y = 0.5 + 10 * r(1) let away = sqrt(r(2)) * (tip.y - y) * wide * 2.4 let angle = r(3) * 2 * pi
  { at: [tip.x + away * cos(angle), y + 0.3 * sin(time + i), tip.z + away * sin(angle)], r: 0.05 + 0.13 * r(4) * r(4) })
# a thin fog low down, thicker the further the ray runs along the ground
fog_low = (ray, depth) => fold(16, 0, (s, i) =>
  let p = ray.from + ray.dir * (depth * (i + 0.5) / 16)
  s + (if p.y < 0.45 then (0.45 - p.y) * 0.04 else 0)) * depth / 16
shot = ray => let r = see(world, 150, lit, night_sky)(ray); haze({ ...r, color: r.color + [0.12, 0.16, 0.3] * fog_low(ray, r.depth) * (1 - r.sky) + beam_color * beam_air(ray, r.depth) + [0.7, 1, 0.75] * dust(ray, r.depth) + [0.4, 0.5, 0.4] * 0.5 * dust_out(ray, r.depth) })
haze = (r) => { ...r, color: if r.sky > 0.5 then r.color else mix([0.1, 0.1, 0.26], r.color, decay(-r.depth * 0.004)) }

# ---- pictures
view = camera([-3, 5, 36], [2, -0.5, -6], 1.8)
finish = p => store(p, { smooth: 6 }) |> bloom(0.3, 1) |> film(1.12)
picture = render(view, shot) |> finish
from_left = render(camera([-22, 6, 14], [0, 6, -2], 1.6), shot) |> finish
from_above = render(camera([14, 26, 22], [2, 6, -3], 1.6), shot) |> finish

# ---- a goose by itself from four sides, to check its shape
goose_check = clay(any([goose_fly, goose_beak, goose_eyes, goose_feet]), sides([0.3, 0.5, 0], 1.3))
pane_loft = p => block([0.26, 0.41, 0.02])(p - [0, 5.7, zf - 0.4])
barn_world = l =>
  let w = turn(-barn_turn, [l.x, l.z] * 1.3)
  [w.x + barn_at.x, l.y * 1.3 + barn_at.y, w.y + barn_at.z]
windows_lit = [barn_world([0, 1.9, 8]), barn_world([0, 4.2, 8]), barn_world([-2, 3.3, 8]), barn_world([0, 5.7, 8])]
window_spill = at => fold(windows_lit, [0, 0, 0], (s, w) =>
  let v = w - at.p
  s + [1, 0.85, 0.55] * 0.3 * decay(-dot(v, v) / 20) * (max(dot(at.n, normalize(v)), 0) ^ 2 * 2))
