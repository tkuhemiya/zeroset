//! What can be proven about a formula: the range of its values and how steep it can get.
use crate::store::HashMap;
use crate::{graph::{Op::*, *}, store::numbers};
pub type I = (f32, f32);
fn mul(a: I, b: I) -> I { let v = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1].map(|x| if x.is_nan() { 0.0 } else { x }); (v.iter().copied().fold(f32::MAX, f32::min), v.iter().copied().fold(f32::MIN, f32::max)) }
/// The value of every node at one point. NaN where it depends on more than the point.
fn point(g: &G, ord: &[Id], at: [f32; 3]) -> Vec<f32> {
    let mut v = vec![f32::NAN; g.ops.len()]; let yes = |b: bool| b as u32 as f32;
    for &i in ord { let x = |a: Id| v[a as usize]; let ok = |a: Id, b: Id, f: f32| if x(a).is_nan() || x(b).is_nan() { f32::NAN } else { f };
        v[i as usize] = match g.ops[i as usize] { Var(k) => at.get((k - P) as usize).copied().unwrap_or(f32::NAN), C(b) => f32::from_bits(b), Hit(..) | Read(..) => f32::NAN,
            Lt(a, b) => ok(a, b, yes(x(a) < x(b))), And(a, b) => ok(a, b, yes(x(a) != 0.0 && x(b) != 0.0)), Or(a, b) => ok(a, b, yes(x(a) != 0.0 || x(b) != 0.0)), Not(a) => ok(a, a, yes(x(a) == 0.0)),
            Add(a, b) => x(a) + x(b), Sub(a, b) => x(a) - x(b), Mul(a, b) => x(a) * x(b), Div(a, b) => x(a) / x(b), Min(a, b) => ok(a, b, x(a).min(x(b))), Max(a, b) => ok(a, b, x(a).max(x(b))),
            Sel(c, a, b) => if x(c).is_nan() { f32::NAN } else if x(c) != 0.0 { x(a) } else { x(b) }, Abs(a) => x(a).abs(), Sqrt(a) => x(a).sqrt(), Round(a) => x(a).round_ties_even(), Floor(a) => x(a).floor(), Known(_, a) => x(a) } }
    v
}
pub fn range(g: &G, ord: &[Id], dom: [I; 3], cap: &HashMap<Id, f32>, v: &mut Vec<I>) {
    // a value that changes at most so fast is near what it is in the middle
    let mid = if g.facts.iter().any(|f| f.steep.is_finite()) && dom.iter().all(|d| d.0.is_finite() && d.1.is_finite()) { point(g, ord, dom.map(|d| (d.0 + d.1) * 0.5)) } else { vec![] };
    v.clear(); v.resize(g.ops.len(), (0.0, 0.0));
    for &i in ord { let x = |a: Id| v[a as usize];
        let mut r = match g.ops[i as usize] {
            Var(k) => dom.get((k - P) as usize).copied().unwrap_or((f32::NEG_INFINITY, f32::INFINITY)), C(b) => { let c = f32::from_bits(b); (c, c) } Hit(..) | Read(..) | Lt(..) | And(..) | Or(..) | Not(_) => (f32::NEG_INFINITY, f32::INFINITY),
            Sub(a, b) if g.ops[b as usize] == Floor(a) => (0.0, 1.0), Sub(a, b) if g.ops[b as usize] == Round(a) => (-0.5, 0.5),
            Add(a, b) => (x(a).0 + x(b).0, x(a).1 + x(b).1), Sub(a, b) => (x(a).0 - x(b).1, x(a).1 - x(b).0),
            Mul(a, b) if a == b => { let (l, h) = x(a); let (p, q) = (l * l, h * h); (if l <= 0.0 && h >= 0.0 { 0.0 } else { p.min(q) }, p.max(q)) }
            Mul(a, b) => mul(x(a), x(b)), Div(a, b) => { let d = x(b); if d.0 <= 0.0 && d.1 >= 0.0 { (f32::NEG_INFINITY, f32::INFINITY) } else { mul(x(a), (1.0 / d.1, 1.0 / d.0)) } }
            Min(a, b) => (x(a).0.min(x(b).0), x(a).1.min(x(b).1)), Max(a, b) => (x(a).0.max(x(b).0), x(a).1.max(x(b).1)), 
            Sel(c, a, b) => { let mut p = x(a); if let Lt(m, y) = g.ops[c as usize] { if y == a { p.0 = p.0.max(x(m).0) } } (p.0.min(x(b).0), p.1.max(x(b).1)) }
            Abs(a) => { let (l, h) = x(a); if l >= 0.0 { (l, h) } else if h <= 0.0 { (-h, -l) } else { (0.0, h.max(-l)) } }
            Sqrt(a) => (x(a).0.max(0.0).sqrt(), x(a).1.max(0.0).sqrt()), Round(a) => (x(a).0.round(), x(a).1.round()), Floor(a) => (x(a).0.floor(), x(a).1.floor()),
            Known(k, a) => { let t = &g.facts[k as usize]; let mut r = (x(a).0.max(t.low), x(a).1.min(t.high));
                if t.steep.is_finite() && !mid.is_empty() { let m = mid[a as usize]; let off = |q: Id| (x(q).1 - mid[q as usize]).max(mid[q as usize] - x(q).0); let far = t.steep * t.inputs.iter().map(|&q| off(q).powi(2)).sum::<f32>().sqrt() + 1e-5 * (1.0 + m.abs()); if far.is_finite() && m.is_finite() { r.0 = r.0.max(m - far); r.1 = r.1.min(m + far).max(r.0) } } r }
        };
        if let Some(&c) = cap.get(&i) { r.1 = r.1.min(c); r.0 = r.0.min(c) }
        v[i as usize] = r }
}
/// Range of every node within `dom` of the origin.
pub fn ranges(g: &G, ord: &[Id], dom: f32) -> Vec<I> { let mut v = vec![]; range(g, ord, [(-dom, dom); 3], &HashMap::default(), &mut v); v }
/// Most that each node can change per unit of movement.
fn moves(g: &G, ord: &[Id], v: &[I], zero: &[Id]) -> Vec<([f32; 3], f32)> {
        let mut d = vec![([0f32; 3], 0f32); g.ops.len()]; let n = |a: [f32; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        for &i in ord { let (x, r) = (|a: Id| d[a as usize], |a: Id| v[a as usize]); let mag = |a: Id| r(a).0.abs().max(r(a).1.abs());
            let mix = |a: Id, ka: f32, b: Id, kb: f32| { let f = |p: f32, q: f32| if q == 0.0 || p == 0.0 { 0.0 } else { p * q }; let e: [f32; 3] = std::array::from_fn(|j| f(x(a).0[j], ka) + f(x(b).0[j], kb)); (e, n(e).min(f(x(a).1, ka) + f(x(b).1, kb))) };
            let max = |a: Id, b: Id| { let e: [f32; 3] = std::array::from_fn(|j| x(a).0[j].max(x(b).0[j])); (e, x(a).1.max(x(b).1)) };
            // a vector's length moves no faster than the vector does
            let vector = |u: &[Id]| { let col: [f32; 3] = std::array::from_fn(|j| u.iter().map(|&q| x(q).0[j].powi(2)).sum::<f32>().sqrt());
                let c1 = (0..3).map(|j| u.iter().map(|&q| x(q).0[j]).sum::<f32>()).fold(0.0, f32::max); let r1 = u.iter().map(|&q| x(q).0.iter().sum::<f32>()).fold(0.0, f32::max);
                (col, n(col).min((c1 * r1).sqrt()).min(u.iter().map(|&q| x(q).1.powi(2)).sum::<f32>().sqrt())) };
            d[i as usize] = match g.ops[i as usize] { _ if zero.contains(&i) => ([0.0; 3], 0.0), Var(k) if k >= P + 3 => ([0.0; 3], 0.0), Var(k) => { let mut e = [0.0; 3]; e[(k - P) as usize] = 1.0; (e, 1.0) }
                C(_) | Round(_) | Floor(_) | Hit(..) | Lt(..) | And(..) | Or(..) | Not(_) => ([0.0; 3], 0.0), Read(..) => ([f32::INFINITY; 3], f32::INFINITY),
                Add(a, b) | Sub(a, b) => mix(a, 1.0, b, 1.0), Mul(a, b) => mix(a, mag(b), b, mag(a)),
                Div(a, b) => { let m = if r(b).0 <= 0.0 && r(b).1 >= 0.0 { 0.0 } else { r(b).0.abs().min(r(b).1.abs()) }; mix(a, 1.0 / m, b, mag(a) / (m * m)) }
                Min(a, b) if r(a).1 <= r(b).0 => x(a), Min(a, b) if r(b).1 <= r(a).0 => x(b), Max(a, b) if r(a).0 >= r(b).1 => x(a), Max(a, b) if r(b).0 >= r(a).1 => x(b),
                Min(a, b) | Max(a, b) | Sel(_, a, b) => max(a, b), Abs(a) => x(a),
                Known(k, a) => { let t = &g.facts[k as usize]; if t.steep.is_infinite() { x(a) } else {
                    let q = if t.average { let e = std::array::from_fn(|j| t.inputs.iter().map(|&q| x(q).0[j]).fold(0.0, f32::max)); (e, t.inputs.iter().map(|&q| x(q).1).fold(0.0, f32::max)) } else { vector(&t.inputs) };
                    let e = (q.0.map(|v| v * t.steep), q.1 * t.steep); if e.1 < x(a).1 { e } else { x(a) } } }
                Sqrt(a) => { let (mut st, mut u, mut ok) = (vec![a], vec![], true);
                    while let Some(i) = st.pop() { match g.ops[i as usize] { Add(p, q) => { st.push(p); st.push(q) } Mul(p, q) if p == q => u.push(p), _ => ok = false } }
                    if ok { vector(&u) } else { let k = 0.5 / r(a).0.max(0.0).sqrt(); (x(a).0.map(|q| q * k), x(a).1 * k) } } };
        }
        d
}
/// Proven limits on how much the value changes per unit of movement within `dom` of the origin:
/// in any direction, and along each axis.
pub fn steep(g: &G, root: Id, dom: f32) -> (f32, [f32; 3]) { let v = numbers(name(g, root, dom, 0.0, 1), || { let (s, a) = steep_(g, root, dom); vec![s, a[0], a[1], a[2]] }); (v[0], [v[1], v[2], v[3]]) }
fn name(g: &G, root: Id, a: f32, b: f32, kind: u64) -> u128 { if crate::store::now().is_none() { return 0 } let mut h = crate::store::Hash::new(kind); let n = g.full_name(&[root], 2); for v in [n as u64, (n >> 64) as u64, a.to_bits() as u64, b.to_bits() as u64] { h.add(v) } h.get() }
fn steep_(g: &G, root: Id, dom: f32) -> (f32, [f32; 3]) {
    let ord = g.order(&[root], true); let z = g.ops.iter().position(|o| *o == C(0)).map(|i| i as Id);
    let sw: Vec<(Id, Id)> = ord.iter().filter_map(|&i| if let Min(a, b) = g.ops[i as usize] { (Some(b) == z).then_some((i, a)) } else { None }).take(4).collect();
    let mut worst = (0f32, [0f32; 3]); let mut v = vec![];
    for case in 0..1 << sw.len() {
        let (mut cap, mut zero) = (HashMap::default(), vec![]);
        for (k, &(m, a)) in sw.iter().enumerate() { if case >> k & 1 == 0 { zero.push(m) } else { let mut st = vec![a]; while let Some(i) = st.pop() { cap.insert(i, 0.0); if let Max(p, q) = g.ops[i as usize] { st.push(p); st.push(q) } } } }
        range(g, &ord, [(-dom, dom); 3], &cap, &mut v);
        let d = moves(g, &ord, &v, &zero);
        let r = d[root as usize]; worst.0 = worst.0.max(r.1); for k in 0..3 { worst.1[k] = worst.1[k].max(r.0[k]) }
    }
    worst
}

/// Values that depend only on `keys`, the roundings that say which cell a point is in, and that the rest of the formulas need.
pub fn cells(g: &G, roots: &[Id], keys: &[Id]) -> Vec<Id> {
    let ord = g.order(roots, false); let mut kind = vec![0u8; g.ops.len()]; // 0 constant, 1 the same all over a cell, 2 moves
    let mut out = vec![];
    for &i in &ord { let o = g.ops[i as usize]; let most = o.args().into_iter().flatten().map(|a| kind[a as usize]).max().unwrap_or(0); kind[i as usize] = match o { Var(_) => 2, _ if keys.contains(&i) => 1, _ => most } }
    for &i in &ord { if kind[i as usize] == 2 { for a in g.ops[i as usize].args().into_iter().flatten() { if kind[a as usize] == 1 && !out.contains(&a) { out.push(a) } } } } for &r in roots { if kind[r as usize] == 1 && !out.contains(&r) { out.push(r) } }
    out
}
/// Proven limits on the second derivative along any straight line, lowest and highest. Bulging outward costs nothing:
/// only the lowest one matters for "how soon could this reach zero", and it is 0 for a ball and for a plane.
pub fn bend(g: &G, root: Id, dom: f32) -> f32 { numbers(name(g, root, dom, 0.0, 3), || vec![bend_(g, root, dom)])[0] }
fn bend_(g: &G, root: Id, dom: f32) -> f32 {
    let ord = g.order(&[root], true); let v = ranges(g, &ord, dom); let d = moves(g, &ord, &v, &[]); let inf = f32::INFINITY; let mut b = vec![(-inf, inf); g.ops.len()];
    let add = |p: I, q: I| (p.0 + q.0, p.1 + q.1); let most = |p: I| p.0.abs().max(p.1.abs()); let times = |p: f32, q: f32| if p == 0.0 || q == 0.0 { 0.0 } else { p * q };
    for &i in &ord { let (x, r) = (|a: Id| b[a as usize], |a: Id| v[a as usize]); let len = |u: &[Id]| u.iter().map(|&q| most(x(q)).powi(2)).sum::<f32>().sqrt();
        // what doesn't move at all, like a grid cell's own numbers, doesn't bend either
        let still = !matches!(g.ops[i as usize], Var(_) | Hit(..) | Read(..)) && d[i as usize].1 == 0.0;
        b[i as usize] = match g.ops[i as usize] { _ if still => (0.0, 0.0), Var(_) | C(_) | Round(_) | Floor(_) => (0.0, 0.0), Add(p, q) => add(x(p), x(q)), Sub(p, q) => add(x(p), (-x(q).1, -x(q).0)),
            Mul(p, q) => { let s = add(mul(x(p), r(q)), mul(r(p), x(q))); let m = 2.0 * times(d[p as usize].1, d[q as usize].1); if p == q { add(s, (0.0, m)) } else { add(s, (-m, m)) } }
            Max(p, q) if r(p).0 >= r(q).1 => x(p), Max(p, q) if r(q).0 >= r(p).1 => x(q), Max(p, q) => (x(p).0.min(x(q).0), inf), Min(p, q) => (-inf, x(p).1.max(x(q).1)), Abs(p) => (x(p).0.min(-x(p).1), inf),
            Sqrt(p) => { let (mut st, mut u, mut ok) = (vec![p], vec![], true); while let Some(i) = st.pop() { match g.ops[i as usize] { Add(p, q) => { st.push(p); st.push(q) } Mul(p, q) if p == q => u.push(p), _ => ok = false } } if ok { let u: Vec<f32> = u.iter().map(|&q| if r(q).0 >= 0.0 { (-x(q).0).max(0.0) } else { most(x(q)) }).collect(); (-u.iter().map(|q| q * q).sum::<f32>().sqrt(), inf) } else { (-inf, inf) } }
            Known(k, p) => { let t = &g.facts[k as usize]; if t.bend.is_infinite() { x(p) } else { let m = times(t.steep, len(&t.inputs)) + t.bend * t.inputs.iter().map(|&q| d[q as usize].1.powi(2)).sum::<f32>(); (x(p).0.max(-m), x(p).1.min(m)) } }
            _ => (-inf, inf) } }
    (-b[root as usize].0).max(0.0)
}

/// Smallest box, to about `tol`, that can hold the solid part. Sides it can't close stay at `dom`.
/// None if the formula never reaches zero at all.
pub fn bounds(g: &G, root: Id, dom: f32, tol: f32) -> Option<[I; 3]> { let v = numbers(name(g, root, dom, tol, 4), || bounds_(g, root, dom, tol).map_or(vec![], |b| b.iter().flat_map(|b| [b.0, b.1]).collect())); (v.len() == 6).then(|| [(v[0], v[1]), (v[2], v[3]), (v[4], v[5])]) }
fn bounds_(g: &G, root: Id, dom: f32, tol: f32) -> Option<[I; 3]> {
    let ord = g.order(&[root], true); let (none, mut v) = (HashMap::default(), vec![]); let mut b = [(-dom, dom); 3];
    fn empty(g: &G, root: Id, ord: &[Id], d: [I; 3], left: &mut i32, none: &HashMap<Id, f32>, v: &mut Vec<I>) -> bool {
        *left -= 1; range(g, ord, d, none, v); if v[root as usize].0 > 0.0 { return true } if *left < 0 { return false }
        let k = (0..3).max_by(|&a, &b| (d[a].1 - d[a].0).total_cmp(&(d[b].1 - d[b].0))).unwrap(); let m = (d[k].0 + d[k].1) * 0.5;
        let (mut p, mut q) = (d, d); p[k].1 = m; q[k].0 = m; empty(g, root, ord, p, left, none, v) && empty(g, root, ord, q, left, none, v)
    }
    if empty(g, root, &ord, b, &mut 12, &none, &mut v) { return None }
    for _ in 0..2 { for k in [1, 0, 2] { for side in 0..2 { let (mut lo, mut hi) = (0.0, b[k].1 - b[k].0); // largest slab at this side that provably holds nothing
        while hi - lo > tol { let m = (lo + hi) * 0.5; let mut d = b; if side == 0 { d[k].1 = d[k].0 + m } else { d[k].0 = d[k].1 - m } if empty(g, root, &ord, d, &mut 14, &none, &mut v) { lo = m } else { hi = m; if lo == 0.0 && m < 0.2 { break } } }
        if side == 0 { b[k].0 += lo } else { b[k].1 -= lo } } } }
    Some(b)
}
