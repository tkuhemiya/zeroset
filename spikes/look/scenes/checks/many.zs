# one function called 256 times, each time in its own colour, and one that calls itself
branch = deep => p =>
  let me = line([0, 0, 0], [0, 1, 0], 0.07)(p)
  if deep > 0 then min(me, 0.72 * branch(deep - 1)(bent((p - [0, 1, 0]) / 0.72))) else me
bent = p => let q = turn(0.5, [abs(p.x), p.y]) let r = turn(1.3, [q.x, p.z]) [r.x, q.y, r.y]
bead = (i, j) => ball(0.1 + 0.1 * hash2([i, j])) |> move([(i - 7.5) * 0.5, -0.1, (j - 7.5) * 0.5 - 1.5]) |> paint(matte([0.1 + i / 18, 0.3, 0.1 + j / 18]))
beads = fold(15, bead(0, 0), (all, i) => all |> join(bead(i + 1, 0)))
grid = fold(15, beads, (all, j) => fold(16, all, (all, i) => all |> join(bead(i, j + 1))))
world = grid
  |> join(branch(7) |> move([0, -0.3, 2]) |> grown(1.1) |> paint(matte([0.35, 0.22, 0.12])))
  |> join((p => p.y + 0.3) |> paint(matte([0.4, 0.42, 0.38])))
sun = normalize([0.5, 0.8, 0.6])
shot = see(world, 80, at => { color: at.m.color * (0.2 + clamp(dot(at.n, sun)) * trace(world, { from: at.p + at.face * 0.02, dir: sun, far: 20, soft: 0.05 }).near), depth: at.t, n: at.n }, d => [0.4, 0.5, 0.7])
picture = render(camera([1.5, 3, 9], [0, 0.9, 0], 2), shot) |> (p => store(p)) |> film(1)
