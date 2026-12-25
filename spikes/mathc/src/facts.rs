//! What a compiler can prove about a formula without knowing what it draws.
use crate::graph::{Op::*, *};
use std::collections::HashMap;
pub type I = (f32, f32);
fn mul(a: I, b: I) -> I { let v = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1].map(|x| if x.is_nan() { 0.0 } else { x }); (v.iter().copied().fold(f32::MAX, f32::min), v.iter().copied().fold(f32::MIN, f32::max)) }

/// Range of every node when each input lies in its own range.
pub fn range(g: &G, ord: &[Id], dom: [I; 3], cap: &HashMap<Id, f32>, v: &mut Vec<I>) -> I {
    v.resize(g.ops.len(), (0.0, 0.0));
    for &i in ord {
        let x = |a: Id| v[a as usize];
        let mut r = match g.ops[i as usize] {
            Var(k) => dom[k as usize], C(b) => { let c = f32::from_bits(b); (c, c) }
            Add(a, b) => (x(a).0 + x(b).0, x(a).1 + x(b).1), Sub(a, b) => (x(a).0 - x(b).1, x(a).1 - x(b).0),
            Mul(a, b) if a == b => { let (l, h) = x(a); let (p, q) = (l * l, h * h); (if l <= 0.0 && h >= 0.0 { 0.0 } else { p.min(q) }, p.max(q)) }
            Mul(a, b) => mul(x(a), x(b)),
            Div(a, b) => { let d = x(b); if d.0 <= 0.0 && d.1 >= 0.0 { (f32::NEG_INFINITY, f32::INFINITY) } else { mul(x(a), (1.0 / d.1, 1.0 / d.0)) } }
            Min(a, b) => (x(a).0.min(x(b).0), x(a).1.min(x(b).1)), Max(a, b) => (x(a).0.max(x(b).0), x(a).1.max(x(b).1)),
            Abs(a) => { let (l, h) = x(a); if l >= 0.0 { (l, h) } else if h <= 0.0 { (-h, -l) } else { (0.0, h.max(-l)) } }
            Sqrt(a) => (x(a).0.max(0.0).sqrt(), x(a).1.max(0.0).sqrt()), Round(a) => (x(a).0.round(), x(a).1.round()),
            // fact: a wave between -1 and 1, turning only at quarter points
            Sin(a) => { let (l, h) = x(a); let q = std::f32::consts::FRAC_PI_2; let has = |at: f32| ((l - at) / (4.0 * q)).ceil() * 4.0 * q + at <= h; let (s, e) = (l.sin(), h.sin()); (if has(-q) { -1.0 } else { s.min(e) - 2e-3 }, if has(q) { 1.0 } else { s.max(e) + 2e-3 }) }
        };
        if let Some(&c) = cap.get(&i) { r.1 = r.1.min(c); r.0 = r.0.min(c) }
        v[i as usize] = r;
    }
    v[*ord.last().unwrap() as usize]
}

/// Rewrite a formula in its own natural coordinates: if the inputs only ever appear as up to three
/// perpendicular directions, those become the axes. Finds rotation and placement nobody declared.
pub fn natural(g: &G, root: Id) -> (G, Id, Option<[f32; 9]>) {
    let ord = g.order(&[root]);
    let mut af: Vec<Option<[f32; 4]>> = vec![None; g.ops.len()];
    for &i in &ord { let x = |a: Id| af[a as usize];
        let two = |a: Id, b: Id, k: f32| Some(std::array::from_fn(|j| x(a).unwrap()[j] + k * x(b).unwrap()[j]));
        af[i as usize] = match g.ops[i as usize] {
            Var(k) => { let mut v = [0.0; 4]; v[k as usize] = 1.0; Some(v) } C(b) => Some([0.0, 0.0, 0.0, f32::from_bits(b)]),
            Add(a, b) if x(a).is_some() && x(b).is_some() => two(a, b, 1.0), Sub(a, b) if x(a).is_some() && x(b).is_some() => two(a, b, -1.0),
            Mul(a, b) if x(a).is_some() && g.val(b).is_some() => { let c = g.val(b).unwrap(); x(a).map(|v| v.map(|q| q * c)) } _ => None } }
    let flat = |i: Id| af[i as usize].filter(|v| v[0] != 0.0 || v[1] != 0.0 || v[2] != 0.0);
    let mut dirs: Vec<[f32; 3]> = vec![]; let mut fit = true;
    let dot = |a: &[f32; 3], b: &[f32]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    for &i in &ord { if flat(i).is_some() && i != root { continue } for a in g.ops[i as usize].args().into_iter().flatten() { if let Some(v) = flat(a) {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); let u = [v[0] / l, v[1] / l, v[2] / l];
        if dirs.iter().any(|d| dot(d, &u).abs() > 0.99999) { continue }
        if dirs.len() == 3 || dirs.iter().any(|d| dot(d, &u).abs() > 1e-4) { fit = false } else { dirs.push(u) } } } }
    let mut o = G::default();
    if !fit { let r = copy(g, &ord, &mut o, |_, _| None)[root as usize]; return (o, r, None) }
    let world = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for w in world { if dirs.len() == 3 { break } let mut u = w; for d in &dirs { let k = dot(d, &w); for j in 0..3 { u[j] -= k * d[j] } } let l = dot(&u, &u).sqrt(); if l > 0.3 { dirs.push(u.map(|q| q / l)) } }
    let r = copy(g, &ord, &mut o, |o, i| flat(i).map(|v| { let k = dirs.iter().position(|d| dot(d, &v).abs() > 1e-4 * (v[0].abs() + v[1].abs() + v[2].abs())).unwrap(); let x = o.var(k as u8); let s = dot(&dirs[k], &v); let s = if (s.abs() - 1.0).abs() < 1e-5 { s.signum() } else { s }; let y = o.k(x, s); o.off(y, v[3]) }))[root as usize];
    (o, r, Some(std::array::from_fn(|i| dirs[i / 3][i % 3])))
}
fn copy(g: &G, ord: &[Id], o: &mut G, f: impl Fn(&mut G, Id) -> Option<Id>) -> Vec<Id> { let mut m = vec![0; g.ops.len()]; for &i in ord { m[i as usize] = match f(o, i) { Some(x) => x, None => { let q = g.ops[i as usize]; if let Var(_) | C(_) = q { if let C(b) = q { o.c(f32::from_bits(b)) } else if let Var(k) = q { o.var(k) } else { 0 } } else { o.op(q.map(|a| m[a as usize])) } } } } m }

/// Smallest box (to about `tol`) that can hold the solid part, or None if it reaches the edge of the domain.
pub fn bounds(g: &G, root: Id, dom: f32, tol: f32) -> [I; 3] {
    let ord = g.order(&[root]); let (none, mut v) = (HashMap::new(), vec![]);
    let mut b = [(-dom, dom); 3];
    fn empty(g: &G, ord: &[Id], d: [I; 3], left: &mut i32, none: &HashMap<Id, f32>, v: &mut Vec<I>) -> bool {
        *left -= 1; if range(g, ord, d, none, v).0 > 0.0 { return true } if *left < 0 { return false }
        let k = (0..3).max_by(|&a, &b| (d[a].1 - d[a].0).total_cmp(&(d[b].1 - d[b].0))).unwrap(); let m = (d[k].0 + d[k].1) * 0.5;
        let (mut p, mut q) = (d, d); p[k].1 = m; q[k].0 = m; empty(g, ord, p, left, none, v) && empty(g, ord, q, left, none, v)
    }
    for _ in 0..2 { for k in 0..3 { for side in 0..2 {
        // largest slab at this side that provably holds nothing
        let (mut lo, mut hi) = (0.0, b[k].1 - b[k].0);
        while hi - lo > tol { let m = (lo + hi) * 0.5; let mut d = b; if side == 0 { d[k].1 = d[k].0 + m } else { d[k].0 = d[k].1 - m } if empty(g, &ord, d, &mut 40, &none, &mut v) { lo = m } else { hi = m } }
        if side == 0 { b[k].0 += lo } else { b[k].1 -= lo }
    } } }
    b
}

/// Proven limit on how fast the value can change per unit of movement inside `dom`, checking up to 16 cases of `min(x, 0)`.
pub fn slope(g: &G, root: Id, dom: [I; 3]) -> f32 {
    let ord = g.order(&[root]); let z = g.ops.iter().position(|o| *o == C(0f32.to_bits())).map(|i| i as Id);
    let sw: Vec<(Id, Id)> = ord.iter().filter_map(|&i| if let Min(a, b) = g.ops[i as usize] { (Some(b) == z).then_some((i, a)) } else { None }).take(4).collect();
    let mut worst = 0f32;
    for case in 0..1 << sw.len() {
        let (mut cap, mut zero) = (HashMap::new(), vec![]);
        for (k, &(m, a)) in sw.iter().enumerate() { if case >> k & 1 == 0 { zero.push(m) } else { let mut st = vec![a]; while let Some(i) = st.pop() { cap.insert(i, 0.0); if let Max(p, q) = g.ops[i as usize] { st.push(p); st.push(q) } } } }
        let mut v = vec![]; range(g, &ord, dom, &cap, &mut v);
        let mut d = vec![([0f32; 3], 0f32); g.ops.len()]; // per-axis limit, overall limit
        let n = |a: [f32; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        for &i in &ord { let (x, r) = (|a: Id| d[a as usize], |a: Id| v[a as usize]); let mag = |a: Id| r(a).0.abs().max(r(a).1.abs());
            let mix = |a: Id, ka: f32, b: Id, kb: f32| { let f = |p: f32, q: f32| if q == 0.0 || p == 0.0 { 0.0 } else { p * q }; let e: [f32; 3] = std::array::from_fn(|j| f(x(a).0[j], ka) + f(x(b).0[j], kb)); (e, n(e).min(f(x(a).1, ka) + f(x(b).1, kb))) };
            let q = match g.ops[i as usize] { _ if zero.contains(&i) => ([0.0; 3], 0.0), Var(k) => { let mut e = [0.0; 3]; e[k as usize] = 1.0; (e, 1.0) } C(_) | Round(_) => ([0.0; 3], 0.0),
                Add(a, b) | Sub(a, b) => mix(a, 1.0, b, 1.0), Mul(a, b) => mix(a, mag(b), b, mag(a)),
                Div(a, b) => { let m = r(b).0.abs().min(r(b).1.abs()); let m = if r(b).0 <= 0.0 && r(b).1 >= 0.0 { 0.0 } else { m }; mix(a, 1.0 / m, b, mag(a) / (m * m)) }
                Min(a, b) if r(a).1 <= r(b).0 => x(a), Min(a, b) if r(b).1 <= r(a).0 => x(b), Max(a, b) if r(a).0 >= r(b).1 => x(a), Max(a, b) if r(b).0 >= r(a).1 => x(b),
                Min(a, b) | Max(a, b) => { let e: [f32; 3] = std::array::from_fn(|j| x(a).0[j].max(x(b).0[j])); (e, x(a).1.max(x(b).1)) } Abs(a) => x(a), Sin(a) => x(a), // fact: never steeper than its input
                Sqrt(a) => { // the length of a vector moves no faster than the vector does
                    let (mut st, mut u, mut ok) = (vec![a], vec![], true);
                    while let Some(i) = st.pop() { match g.ops[i as usize] { Add(p, q) => { st.push(p); st.push(q) } Mul(p, q) if p == q => u.push(p), _ => ok = false } }
                    if ok { let col: [f32; 3] = std::array::from_fn(|j| u.iter().map(|&q| x(q).0[j].powi(2)).sum::<f32>().sqrt());
                        let c1 = (0..3).map(|j| u.iter().map(|&q| x(q).0[j]).sum::<f32>()).fold(0.0, f32::max); let r1 = u.iter().map(|&q| x(q).0.iter().sum::<f32>()).fold(0.0, f32::max);
                        (col, n(col).min((c1 * r1).sqrt()).min(u.iter().map(|&q| x(q).1.powi(2)).sum::<f32>().sqrt())) } else { let k = 0.5 / r(a).0.max(0.0).sqrt(); (x(a).0.map(|q| q * k), x(a).1 * k) } } };
            d[i as usize] = q; }
        worst = worst.max(d[root as usize].1);
    }
    worst
}
