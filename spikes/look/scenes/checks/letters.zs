# letters painted on a flat side, wrapped round a bottle and standing out from it
turned = 0
size = 0.42
words = "Open 24/7"
ink = matte([0.03, 0.03, 0.04])
sign = block([1.7, 0.85, 0.08], 0.05) |> paint(matte([0.75, 0.7, 0.55])
  |> stamp(letters(words) |> placed([0, 0.35], 0, size), matte([0.8, 0.02, 0.1]))
  |> stamp(letters("ABCDEFGHIJKLMNO") |> placed([0, -0.15], 0, 0.19), ink)
  |> stamp(letters("PQRSTUVWXYZ") |> placed([0, -0.42], 0, 0.19), ink)
  |> stamp(letters("0123456789 .,!':-+/?%&#@") |> placed([0, -0.69], 0, 0.19), ink)) |> spin(turned / 2) |> move([-1, 0.9, 0])
can = rod(0.6, 0.9)
name = around(letters("ZERO", 0.2) |> placed([0, 0.3], 0, 0.5), 0.65)
tin = any([can, raised(name, can, 0.05)]) |> paint(matte([0.1, 0.3, 0.55])
  |> wrap(letters("SET no.1") |> placed([0, -0.35], 0, 0.3), matte([0.9, 0.85, 0.7]), 0.6)) |> spin(turned) |> move([1.7, 0.95, 0.3])
world = sign |> join(tin) |> join((p => p.y) |> paint(matte([0.2, 0.2, 0.24])))
lamp = normalize([-0.5, 0.8, 0.9])
shot = see(world, 60, at => { color: at.m.color * (0.2 + 0.9 * clamp(dot(at.n, lamp))), depth: at.t, n: at.n }, d => [0.1, 0.12, 0.16])
picture = render(camera([0.4, 1.6, 7], [0.25, 0.9, 0], 3.4), shot) |> (p => store(p, { smooth: 6 })) |> film(1.1)
