# A ridged screw cap: five squarings in a row, which once overflowed the engine's bounds
ridges = p => let r = length(p.xz) let a = p.x / max(r, 0.01) let b = p.z / max(r, 0.01)
  let w = fold(5, [a, b], (v, i) => [v.x * v.x - v.y * v.y, 2 * v.x * v.y]) w.x
cap = p => let q = p - [-0.08, 1.05, 0.02] let r = length(q.xz)
  let d = [r - 0.33 - 0.012 * ridges(q) * smooth(0.1, 0.06, q.y), abs(q.y) - 0.13]
  (length(max(d + 0.03, 0)) + min(max(d + 0.03), 0) - 0.03 + 0.012 * smooth(0.004, 0.02, abs(r - 0.25)) * smooth(0.1, 0.12, q.y) - 0.012) * 0.8
view = camera([2.25, 3.0, 5.6], [-0.08, 1.05, 0], 14)
picture = render(view, plain(cap, at => at.n * 0.5 + 0.5)) |> as_shown
