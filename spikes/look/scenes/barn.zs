# A barn at night, a flying saucer and some worried geese. All real 3D, y goes up, one unit is about a metre.

# ---- things (simple stand-ins for now)
saucer_at = [5, 15, 0]
barn = extrude(polygon([[-4, 0], [-4, 3.2], [-2.6, 5.6], [0, 7], [2.6, 5.6], [4, 3.2], [4, 0]]), 5) |> move([-3, 0, -5])
  |> paint(matte([0.08, 0.16, 0.4]))
saucer = egg([4, 0.6, 4]) |> paint(matte([0.05, 0.2, 0.25]))
  |> join(egg([1.7, 1.8, 1.7]) |> move([0, 0.3, 0]) |> paint(matte([0.1, 0.3, 0.7])))
  |> tilt(0.15) |> move(saucer_at)
field = (p => p.y) |> paint(matte([0.05, 0.08, 0.06]))
goose = ball(0.6) |> move([5, 7, 1]) |> paint(matte([0.9, 0.88, 0.75]))
world = field |> join(barn) |> join(saucer) |> join(goose)

# ---- light: the moon, the beam, and a little from the sky
moon = normalize([-0.5, 0.6, 0.6])
moonlight = [0.25, 0.4, 0.9]
tip = saucer_at + [0, 4, 0]
wide = 0.38
beam_color = [0.35, 1, 0.3]
# 1 in the middle of the beam, 0 outside it
in_beam = p => let down = tip.y - p.y; smooth(1, 0.85, length((p - tip).xz) / max(down * wide, 0.01))
reaches = (p, face, dir, far) => trace(world, { from: p + face * 0.02, dir, far, soft: 0.05 }).near
lit = at =>
  let up = tip - at.p let away = length(up) let dir = up / away
  let under = saucer_at.y - 1.5 - at.p.y
  let green = if in_beam(at.p) > 0 and under > 0 then in_beam(at.p) * max(dot(at.n, dir), 0) * reaches(at.p, at.face, dir, under / max(dir.y, 0.1)) else 0
  let blue = if dot(at.face, moon) > 0 then max(dot(at.n, moon), 0) * reaches(at.p, at.face, moon, 40) else 0
  let open = trace(world, { from: at.p + at.face * 0.02, dir: at.face, far: 1.5, soft: 0.9 }).near
  let sky_light = [0.1, 0.16, 0.4] * (0.6 + 0.4 * at.n.y) * (0.3 + 0.7 * open)
  { color: at.m.color * (beam_color * 3 * green + moonlight * blue + sky_light) + at.m.glow, depth: at.t, n: at.n }
night_sky = d => mix([0.12, 0.16, 0.42], [0.01, 0.025, 0.1], smooth(0, 0.6, d.y))
beam_air = shaft(tip, wide, 0, p => let down = tip.y - p.y
  if p.y > saucer_at.y - 0.8 then 0 else in_beam(p) * (0.6 + 0.8 * noise2([p.x + p.z * 0.6, p.y * 0.7])) * 0.9 / down)
shot = ray => let r = see(world, 120, lit, night_sky)(ray); { ...r, color: r.color + beam_color * beam_air(ray, r.depth) }

# ---- pictures
view = camera([1.5, 1.8, 19], [1, 7.6, 0], 1.75)
finish = p => store(p, { smooth: 6 }) |> bloom(0.25, 1) |> film(1.1)
picture = render(view, shot) |> finish
from_left = render(camera([-18, 6, 14], [0, 6, -2], 1.6), shot) |> finish
from_above = render(camera([16, 22, 18], [0, 4, -3], 1.6), shot) |> finish
