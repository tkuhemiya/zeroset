# a pine against the sun: thousands of needles, and sunbeams in thin mist
trunk = [[0, 0, 0, 0.3], [0.2, 2, 0, 0.22], [-0.1, 4, 0.1, 0.16], [0.3, 6, 0, 0.05]]
pads = list(16, i => let a = i * 2.4 let h = 2.6 + 0.24 * i let out = (1.9 - 0.09 * i) * (0.6 + 0.6 * hash2([i, 3])) [out * cos(a), h + 0.3 * hash2([i, 5]), out * sin(a)])
boughs = p => fold(pads, 99, (d, at) => min(d, limb([[...spot(trunk, at.y / 6 - 0.12).at, 0.09], [at.x * 0.6, at.y - 0.3, at.z * 0.6, 0.05], [...at, 0.015]])(p)))
tufts = scattered(0.2, cell => bristles(0.13 * (0.5 + 0.5 * hash3(cell + 5)), 0.006) |> tumbled(cell) |> move(([hash3(cell), hash3(cell + 20), hash3(cell + 40)] - 0.5) * 0.09))
# a bough's needles: a few flat clumps, each with its own turned grid
clump = (at, i) => p => within_d(egg([0.42, 0.13, 0.36] * (0.7 + 0.6 * hash2([i, 1]))), 0.06)(tufts |> tumbled([i, i * 3, i * 7]))(p - at)
needles = p => fold(pads, { d: 99, i: 0 }, (s, at) => { d: min(s.d, fold(5, 99, (d, k) => min(d, clump(at + [1.3, 0.45, 1.3] * ([hash2([s.i, k]), hash2([s.i, k + 9]), hash2([s.i, k + 19])] - 0.5), s.i * 5 + k)(p)))), i: s.i + 1 }).d
bark = matte([0.09, 0.06, 0.045])
leaf = matte([0.05, 0.1, 0.03])
ground = (p => p.y - 0.25 * sin(p.x) * sin(p.z)) |> paint(matte([0.06, 0.09, 0.03]))
world = limb(trunk) |> paint(bark) |> join(boughs |> paint(bark)) |> join(needles |> paint(leaf)) |> join(ground)
sun = normalize([0.35, 0.42, -1])
sky = d => mix([1.1, 0.75, 0.4], [0.12, 0.3, 0.75], smooth(0, 0.7, d.y)) + [1.6, 1.1, 0.6] * max(dot(d, sun), 0) ^ 32
lit = at => { color: at.m.color * ([4, 3, 1.8] * clamp(dot(at.n, sun)) * trace(world, { from: at.p + at.face * 0.02, dir: sun, far: 20, soft: 0.03 }).near + [0.3, 0.42, 0.6]), depth: at.t, n: at.n }
shot = see(world, 60, lit, sky)
# what casts the sunbeams: clumps stand in for the needles
clumps = p => fold(pads, { d: 99, i: 0 }, (s, at) => { d: min(s.d, fold(5, 99, (d, k) => min(d, (ball(0.24) |> move(at + [1.3, 0.45, 1.3] * ([hash2([s.i, k]), hash2([s.i, k + 9]), hash2([s.i, k + 19])] - 0.5)))(p)))), i: s.i + 1 }).d
dark = any([limb(trunk), clumps])
eye = camera([0.5, 1.4, 11], [0, 3.2, 0], 1.7)
share = softly(xy => let r = eye(xy) sunlit(dark, sun, min(shot(r).depth, 18), 14)(r))
glare = d => [1, 0.72, 0.42] * (0.1 + 1.3 * max(dot(d, sun), 0) ^ 6)
misty = xy => let r = eye(xy) let s = shot(r) { ...s, color: mix(s.color, glare(r.dir) * share(xy) ^ 2, 1 - decay(-0.03 * min(s.depth, 18))) }
picture = misty |> (p => store(p, { smooth: 6 })) |> film(1)
