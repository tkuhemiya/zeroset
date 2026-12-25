# three things that are averages: the shadow of a big lamp, a brushed mirror floor, and a lens
row = fold(6, ball(0.45) |> move([-2.4, 0.45, 2]) |> paint(matte([0.8, 0.25, 0.15])), (all, i) => all |> join(ball(0.45) |> move([-1.7 + 0.75 * i, 0.45, 0.9 - 1.3 * i]) |> paint(matte([0.75 - 0.12 * i, 0.3 + 0.05 * i, 0.12 + 0.13 * i]))))
post = block([0.12, 1.1, 0.12], 0.02) |> move([1.6, 1.1, 1.2]) |> paint(matte([0.75, 0.7, 0.6]))
world = row |> join(post) |> join((p => p.y) |> paint(matte([0.3, 0.3, 0.3])))
sky = d => mix([0.5, 0.55, 0.65], [0.1, 0.15, 0.3], clamp(d.y * 2))
# a square lamp, 1.6 across
lamp = u => [-3 + 1.6 * (u.x - 0.5), 4.5, 3 + 1.6 * (u.y - 0.5)]
lit = at =>
  let light = average(u => let to = lamp(u) - at.p let far = length(to) let d = to / far
    if trace(world, { from: at.p + at.face * 0.01, dir: d, far }).hit then 0 else clamp(dot(at.n, d)) * 24 / (far * far))
  { color: at.m.color * ([1, 0.92, 0.8] * light + [0.12, 0.15, 0.2]), depth: at.t, n: at.n }
brushed = at => let base = lit(at) let d = reflect(at.dir, at.n)
  let seen = average(u => see(world, 40, at => { color: at.m.color * (0.3 + 0.7 * clamp(at.n.y)), depth: at.t, n: at.n }, sky)({ from: at.p + at.face * 0.01, dir: normalize(d + 0.12 * (u.xyz * 2 - 1)) }).color)
  if at.p.y < 0.001 then { ...base, color: base.color + 0.35 * seen } else base
shot = see(world, 60, brushed, sky)
picture = render(camera([0, 1.7, 7], [0, 0.6, 0], 2), shot |> lens(0.07, 6)) |> (p => store(p, { smooth: 6 })) |> film(1)
