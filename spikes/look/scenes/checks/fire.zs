# a campfire: flames and smoke have no surface, so they are added up along each ray with `gather`
rise = p => p - [0, time * 2, 0]
sway = p => let q = rise(p) * [1.6, 1.1, 1.6]
  [noise3(q) - 0.5, 0, noise3(q + 40) - 0.5] * (0.9 * smooth(0, 1.6, p.y))
flame = p =>
  let q = p + sway(p) let r = length(q.xz) let wide = 0.5 * smooth(-0.4, 0.5, p.y) * smooth(2.9, 0.3, p.y) + 0.04
  if p.y > 0 and p.y < 2.9 then clamp(1.25 - r / wide - 1.1 * p.y / 2.9 * layers(3, noise3)(rise(p) * [2.6, 1.4, 2.6])) else 0
smoke = p =>
  let q = p + sway(p) let r = length([q.x - 0.25 * (p.y - 1.5), q.z]) let wide = 0.25 + 0.35 * max(p.y - 1.2, 0)
  clamp(1.4 * layers(4, noise3)(rise(p) * [1.3, 0.9, 1.3]) - 0.25 - 0.8 * r / wide) * smooth(1.2, 2.2, p.y) * smooth(5, 3.5, p.y)
stuff = p => let h = flame(p) let s = smoke(p)
  { thick: 5 * s + 1.5 * h,
    light: [1, 0.3, 0.05] * (9 * h * h) + [1, 0.8, 0.4] * (16 * h ^ 5) + s * ([0.6, 0.65, 0.8] + [2.2, 0.8, 0.25] * smooth(3.4, 1.2, p.y)) }
logs = any([line([-0.7, 0.1, 0.2], [0.6, 0.18, -0.2], 0.11), line([-0.5, 0.12, -0.4], [0.5, 0.12, 0.45], 0.1), line([0.1, 0.3, -0.5], [-0.1, 0.25, 0.5], 0.09)])
world = logs |> paint(matte([0.16, 0.09, 0.05])) |> join((p => p.y) |> paint(matte([0.12, 0.13, 0.12])))
shade = at => let to = [0, 0.9, 0] - at.p let far = length(to) let warm = clamp(dot(at.n, to / far) + 0.2) * 4 / (0.6 + far * far)
  { color: at.m.color * ([0.03, 0.045, 0.08] + [1, 0.42, 0.12] * warm), depth: at.t, n: at.n }
sky = d => mix([0.03, 0.04, 0.07], [0.008, 0.01, 0.03], clamp(d.y * 2))
picture = render(camera([0, 1.7, 7], [0, 1.9, 0], 2.1), see(world, 60, shade, sky) |> filled(stuff, 14))
  |> (p => store(p, { smooth: 6 })) |> bloom(0.25, 1) |> film(1)
