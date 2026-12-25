//! Answers about a scene in facts instead of pixels: where each named thing is, how much of it is seen and what is in
//! the way, and for single pixels what is there and how its light came about. Slow and simple on purpose: rays are
//! followed with the plain distance formula, so this also doesn't depend on any of the tricks used for drawing.
use crate::{graph::{Op::*, *}, jit::{compile, Code}, lang::{Lang, Trace, V}};
use std::fmt::Write;
type P3 = [f32; 3];
const STEPS: usize = 1500;

/// Formulas in terms of P, for eight points at a time.
/// `step`: how much of the distance is safe to walk, for shapes that change faster than distance does.
struct Dist { c: Code, n: usize, step: f32 }
impl Dist {
    fn new(g: &G, roots: &[Id]) -> Dist { let mut o = G::default(); let r = o.copy(g, roots, false, |o, i| if let Var(k) = g.ops[i as usize] { Some(o.raw(Var(k - P))) } else { None }); Dist { c: compile(&o, &r.iter().enumerate().map(|(k, &r)| (r, k)).collect::<Vec<_>>()), n: roots.len(), step: 0.8 } }
    fn all(&self, p: &[P3]) -> Vec<Vec<f32>> { let mut out = vec![]; let mut y = vec![[0f32; 8]; self.n]; for c in p.chunks(8) { let x: [[f32; 8]; 3] = std::array::from_fn(|k| std::array::from_fn(|i| c[i.min(c.len() - 1)][k])); unsafe { self.c.run(x.as_ptr() as _, y.as_mut_ptr() as _, std::ptr::null()) } for i in 0..c.len() { out.push(y.iter().map(|v| v[i]).collect()) } } out }
    /// The fastest change seen between nearby points, all over the world.
    fn steepest(&self) -> f32 { let mut s = 5u32; let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 * 2.0 - 1.0 }; let mut p = vec![]; for i in 0..8000 { let r = [150.0, 60.0, 20.0, 6.0][i % 4]; let q = [rnd() * r, rnd() * r * 0.3, rnd() * r]; p.push(q); for k in 0..3 { let mut e = q; e[k] += 0.01; p.push(e) } }
        let v = self.one(&p); let mut g: Vec<f32> = v.chunks(4).map(|c| (1..4).map(|k| ((c[k] - c[0]) / 0.01).powi(2)).sum::<f32>().sqrt()).filter(|x| x.is_finite()).collect(); g.sort_by(f32::total_cmp); g[g.len() * 998 / 1000] }
    fn one(&self, p: &[P3]) -> Vec<f32> { self.all(p).into_iter().map(|v| v[0]).collect() }
}
#[derive(Clone, Copy)] struct Line { from: P3, dir: P3, far: f32, soft: f32 }
fn along(r: &Line, t: f32) -> P3 { std::array::from_fn(|k| r.from[k] + r.dir[k] * t) }
/// Distance, whether it hit, and closest approach, like `trace`.
fn follow(d: &Dist, rays: &[Line]) -> Vec<(f32, bool, f32)> {
    let mut s: Vec<(f32, bool, f32)> = rays.iter().map(|_| (0.0, false, 1.0)).collect(); let mut go: Vec<usize> = (0..rays.len()).filter(|&i| rays[i].far > 0.0 && rays[i].dir.iter().chain(&rays[i].from).all(|v| v.is_finite())).collect();
    let mut last = vec![(0.0f32, 0.0f32); rays.len()]; for _ in 0..STEPS { if go.is_empty() { break } let p: Vec<P3> = go.iter().map(|&i| along(&rays[i], s[i].0)).collect(); let v = d.one(&p);
        go = go.into_iter().zip(v).filter_map(|(i, v)| { let (r, t) = (&rays[i], s[i].0); if r.soft > 0.0 { s[i].2 = s[i].2.min((v / (t * r.soft + 1e-5)).max(0.0)) } if v < t * 0.0004 + 0.0002 { // a step that went through the surface: go back to where it crosses
                if v < 0.0 && last[i].1 > 0.0 { s[i].0 = last[i].0 + (t - last[i].0) * last[i].1 / (last[i].1 - v) } s[i].1 = true; s[i].2 = 0.0; return None } last[i] = (t, v); let mut n = t + v * d.step; if r.soft > 0.0 { n = n.min(t * 1.2 + 0.02) } if n >= r.far { s[i].0 = r.far; return None } s[i].0 = n; Some(i) }).collect() }
    for i in go { s[i].0 = rays[i].far } s
}
/// Every value of the program at one pixel, rays included. Values that need a stored picture are not a number.
fn values(g: &G, traces: &[Trace], worlds: &[Dist], xy: [f32; 2], read: &dyn Fn(u16, usize) -> f32) -> Vec<u32> {
    let mut v = vec![f32::NAN.to_bits(); g.ops.len()]; for i in 0..g.ops.len() { value(g, traces, worlds, xy, read, &mut v, i) } v
}
/// Work out one value, given those before it.
fn value(g: &G, traces: &[Trace], worlds: &[Dist], xy: [f32; 2], read: &dyn Fn(u16, usize) -> f32, v: &mut Vec<u32>, i: usize) {
    let f = f32::from_bits; let b = |x: bool| if x { YES } else { 0 }; let a = |k: Id| v[k as usize]; let x = |k: Id| f(v[k as usize]);
        let r = match g.ops[i] { Var(k @ 0..=1) => xy[k as usize].to_bits(), Var(_) => v[i], Read(c, i) => if x(i).is_finite() { read(c, x(i).max(0.0) as usize).to_bits() } else { f32::NAN.to_bits() }, C(c) => c, Known(_, p) => a(p),
            Hit(_, k) if k > 0 => return,
            Hit(j, _) if traces[j as usize].many.is_some() => { let m = traces[j as usize].many.as_ref().unwrap(); let us: Vec<usize> = (0..4).filter_map(|k| g.ops.iter().position(|o| *o == Var(m.u + k))).collect(); let mut sum = vec![0f64; m.roots.len()]; const N: usize = 256;
                for n in 0..N { for (k, &u) in us.iter().enumerate() { v[u] = crate::many::spot(n, k).to_bits() } for &i in &m.inner { value(g, traces, worlds, xy, read, v, i as usize) } for (s, &r) in sum.iter_mut().zip(&m.roots) { *s += f(v[r as usize]) as f64 } }
                for (k, s) in sum.iter().enumerate() { v[i + k] = ((s / N as f64) as f32).to_bits() } return }
            Hit(j, _) if traces[j as usize].stuff.is_some() => { let t = &traces[j as usize]; let q = t.stuff.as_ref().unwrap(); let also: Vec<f32> = q.also.iter().map(|&i| x(i)).collect(); let r = q.plain(t.from.map(x), t.dir.map(x), x(t.far), &also); for k in 0..4 { v[i + k] = r[k].to_bits() } return }
            Hit(j, _) => { let t = &traces[j as usize]; let r = Line { from: t.from.map(x), dir: t.dir.map(x), far: x(t.far), soft: x(t.soft) }; let h = follow(&worlds[t.shape], &[r])[0]; let i = t.t as usize; v[i + 1] = b(h.1); v[i + 2] = h.2.min(1.0).to_bits(); v[i] = h.0.to_bits(); return }
            Add(p, q) => (x(p) + x(q)).to_bits(), Sub(p, q) => (x(p) - x(q)).to_bits(), Mul(p, q) => (x(p) * x(q)).to_bits(), Div(p, q) => (x(p) / x(q)).to_bits(), Min(p, q) => x(p).min(x(q)).to_bits(), Max(p, q) => x(p).max(x(q)).to_bits(),
            Lt(p, q) => b(x(p) < x(q)), And(p, q) => a(p) & a(q), Or(p, q) => a(p) | a(q), Not(p) => !a(p), Abs(p) => x(p).abs().to_bits(), Sqrt(p) => x(p).max(0.0).sqrt().to_bits(), Round(p) => x(p).round_ties_even().to_bits(), Floor(p) => x(p).floor().to_bits(), Sel(c, p, q) => if a(c) != 0 { a(p) } else { a(q) } };
        v[i] = r
}
/// The values that really had a say in the result, given which way each choice went.
fn live(g: &G, traces: &[Trace], roots: &[Id], v: &[u32]) -> Vec<bool> {
    let mut on = vec![false; g.ops.len()]; let mut st = roots.to_vec();
    while let Some(i) = st.pop() { if on[i as usize] { continue } on[i as usize] = true; match g.ops[i as usize] { Sel(c, a, b) => { st.push(c); st.push(if v[c as usize] != 0 { a } else { b }) } Hit(j, _) => { let t = &traces[j as usize]; st.push(t.t); st.extend(t.needs()) }
        // nothing times something: the something had no say
        Mul(a, _) if f32::from_bits(v[a as usize]) == 0.0 => st.push(a), Mul(_, b) if f32::from_bits(v[b as usize]) == 0.0 => st.push(b), o => st.extend(o.args().into_iter().flatten()) } }
    on
}
/// Turns a direction back into a pixel, for any straight camera.
struct Back([P3; 3]);
fn det(m: &[P3; 3]) -> f32 { m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]) }
/// How much of each column makes `v`.
fn solve(cols: &[P3; 3], v: P3) -> P3 { let d = det(cols); std::array::from_fn(|k| { let mut m = *cols; m[k] = v; det(&m) / d }) }
impl Back {
    fn new(c: [P3; 4]) -> Back { let w = solve(&[c[1], c[2], c[0]], c[3]); let by = |v: P3, s: f32| v.map(|x| x * s); let (a, b, o) = (by(c[1], w[0]), by(c[2], w[1]), by(c[0], -w[2])); Back([std::array::from_fn(|k| a[k] - o[k]), std::array::from_fn(|k| b[k] - o[k]), o]) }
    fn spot(&self, d: P3) -> Option<[f32; 2]> { let s = solve(&self.0, d); (s[2] > 1e-6).then(|| [s[0] / s[2], s[1] / s[2]]) }
}
/// The box around a shape and random points inside it, by splitting space into ever smaller cubes and keeping the ones
/// its surface can be in. Sides that reach the edge of the world stay open.
fn fill(d: &Dist, seed: u32) -> ([f32; 6], Vec<P3>) {
    const FAR: f32 = 160.0; let mut half = FAR; let mut cells: Vec<P3> = vec![[0.0; 3]]; let mut s = 7u32 + seed * 977; let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 * 2.0 - 1.0 };
    let edge = |c: &[P3], half: f32| -> [f32; 6] { std::array::from_fn(|a| { let k = a % 3; if a < 3 { let v = c.iter().map(|p| p[k] - half).fold(f32::MAX, f32::min); if v <= -FAR + 1.0 { f32::NEG_INFINITY } else { v } } else { let v = c.iter().map(|p| p[k] + half).fold(f32::MIN, f32::max); if v >= FAR - 1.0 { f32::INFINITY } else { v } } }) };
    while half > 0.02 && !cells.is_empty() && cells.len() < 2500 { half *= 0.5; let next: Vec<P3> = cells.iter().flat_map(|c| (0..8).map(move |i| std::array::from_fn(|a| c[a] + if i >> a & 1 == 1 { half } else { -half }))).collect(); let v = d.one(&next); cells = next.into_iter().zip(v).filter(|x| x.1.abs() < half * 2.0).map(|x| x.0).collect() }
    if cells.is_empty() { return ([f32::NAN; 6], vec![]) } let mut b = edge(&cells, half); if b.iter().any(|v| v.is_infinite()) { return (b, vec![]) } let mut pts = vec![];
    for _ in 0..40 { let p: Vec<P3> = (0..1024).map(|i| { let c = cells[(i * 7919 + pts.len()) % cells.len()]; std::array::from_fn(|a| c[a] + half * rnd()) }).collect(); let v = d.one(&p); pts.extend(p.into_iter().zip(v).filter(|x| x.1 < 0.0).map(|x| x.0)); if pts.len() >= 512 { break } }
    // cells are coarse, the points in them are not
    if pts.len() >= 100 { for a in 0..3 { b[a] = pts.iter().map(|p| p[a]).fold(f32::MAX, f32::min); b[a + 3] = pts.iter().map(|p| p[a]).fold(f32::MIN, f32::max) } } pts.truncate(256); (b, pts)
}
struct Thing { name: String, up: Option<usize>, depth: usize, d: Id, ops: usize, lo: P3, hi: P3, pts: Vec<P3>, hole: bool, /** The first thing with this name and this very shape. */ twin: usize, /** Only used to shape something else. */ helper: bool, cut: Option<(String, f32)> }
fn text(v: f32) -> String { if v.is_finite() { format!("{v:.4}") } else { "null".into() } }
fn list(v: &[f32]) -> String { format!("[{}]", v.iter().map(|x| text(*x)).collect::<Vec<_>>().join(",")) }

/// The value of an expression, as text. Rays are followed, but nothing is drawn. `None` if it needs a finished picture and there is no `read` for one.
pub fn print(l: &Lang, v: &V, read: Option<&dyn Fn(u16, usize) -> f32>) -> Option<String> {
    let ids = Lang::numbers(v); let need = |l: &Lang, ids: &[Id]| l.g.order(ids, true); let mut all = need(l, &ids);
    for t in &l.traces { if all.iter().any(|&i| (t.t..t.t + t.gives()).contains(&i)) { all.extend(need(l, &t.needs())) } }
    if all.iter().any(|&i| matches!(l.g.ops[i as usize], Read(..))) && read.is_none() { return None }
    let worlds: Vec<Dist> = l.shapes.iter().map(|s| { let mut d = Dist::new(&l.g, &[s.root]); d.step = 0.9 / d.steepest().clamp(1.0, 6.0); d }).collect(); let x = values(&l.g, &l.traces, &worlds, [f32::NAN; 2], read.unwrap_or(&|_, _| f32::NAN)); Some(l.write(v, &x, 0))
}

fn full(all: &[Thing], k: usize) -> String { let mut s = vec![]; let mut u = Some(k); while let Some(x) = u { s.push(all[x].name.clone()); u = all[x].up } s.reverse(); if s.len() > 3 { format!("{} > ... > {}", s[0], s[s.len() - 1]) } else { s.join(" > ") } }
fn spot(p: P3) -> String { format!("[{}]", p.map(|x| format!("{x:.2}").trim_end_matches('0').trim_end_matches('.').to_string()).map(|s| if s == "-0" { "0".into() } else { s }).join(", ")) }
/// What a ray goes through, front to back, as if every surface were glass.
fn layers(all: &[Thing], xy: [f32; 2], r: &Line, world: &Dist, every: Option<&Dist>) -> String {
    let mut s = format!("the ray through {},{} meets, front to back:\n", xy[0], xy[1]); let Some(e) = every else { return s + "  nothing with a name" }; let safe = 0.9 / e.steepest().clamp(1.0, 6.0);
    let mut open: Vec<Option<f32>> = vec![None; all.len()]; let mut met: Vec<(f32, f32, usize)> = vec![]; let mut t = 0.0f32;
    for _ in 0..6000 { let p = [along(r, t)]; let v = &e.all(&p)[0]; let solid = world.one(&p)[0]; let mut step = f32::MAX;
        for k in 0..all.len() { if all[k].hole || all[k].helper || all[k].twin != k { continue } step = step.min(v[k].abs()); let inside = v[k] <= 0.0005 && solid <= 0.0005; match (inside, open[k]) { (true, None) => open[k] = Some(t), (false, Some(a)) => { met.push((a, t, k)); open[k] = None } _ => {} } }
        step = step.min(if solid.abs() > 0.0 { solid.abs() } else { step }); t += (step * safe).max(0.001 + t * 0.0003); if t >= r.far { break } }
    for (k, a) in open.iter().enumerate() { if let Some(a) = a { met.push((*a, f32::INFINITY, k)) } }
    let under = |a: usize, b: usize| { let mut u = all[a].up; while let Some(x) = u { if x == b { return true } u = all[x].up } false };
    let mut keep: Vec<(f32, f32, usize)> = met.iter().filter(|m| !met.iter().any(|n| (n.0 - m.0).abs() < 0.01 + m.0 * 0.001 && under(n.2, m.2))).copied().collect(); keep.sort_by(|a, b| a.0.total_cmp(&b.0));
    if keep.is_empty() { s += "  nothing" } for (i, m) in keep.iter().enumerate() { let _ = writeln!(s, "  {:>7.2} away  {}{}  at {}{}", m.0, full(all, m.2), if i == 0 { "  <- seen here" } else { "" }, spot(along(r, m.0)), if m.1.is_finite() { format!(", {:.2} thick", m.1 - m.0) } else { String::new() }); } s.trim_end().into()
}
/// The picture as letters, then everything that isn't in it: why, and where a camera would see it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn seen_text(all: &[Thing], look: &[(f32, f32, Vec<(String, f32)>, Option<[f32; 4]>)], ids: &[i32], (gw, gh): (usize, usize), (w, h): (usize, usize), eye: &Line, world: &Dist, solid: &[Vec<f32>], every: Option<&Dist>, threads: usize) -> String {
    let mut s = String::new(); let mut count = vec![0usize; all.len()]; for &i in ids { if i >= 0 { count[i as usize] += 1 } } let mut shown: Vec<usize> = (0..all.len()).filter(|&k| count[k] > 0).collect(); shown.sort_by_key(|&k| std::cmp::Reverse(count[k]));
    const SIGNS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"; let sign = |i: i32| if i == -1 { '.' } else if i < 0 { '?' } else { shown.iter().position(|&k| k as i32 == i).and_then(|p| SIGNS.get(p)).map_or('*', |b| *b as char) };
    let cols = gw.min(80); let rows = (cols * h).div_ceil(w * 2).max(1); let _ = writeln!(s, "What the camera at {} sees. Each letter is {} x {} pixels, `.` is sky.\n", spot(eye.from), w / cols, h / rows);
    for y in 0..rows { let line: String = (0..cols).map(|x| sign(ids[(y * 2 + 1) * gh / (rows * 2) * gw + (x * 2 + 1) * gw / (cols * 2)])).collect(); s += line.trim_end(); s.push('\n') }
    s += "\nseen, largest first:\n"; for &k in &shown { let _ = writeln!(s, "  {} {}  {:.1}% of the picture{}", sign(k as i32), full(all, k), count[k] as f32 * 100.0 / ids.len() as f32, if look[k].0 < 0.5 && all[k].pts.len() > 8 { format!(", {:.0}% of it is in sight{}", look[k].0 * look[k].1 * 100.0, look[k].2.first().map_or(String::new(), |b| format!(", mostly behind {}", b.0))) } else { String::new() }); }
    // a thing counts as seen when any part of it is
    let mut seen = vec![false; all.len()]; for &k in &shown { for j in 0..all.len() { if all[j].twin == k { let mut u = Some(j); while let Some(x) = u { seen[x] = true; u = all[x].up } } } }
    let lost: Vec<usize> = (0..all.len()).filter(|&k| !seen[k] && !all[k].helper && all[k].twin == k && !all[k].pts.is_empty() && all[k].up.is_none_or(|u| seen[u] || all[u].pts.is_empty())).collect(); if lost.is_empty() { return s + "\neverything with a name is in sight, at least partly" }
    let said: Vec<std::sync::OnceLock<String>> = lost.iter().map(|_| Default::default()).collect();
    crate::each_tile(threads, lost.len(), |next| while let Some(n) = next() { let k = lost[n]; let t = &all[k]; let kept: Vec<P3> = t.pts.iter().zip(&solid[k]).filter(|x| *x.1 <= 0.002).map(|x| *x.0).take(32).collect();
        if t.hole || kept.is_empty() { let _ = said[n].set(match &t.cut { Some(c) if c.0 != "the world" => format!("cut away by {}", c.0), _ => "not solid: it is taken away from something, or nothing uses it".into() }); continue }
        let why = if look[k].1 < 0.05 { let side = look[k].3.map_or("behind the camera", |b| if b[2] < 0.0 { "past the left edge" } else if b[0] > w as f32 { "past the right edge" } else if b[3] < 0.0 { "above the picture" } else { "below the picture" }); side.to_string() } else if look[k].2.is_empty() { "too small to notice at this size".into() } else { format!("behind {}", look[k].2.iter().map(|b| b.0.clone()).collect::<Vec<_>>().join(" and ")) };
        let mid: P3 = std::array::from_fn(|a| kept.iter().map(|p| p[a]).sum::<f32>() / kept.len() as f32); let to: P3 = std::array::from_fn(|a| eye.from[a] - mid[a]); let far = to.iter().map(|x| x * x).sum::<f32>().sqrt(); let mut best = (0.0f32, 0.0f32, mid);
        for up in [-0.3f32, 0.15, 0.6, 1.1, 1.5] { for turn in 0..12 { let a = turn as f32 * std::f32::consts::TAU / 12.0; let d = [a.cos() * up.cos(), up.sin(), a.sin() * up.cos()]; let from: P3 = std::array::from_fn(|a| mid[a] + d[a] * far);
            let aim: Vec<Line> = kept.iter().map(|p| { let v: P3 = std::array::from_fn(|a| p[a] - from[a]); let n = v.iter().map(|x| x * x).sum::<f32>().sqrt(); Line { from, dir: v.map(|x| x / n), far: n, soft: 0.0 } }).collect(); let f = follow(world, &aim); let p: Vec<P3> = aim.iter().zip(&f).map(|(r, f)| along(r, f.0)).collect();
            let see = every.unwrap().all(&p).iter().zip(&f).filter(|(v, f)| f.0 > 0.01 && (!f.1 || v[k].abs() < 0.004 + f.0 * 0.002)).count() as f32 / aim.len() as f32; let near = (0..3).map(|a| d[a] * to[a]).sum::<f32>() / far; if see > 0.0 && see + near * 0.1 > best.0 { best = (see + near * 0.1, see, from) } } }
        let _ = said[n].set(format!("{why}. {}", if best.1 < 0.02 { "No camera around it would see it: it is closed in".into() } else { format!("Best seen from {} looking at {}: {:.0}% in sight", spot(best.2), spot(mid), best.1 * 100.0) })); });
    s += "\nnot seen:\n"; for (k, x) in lost.iter().zip(said) { let _ = writeln!(s, "  {}: {}", full(all, *k), x.into_inner().unwrap()); } s.trim_end().into()
}

pub fn report(l: &mut Lang, size: (usize, usize), points: &[[f32; 2]], things: bool, see: bool, threads: usize) -> Result<String, String> {
    let (w, h) = (size.0 as f32, size.1 as f32); let g = &l.g;
    let hits: Vec<bool> = { let mut v = vec![false; g.ops.len()]; for i in 0..v.len() { v[i] = matches!(g.ops[i], Hit(..)) || g.ops[i].args().into_iter().flatten().any(|a| v[a as usize]) } v };
    // the ray from the eye: one that waits for no other ray. With several, the one whose world has most names
    let eye = (0..l.traces.len()).filter(|&j| { let t = &l.traces[j]; t.seeks() && !t.from.iter().chain(&t.dir).any(|&i| hits[i as usize]) }).max_by_key(|&j| (l.named[l.traces[j].shape].len(), usize::MAX - j)).ok_or("this picture follows no ray, so there is nothing in 3D to ask about")?;
    let world = l.traces[eye].shape; let worlds: Vec<Dist> = l.shapes.iter().map(|s| { let mut d = Dist::new(g, &[s.root]); d.step = 0.9 / d.steepest().clamp(1.0, 6.0); d }).collect();
    // ---- the named things
    let plain = |i: Id| { let o = g.order(&[i], false); (o.iter().any(|&i| matches!(g.ops[i as usize], Var(k) if k >= P)) && !o.iter().any(|&i| matches!(g.ops[i as usize], Hit(..) | Read(..) | Var(0..=1)))).then_some(o.len()) };
    let names = &l.named[world]; let mut all: Vec<Thing> = vec![]; let mut place: Vec<Option<usize>> = vec![];
    for n in names { let up = n.up.and_then(|u| place[u]); let Some(ops) = plain(n.d) else { place.push(up); continue }; if let Some(u) = up { if all[u].d == n.d { place.push(up); continue } }
        place.push(Some(all.len())); all.push(Thing { name: n.name.clone(), up, depth: up.map_or(0, |u| all[u].depth + 1), d: n.d, ops, lo: [f32::NEG_INFINITY; 3], hi: [f32::INFINITY; 3], pts: vec![], hole: false, twin: 0, helper: false, cut: None }) }
    for i in 0..all.len() { let same: Vec<usize> = (0..all.len()).filter(|&j| all[j].name == all[i].name).collect(); if same.len() > 1 { for (k, j) in same.into_iter().enumerate() { all[j].name = format!("{} {}", all[j].name, k + 1) } } }
    let ds: Vec<Id> = all.iter().map(|t| t.d).collect(); let every = if ds.is_empty() { None } else { Some(Dist::new(g, &ds)) };
    // points inside each thing, and which of them made it into the world
    let found: Vec<std::sync::OnceLock<([f32; 6], Vec<P3>, usize)>> = all.iter().map(|_| Default::default()).collect(); let (all_, worlds_) = (&all, &worlds);
    crate::each_tile(threads, all.len(), |next| while let Some(k) = next() {
        let d = Dist::new(g, &[all_[k].d]); let (b, pts) = fill(&d, k as u32); let lost = worlds_[world].one(&pts).into_iter().filter(|v| *v > 0.002).count();
        let _ = found[k].set((b, pts, lost)); });
    // `max(a, -b)` takes b away
    let taken: Vec<Id> = g.ops.iter().filter_map(|o| if let Sub(z, d) = *o { (g.val(z) == Some(0.0)).then_some(d) } else { None }).collect();
    for (t, f) in all.iter_mut().zip(found) { let (b, p, lost) = f.into_inner().unwrap(); t.lo = [b[0], b[1], b[2]]; t.hi = [b[3], b[4], b[5]]; t.hole = taken.contains(&t.d) || p.len() > 8 && lost as f32 > p.len() as f32 * 0.97; t.pts = p }
    // where a thing is missing from the world, which of the things around it took it away?
    let table: Vec<Vec<Vec<f32>>> = all.iter().map(|t| every.as_ref().unwrap().all(&t.pts)).collect(); let solid: Vec<Vec<f32>> = all.iter().map(|t| worlds[world].one(&t.pts)).collect();
    let mut cuts = vec![]; for k in 0..all.len() { let mut by: Vec<(usize, usize)> = vec![]; let mut n = 0; for (q, v) in table[k].iter().enumerate() { if solid[k][q] <= 0.002 { continue } n += 1; let mut u = all[k].up; while let Some(x) = u { if v[x] > 0.002 { match by.iter_mut().find(|b| b.0 == x) { Some(b) => b.1 += 1, None => by.push((x, 1)) } break } u = all[x].up } }
        by.sort_by_key(|b| std::cmp::Reverse(b.1)); cuts.push(if n * 50 > table[k].len() { Some((by.first().map(|b| all[b.0].name.clone()).unwrap_or("the world".into()), n as f32 / table[k].len() as f32)) } else { None }) } for (t, c) in all.iter_mut().zip(cuts) { t.cut = c }
    if see { let mut s = 3u32; let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 * 6.0 - 3.0 }; let p: Vec<P3> = (0..64).map(|_| std::array::from_fn(|_| rnd())).collect(); let v = every.as_ref().map_or(vec![], |e| e.all(&p)); let base = |n: &str| n.split(' ').next().unwrap().to_string();
        for k in 0..all.len() { all[k].twin = (0..k).find(|&j| base(&all[j].name) == base(&all[k].name) && v.iter().all(|v| (v[j] - v[k]).abs() < 0.001)).unwrap_or(k); let up = all[k].up; let n = table[k].len(); all[k].helper = taken.contains(&all[k].d) || up.is_some_and(|u| all[u].helper || n > 0 && table[k].iter().filter(|v| v[u] > 0.002).count() * 2 > n) }
        let twins: Vec<String> = all.iter().map(|t| base(&t.name)).collect(); for k in 0..all.len() { if !(0..all.len()).any(|j| twins[j] == twins[k] && all[j].twin != all[k].twin) { all[k].name = twins[k].clone() } } }
    // ---- which thing is at a point: the most deeply nested name whose surface is there
    let who = |p: &[P3], t: &[f32]| -> Vec<Option<usize>> { let Some(e) = &every else { return vec![None; p.len()] }; e.all(p).into_iter().zip(t).map(|(v, t)| { let near = 0.004 + t * 0.001; (0..v.len()).filter(|&k| !all[k].hole && v[k].abs() < near).max_by(|&a, &b| all[a].depth.cmp(&all[b].depth).then(v[b].abs().total_cmp(&v[a].abs()))) }).collect() };
    // ---- the view
    let tr = &l.traces[eye]; let cam = |xy: [f32; 2]| -> Line { let ids: Vec<Id> = tr.from.iter().chain(&tr.dir).chain([&tr.far, &tr.soft]).copied().collect(); let mut v = vec![0u32; g.ops.len()]; for i in g.order(&ids, false) { let x = |k: Id| f32::from_bits(v[k as usize]); v[i as usize] = match g.ops[i as usize] { Var(k @ 0..=1) => xy[k as usize].to_bits(), C(c) => c, Known(_, a) => v[a as usize], Add(a, b) => (x(a) + x(b)).to_bits(), Sub(a, b) => (x(a) - x(b)).to_bits(), Mul(a, b) => (x(a) * x(b)).to_bits(), Div(a, b) => (x(a) / x(b)).to_bits(), Min(a, b) => x(a).min(x(b)).to_bits(), Max(a, b) => x(a).max(x(b)).to_bits(), Abs(a) => x(a).abs().to_bits(), Sqrt(a) => x(a).max(0.0).sqrt().to_bits(), Floor(a) => x(a).floor().to_bits(), Round(a) => x(a).round_ties_even().to_bits(), Lt(a, b) => if x(a) < x(b) { YES } else { 0 }, And(a, b) => v[a as usize] & v[b as usize], Or(a, b) => v[a as usize] | v[b as usize], Not(a) => !v[a as usize], Sel(c, a, b) => if v[c as usize] != 0 { v[a as usize] } else { v[b as usize] }, _ => f32::NAN.to_bits() } } let x = |i: Id| f32::from_bits(v[i as usize]); Line { from: tr.from.map(x), dir: tr.dir.map(x), far: x(tr.far), soft: 0.0 } };
    let mut out = String::from("{"); write!(out, "\"size\":[{},{}]", size.0, size.1).unwrap();
    if things {
        let step = (h / 125.0).max(1.0); let (gw, gh) = ((w / step).ceil() as usize, (h / step).ceil() as usize); let c = [cam([0.0, 0.0]), cam([w, 0.0]), cam([0.0, h]), cam([w, h])]; let mid = cam([w * 0.37, h * 0.71]); let back = Back::new(std::array::from_fn(|k| c[k].dir)); let straight = c.iter().all(|r| r.from == c[0].from) && back.spot(mid.dir).is_some_and(|s| (s[0] - 0.37).abs() + (s[1] - 0.71).abs() < 0.01);
        // rays for the coarse view: a straight camera needs no formula per pixel
        let ray = |x: usize, y: usize| { let s = [(x as f32 + 0.5) * step, (y as f32 + 0.5) * step]; if straight { let m = &back.0; let (u, v) = (s[0] / w, s[1] / h); let d: P3 = std::array::from_fn(|k| m[0][k] * u + m[1][k] * v + m[2][k]); let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(); Line { from: c[0].from, dir: d.map(|x| x / n), far: c[0].far, soft: 0.0 } } else { cam(s) } };
        let rows: Vec<std::sync::OnceLock<(Vec<i32>, Vec<f32>)>> = (0..gh).map(|_| Default::default()).collect(); let eye_world = &worlds[world];
        crate::each_tile(threads, gh, |next| while let Some(y) = next() { let r: Vec<Line> = (0..gw).map(|x| ray(x, y)).collect(); let f = follow(eye_world, &r); let p: Vec<P3> = r.iter().zip(&f).map(|(r, f)| along(r, f.0)).collect(); let t: Vec<f32> = f.iter().map(|f| f.0).collect(); let k = who(&p, &t); let _ = rows[y].set((f.iter().zip(k).map(|(f, k)| if !f.1 { -1 } else { k.map_or(-2, |k| k as i32) }).collect(), t)); });
        let look: Vec<std::sync::OnceLock<(f32, f32, Vec<(String, f32)>, Option<[f32; 4]>)>> = all.iter().map(|_| Default::default()).collect(); let (all_, solid_) = (&all, &solid);
        crate::each_tile(threads, all.len(), |next| while let Some(k) = next() { let t = &all_[k]; if !straight || t.hole { let _ = look[k].set((0.0, 0.0, vec![], None)); continue }
            let kept: Vec<P3> = t.pts.iter().zip(&solid_[k]).filter(|x| *x.1 <= 0.002).map(|x| *x.0).take(128).collect(); let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN]; let mut aim = vec![];
            for p in &kept { let v: P3 = std::array::from_fn(|a| p[a] - c[0].from[a]); let Some(s) = back.spot(v) else { continue }; let s = [s[0] * w, s[1] * h]; b = [b[0].min(s[0]), b[1].min(s[1]), b[2].max(s[0]), b[3].max(s[1])]; if s[0] >= 0.0 && s[1] >= 0.0 && s[0] < w && s[1] < h { let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); aim.push(Line { from: c[0].from, dir: v.map(|x| x / n), far: n, soft: 0.0 }) } }
            let f = follow(eye_world, &aim); let p: Vec<P3> = aim.iter().zip(&f).map(|(r, f)| along(r, f.0)).collect(); let t_: Vec<f32> = f.iter().map(|f| f.0).collect(); let mine = every.as_ref().unwrap().all(&p); let front = who(&p, &t_); let mut seen = 0; let mut by: Vec<(usize, usize)> = vec![];
            for i in 0..aim.len() { if !f[i].1 || mine[i][k].abs() < 0.004 + t_[i] * 0.002 { seen += 1 } else if let Some(x) = front[i] { match by.iter_mut().find(|b| b.0 == x) { Some(b) => b.1 += 1, None => by.push((x, 1)) } } } by.sort_by_key(|b| std::cmp::Reverse(b.1)); let n = aim.len().max(1) as f32;
            let _ = look[k].set((seen as f32 / n, aim.len() as f32 / kept.len().max(1) as f32, by.iter().take(2).map(|b| (all_[b.0].name.clone(), b.1 as f32 / n)).collect(), (b[0] < b[2]).then_some(b))); });
        let look: Vec<_> = look.into_iter().map(|x| x.into_inner().unwrap()).collect(); let ids: Vec<i32> = rows.iter().flat_map(|r| r.get().unwrap().0.clone()).collect();
        if see { if !straight { return Err("--see needs a camera whose rays all start at one point and don't bend. If the picture uses `lens`, leave it out while asking".into()) } return Ok(seen_text(&all, &look, &ids.iter().map(|&i| if i >= 0 { all[i as usize].twin as i32 } else { i }).collect::<Vec<_>>(), (gw, gh), size, &c[0], eye_world, &solid, every.as_ref(), threads)) }
        write!(out, ",\"straight\":{straight},\"eye\":{},\"world_ops\":{},\"step\":{step},\"grid\":[{gw},{gh}],\"ids\":{ids:?},\"things\":[", list(&c[0].from), g.order(&[l.shapes[world].root], false).len()).unwrap();
        for (k, t) in all.iter().enumerate() { let x = &look[k]; write!(out, "{}{{\"name\":\"{}\",\"up\":{},\"depth\":{},\"ops\":{},\"lo\":{},\"hi\":{},\"points\":{},\"hole\":{},\"cut\":{},\"seen\":{},\"in_view\":{},\"blocked\":[{}],\"screen\":{}}}", if k > 0 { "," } else { "" }, t.name, t.up.map_or("null".into(), |u| u.to_string()), t.depth, t.ops, list(&t.lo), list(&t.hi), t.pts.len(), t.hole, t.cut.as_ref().map_or("null".into(), |c| format!("[\"{}\",{:.3}]", c.0, c.1)), text(x.0), text(x.1), x.2.iter().map(|b| format!("[\"{}\",{:.3}]", b.0, b.1)).collect::<Vec<_>>().join(","), x.3.map_or("null".into(), |b| list(&b))).unwrap() }
        out.push(']');
    }
    if see { return Ok(points.iter().map(|xy| layers(&all, *xy, &cam([xy[0] + 0.5, xy[1] + 0.5]), &worlds[world], every.as_ref())).collect::<Vec<_>>().join("\n")) }
    // ---- single pixels
    out.push_str(",\"points\":["); let roots: Vec<Id> = l.pics.iter().flat_map(|p| p.roots.iter().copied()).collect();
    for (n, xy) in points.iter().enumerate() { let v = values(g, &l.traces, &worlds, [xy[0] + 0.5, xy[1] + 0.5], &|_, _| f32::NAN); let on = live(g, &l.traces, &roots, &v); let x = |i: Id| f32::from_bits(v[i as usize]); let hit = |t: &Trace| v[t.t as usize + 1] != 0; let at = |t: &Trace| -> P3 { std::array::from_fn(|k| x(t.from[k]) + x(t.dir[k]) * x(t.t)) };
        let path = |k: Option<usize>| -> String { let mut s = vec![]; let mut u = k; while let Some(x) = u { s.push(all[x].name.clone()); u = all[x].up } s.reverse(); s.join(" > ") };
        write!(out, "{}{{\"xy\":{},\"hit\":{},\"t\":{},\"at\":{},\"facing\":{},\"thing\":\"{}\",\"rays\":[", if n > 0 { "," } else { "" }, list(xy), hit(tr), text(x(tr.t)), list(&at(tr)), list(&{ let (p, e) = (at(tr), 0.002); let q: Vec<P3> = (0..6).map(|i| { let mut q = p; q[i / 2] += if i % 2 == 0 { e } else { -e }; q }).collect(); let v = worlds[world].one(&q); let n = [v[0] - v[1], v[2] - v[3], v[4] - v[5]]; let s = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9); n.map(|x| x / s) }), if hit(tr) { path(who(&[at(tr)], &[x(tr.t)])[0]) } else { String::new() }).unwrap();
        let mut first = true; for (j, t) in l.traces.iter().enumerate() { if j == eye || !t.seeks() || !(0..3).any(|k| on[t.t as usize + k]) { continue } let what = if hit(t) && t.shape == world { path(who(&[at(t)], &[x(t.t)])[0]) } else { String::new() }; write!(out, "{}{{\"name\":\"{}\",\"hit\":{},\"t\":{},\"far\":{},\"near\":{},\"thing\":\"{what}\"}}", if first { "" } else { "," }, t.name, hit(t), text(x(t.t)), text(x(t.far)), text(x(t.t + 2))).unwrap(); first = false }
        out.push_str("],\"values\":["); let mut first = true; let mut done: Vec<&str> = vec![];
        for (name, _) in &l.values { if done.contains(&name.as_str()) { continue } done.push(name); let same: Vec<&Vec<Id>> = l.values.iter().filter(|y| y.0 == *name).map(|y| &y.1).filter(|ids| ids.iter().any(|&i| hits[i as usize] && on[i as usize])).collect(); if same.is_empty() || same.len() > 2 { continue }
            for ids in same { let q: Vec<f32> = ids.iter().map(|&i| x(i)).collect(); if q.iter().any(|v| !v.is_finite()) { continue } write!(out, "{}[\"{name}\",{}]", if first { "" } else { "," }, list(&q)).unwrap(); first = false } }
        out.push_str("]}") }
    out.push_str("]}"); Ok(out)
}
