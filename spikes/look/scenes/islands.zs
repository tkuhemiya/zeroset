# Islands at dusk: one world, three looks. Every shape, material, light and effect is code.

# ---- the land: a few crossing waves, sinking into the sea
hill = q =>
  let a = sin(q.x * 0.21 + 1.3) * sin(q.y * 0.17 + 0.4)
  let b = sin(q.x * 0.43 + q.y * 0.31) * 0.45
  let c = sin(q.x * 0.9 - q.y * 0.7 + 2) * 0.16 + sin(q.x * 1.7 + q.y * 1.3) * 0.06
  2.6 * (a + b + c) - 0.5
up = at => at.n.y
rock = at => matte(mix([0.23, 0.19, 0.2], [0.42, 0.34, 0.3], layers(3, noise2)([at.p.x + at.p.z, at.p.y * 3])))(at)
grass = at => matte(mix([0.09, 0.2, 0.05], [0.3, 0.38, 0.08], layers(3, noise2)(at.p.xz * 1.3)))(at)
sand = matte([0.72, 0.56, 0.36])
land = (p => p.y - hill(p.xz))
  |> paint(rock
    |> over(at => smooth(0.72, 0.84, up(at)), grass)
    |> over(at => smooth(0.5, 0.2, at.p.y + 0.3 * noise2(at.p.xz * 2)), sand))

# ---- water: flat to the ray, rippled to the light
water = at =>
  let q = at.p.xz let fade = 1 / (1 + 0.004 * dot(q, q))
  let wave = [sin(q.x * 2.1 + q.y * 1.1 + time) + sin(q.x * 4.7 - q.y * 3.9 - time * 1.6) * 0.6, sin(q.y * 2.7 - q.x * 0.9 + time * 1.2) + sin(q.y * 5.3 + q.x * 3.1 + time) * 0.6]
  { color: [0.01, 0.05, 0.07], rough: 0.05, mirror: 1, glow: [0, 0, 0], n: normalize([wave.x * 0.035 * fade, 1, wave.y * 0.035 * fade]) }
sea = (p => p.y) |> paint(water)

# ---- trees: one per grid cell, sized and shifted by a random number, only where there is grass
tree = (p, cell) =>
  let r = hash2(cell) let r2 = hash2(cell + 57)
  let foot = (cell + ([r, r2] - 0.5) * 0.3) * 1.5
  let ground = hill(foot)
  let grows = if ground > 0.55 and r > 0.35 then 1 else 0
  let size = 0.55 + 0.4 * r2
  let q = p - [([r, r2] - 0.5).x * 0.45, ground - 9 * (1 - grows), ([r, r2] - 0.5).y * 0.45]
  let crown = ball(0.3 * size + 0.05) |> move([0, 0.75 * size, 0]) |> blend(0.12, ball(0.24 * size) |> move([0.17, 0.52 * size, 0.08])) |> blend(0.12, ball(0.22 * size) |> move([-0.14, 0.56 * size, -0.12]))
  let leaf = matte(mix([0.05, 0.16, 0.07], [0.45, 0.2, 0.05], r2 * r2))
  rod(0.035, 0.5 * size) |> paint(matte([0.2, 0.12, 0.08])) |> join(crown |> paint(leaf)) |> (s => s(q))
# trees stand on ground above the beach and reach at most 1.5 above it
woods = p => let h = hill(p.xz) max((p.y - h - 1.5) / 2.4, (0.1 - h) / 2.2)
forest = tree |> repeat(1.5, 0.05) |> within(woods, 0.3)

# ---- the ruin: a twisting tower with lit seams, a ring, and a lattice around a glowing core
twist = (rate, steep) => shape => known(p => let q = turn(p.y * rate, p.xz) shape([q.x, p.y, q.y]), { steep })
tower = block([0.62, 3.4, 0.62], 0.06) |> cut(block([0.09, 3.1, 2]) ) |> cut(block([2, 3.1, 0.09])) |> twist(0.42, 1.35) |> within_d(block([0.96, 3.5, 0.96]))
seams = block([0.3, 3.2, 0.3]) |> twist(0.42, 1.35) |> within_d(block([0.5, 3.25, 0.5]))
gyroid = scale => p => let q = p * scale; (abs(sin(q.x) * cos(q.y) + sin(q.y) * cos(q.z) + sin(q.z) * cos(q.x)) - 0.32) / scale
shell = p => max(gyroid(5)(p), abs(ball(1.05)(p)) - 0.12)
fire = [1, 0.32, 0.06] * 5
ruin = tower |> paint(matte([0.36, 0.33, 0.36]))
  |> join(seams |> paint(matte([0, 0, 0]) |> glowing(at => fire * 0.55)))
  |> join(shell |> move([0, 5.4, 0]) |> paint(matte([0.75, 0.5, 0.25])))
  |> join(ball(0.5) |> move([0, 5.4, 0]) |> paint(matte([0, 0, 0]) |> glowing(at => fire * 1.6)))
  |> join(ring(2.1, 0.07) |> tilt(0.5) |> move([0, 5.4, 0]) |> paint(matte([0.8, 0.6, 0.35])))
  |> move([1.5, 2.6, -2])
world = land |> join(sea) |> join(forest) |> join(ruin)

# ---- dusk
sun = normalize([-0.62, 0.2, -0.72])
sunlight = [1, 0.5, 0.22] * 4.2
clouds = d => let q = d.xz / (max(d.y, 0) + 0.12) smooth(0.45, 0.85, layers(5, noise2)(q * 1.1 + 9))
dusk = d =>
  let high = clamp(d.y) let near_sun = max(dot(d, sun), 0)
  let base = mix(mix([0.95, 0.42, 0.2], [0.42, 0.26, 0.42], smooth(0, 0.22, high)), [0.05, 0.09, 0.25], smooth(0.12, 0.8, high))
  let lit = mix(base, [0.95, 0.42, 0.3] * (0.35 + 1.4 * near_sun ^ 4), clouds(d) * 0.75 * smooth(0, 0.1, high))
  lit + [1, 0.45, 0.15] * (near_sun ^ 32 * 0.7 + smooth(0.9993, 0.9997, near_sun) * 14)
haze = d => mix([0.62, 0.32, 0.3], [1.3, 0.55, 0.24], max(dot(d, sun), 0) ^ 3)
fog = (thick, air) => light => ray => let r = light(ray)
  { ...r, color: if r.sky > 0.5 then r.color else mix(air(ray.dir), r.color, decay(max(-r.depth * thick, -20))) }

# full lighting: sun with soft shadow, sky light held back in corners, and mirrored water
# what the sun and the sky can reach. This is the costly part: two rays
reached = at => [
  if dot(at.face, sun) > 0 then trace(world, { from: at.p + at.face * 0.02, dir: sun, far: 25, soft: 0.06 }).near else 0,
  trace(world, { from: at.p + at.face * 0.02, dir: at.face, far: 1.2, soft: 0.9 }).near]
natural = (bounces, light = reached) => ray =>
  see(world, 160, at =>
    let m = at.m
    let facing = max(dot(at.n, sun), 0)
    let got = light(at) let shadow = got.x let open = got.y
    let half = normalize(sun - at.dir)
    let shine = max(dot(at.n, half), 0) ^ 64 * (1 - m.rough) * 3
    let ambient = mix([0.3, 0.2, 0.22], [0.25, 0.3, 0.5], at.n.y * 0.5 + 0.5) * (0.25 + 0.75 * open)
    let base = m.color * (sunlight * facing * shadow + ambient) + sunlight * shine * shadow + m.glow
    let edge = 0.03 + 0.97 * (1 - max(-dot(at.n, at.dir), 0)) ^ 5
    let color = if m.mirror > 0.5 and bounces > 0
      then base + natural(bounces - 1)({ from: at.p + at.face * 0.02, dir: reflect(at.dir, at.n) }).color * edge
      else base
    { color, depth: at.t, n: at.n }, dusk)(ray)
view = camera([-6.5, 2.7, 9.5], [0.6, 3.9, -2], 1.35)
picture = render(view, natural(1) |> fog(0.012, haze)) |> (p => store(p, { smooth: 6 })) |> bloom(0.35, 1.1) |> film(0.95)

# the same, with the costly light worked out for one pixel in four and one in sixteen
sparsely = (shrink, agree = 0.1) => let light = sparse(world, view, reached, shrink, agree) xy => fog(0.012, haze)(natural(1, light(xy)))(view(xy))
finish = (p, samples = 6) => store(p, { smooth: samples }) |> bloom(0.35, 1.1) |> film(0.95)
picture_half = sparsely(2) |> finish
picture_quarter = sparsely(4) |> finish

# ---- the same world, drawn: three flat tones and ink
paper = d => mix([0.98, 0.87, 0.7], [0.45, 0.72, 0.8], smooth(0, 0.5, d.y)) + (1 - smooth(0, 0.02, abs(clouds(d) - 0.4))) * 0.05 + smooth(0.985, 0.987, dot(d, sun)) * [0.5, 0.3, 0.1]
drawn = ray => see(world, 160, at =>
  let shadow = trace(world, { from: at.p + at.face * 0.02, dir: normalize([-0.5, 0.7, 0.5]), far: 20 }).hit
  let light = if shadow then 0 else dot(at.n, normalize([-0.5, 0.7, 0.5]))
  let tone = if light > 0.6 then 1 else if light > 0.15 then 0.68 else 0.42
  { color: mix(sqrt(at.m.color) * [1.15, 1.05, 0.95], [0.25, 0.55, 0.6], at.m.mirror * 0.8) * mix([0.62, 0.55, 0.85], [1, 1, 1], tone) * (0.35 + 0.65 * tone) + at.m.glow * 0.2, depth: at.t, n: at.n }, paper)(ray)
cartoon = render(view, drawn) |> (p => store(p, { smooth: 6 })) |> outline(1.5, [0.1, 0.05, 0.12]) |> (p => xy => screen(p(xy).color ^ 2))

# ---- the same world at night, lit only by the ruin, in cyan
stars = d => let q = floor(d.xz / (abs(d.y) + 0.3) * 160) [0.7, 0.8, 1] * smooth(0.997, 1, hash2(q)) * 1.5 + mix([0.03, 0.06, 0.12], [0.004, 0.008, 0.03], smooth(0, 0.4, d.y))
lamp = [1.5, 8, -2]
night = bounces => ray => see(world, 160, at =>
  let to = lamp - at.p let away = length(to) let dir = to / away
  let lit = trace(world, { from: at.p + at.face * 0.02, dir, far: away - 1.3, soft: 0.05 }).near * max(dot(at.n, dir), 0) * 60 / (3 + away * away)
  let edge = 0.05 + 0.95 * (1 - max(-dot(at.n, at.dir), 0)) ^ 5
  let base = at.m.color * ([0.1, 0.75, 0.9] * lit + [0.02, 0.035, 0.07]) + at.m.glow.zyx * [0.3, 1.2, 1]
  { color: if at.m.mirror > 0.5 and bounces > 0 then base + night(bounces - 1)({ from: at.p + at.face * 0.02, dir: reflect(at.dir, at.n) }).color * edge else base, depth: at.t, n: at.n }, stars)(ray)
neon = render(view, night(1) |> fog(0.02, d => [0.02, 0.04, 0.09])) |> (p => store(p, { smooth: 6 })) |> bloom(0.6, 0.8) |> film(1.1)

# ---- for timing only: the same picture with things taken away
bare = land |> join(sea) |> join(ruin)
flat = world => ray => see(world, 160, at => { color: at.m.color * (0.3 + 3 * max(dot(at.n, sun), 0)) + at.m.glow, depth: at.t, n: at.n }, d => mix([0.95, 0.42, 0.2], [0.2, 0.2, 0.5], clamp(d.y)))(ray)
only_shape = render(view, flat(world)) |> (p => store(p)) |> film(0.95)
no_forest = render(view, flat(bare)) |> (p => store(p)) |> film(0.95)
no_smooth = render(view, natural(1) |> fog(0.012, haze)) |> (p => store(p)) |> bloom(0.35, 1.1) |> film(0.95)

# ---- the ruin by itself, as someone building it would check it
desk = sides([1.5, 4.1, -2], 6)
check_drawing = drawing(ruin, desk)
check_clay = clay(ruin, desk)
check_facing = facing(ruin, desk)
check_colours = colours(ruin, desk)
check_cut = cut_through(ruin, [1.5, 4.1, -2], 6)
