//! What can be proven about a formula: the range of its values and how steep it can get.
use crate::graph::{Op::*, *};
use std::collections::HashMap;
type I = (f32, f32);
fn mul(a: I, b: I) -> I { let v = [a.0 * b.0, a.0 * b.1, a.1 * b.0, a.1 * b.1].map(|x| if x.is_nan() { 0.0 } else { x }); (v.iter().copied().fold(f32::MAX, f32::min), v.iter().copied().fold(f32::MIN, f32::max)) }
fn range(g: &G, ord: &[Id], dom: [I; 3], cap: &HashMap<Id, f32>, v: &mut Vec<I>) {
    v.clear(); v.resize(g.ops.len(), (0.0, 0.0));
    for &i in ord { let x = |a: Id| v[a as usize];
        let mut r = match g.ops[i as usize] {
            Var(k) => dom[(k - P) as usize], C(b) => { let c = f32::from_bits(b); (c, c) } Hit(..) | Read(..) | Lt(..) | And(..) | Or(..) | Not(_) => (f32::NEG_INFINITY, f32::INFINITY),
            Sub(a, b) if g.ops[b as usize] == Floor(a) => (0.0, 1.0), Sub(a, b) if g.ops[b as usize] == Round(a) => (-0.5, 0.5),
            Add(a, b) => (x(a).0 + x(b).0, x(a).1 + x(b).1), Sub(a, b) => (x(a).0 - x(b).1, x(a).1 - x(b).0),
            Mul(a, b) if a == b => { let (l, h) = x(a); let (p, q) = (l * l, h * h); (if l <= 0.0 && h >= 0.0 { 0.0 } else { p.min(q) }, p.max(q)) }
            Mul(a, b) => mul(x(a), x(b)), Div(a, b) => { let d = x(b); if d.0 <= 0.0 && d.1 >= 0.0 { (f32::NEG_INFINITY, f32::INFINITY) } else { mul(x(a), (1.0 / d.1, 1.0 / d.0)) } }
            Min(a, b) => (x(a).0.min(x(b).0), x(a).1.min(x(b).1)), Max(a, b) => (x(a).0.max(x(b).0), x(a).1.max(x(b).1)), 
            Sel(c, a, b) => { let mut p = x(a); if let Lt(m, y) = g.ops[c as usize] { if y == a { p.0 = p.0.max(x(m).0) } } (p.0.min(x(b).0), p.1.max(x(b).1)) }
            Abs(a) => { let (l, h) = x(a); if l >= 0.0 { (l, h) } else if h <= 0.0 { (-h, -l) } else { (0.0, h.max(-l)) } }
            Sqrt(a) => (x(a).0.max(0.0).sqrt(), x(a).1.max(0.0).sqrt()), Round(a) => (x(a).0.round(), x(a).1.round()), Floor(a) => (x(a).0.floor(), x(a).1.floor()),
            Known(k, a) => { let t = &g.facts[k as usize]; (x(a).0.max(t.low), x(a).1.min(t.high)) }
        };
        if let Some(&c) = cap.get(&i) { r.1 = r.1.min(c); r.0 = r.0.min(c) }
        v[i as usize] = r }
}
/// Proven limits on how much the value changes per unit of movement within `dom` of the origin:
/// in any direction, and along each axis.
pub fn steep(g: &G, root: Id, dom: f32) -> (f32, [f32; 3]) {
    let ord = g.order(&[root], true); let z = g.ops.iter().position(|o| *o == C(0)).map(|i| i as Id);
    let sw: Vec<(Id, Id)> = ord.iter().filter_map(|&i| if let Min(a, b) = g.ops[i as usize] { (Some(b) == z).then_some((i, a)) } else { None }).take(4).collect();
    let mut worst = (0f32, [0f32; 3]); let mut v = vec![];
    for case in 0..1 << sw.len() {
        let (mut cap, mut zero) = (HashMap::new(), vec![]);
        for (k, &(m, a)) in sw.iter().enumerate() { if case >> k & 1 == 0 { zero.push(m) } else { let mut st = vec![a]; while let Some(i) = st.pop() { cap.insert(i, 0.0); if let Max(p, q) = g.ops[i as usize] { st.push(p); st.push(q) } } } }
        range(g, &ord, [(-dom, dom); 3], &cap, &mut v);
        let mut d = vec![([0f32; 3], 0f32); g.ops.len()]; let n = |a: [f32; 3]| (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        for &i in &ord { let (x, r) = (|a: Id| d[a as usize], |a: Id| v[a as usize]); let mag = |a: Id| r(a).0.abs().max(r(a).1.abs());
            let mix = |a: Id, ka: f32, b: Id, kb: f32| { let f = |p: f32, q: f32| if q == 0.0 || p == 0.0 { 0.0 } else { p * q }; let e: [f32; 3] = std::array::from_fn(|j| f(x(a).0[j], ka) + f(x(b).0[j], kb)); (e, n(e).min(f(x(a).1, ka) + f(x(b).1, kb))) };
            let max = |a: Id, b: Id| { let e: [f32; 3] = std::array::from_fn(|j| x(a).0[j].max(x(b).0[j])); (e, x(a).1.max(x(b).1)) };
            // a vector's length moves no faster than the vector does
            let vector = |u: &[Id]| { let col: [f32; 3] = std::array::from_fn(|j| u.iter().map(|&q| x(q).0[j].powi(2)).sum::<f32>().sqrt());
                let c1 = (0..3).map(|j| u.iter().map(|&q| x(q).0[j]).sum::<f32>()).fold(0.0, f32::max); let r1 = u.iter().map(|&q| x(q).0.iter().sum::<f32>()).fold(0.0, f32::max);
                (col, n(col).min((c1 * r1).sqrt()).min(u.iter().map(|&q| x(q).1.powi(2)).sum::<f32>().sqrt())) };
            d[i as usize] = match g.ops[i as usize] { _ if zero.contains(&i) => ([0.0; 3], 0.0), Var(k) => { let mut e = [0.0; 3]; e[(k - P) as usize] = 1.0; (e, 1.0) }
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
        let r = d[root as usize]; worst.0 = worst.0.max(r.1); for k in 0..3 { worst.1[k] = worst.1[k].max(r.0[k]) }
    }
    worst
}

/// Smallest box, to about `tol`, that can hold the solid part. Sides it can't close stay at `dom`.
/// None if the formula never reaches zero at all.
pub fn bounds(g: &G, root: Id, dom: f32, tol: f32) -> Option<[I; 3]> {
    let ord = g.order(&[root], true); let (none, mut v) = (HashMap::new(), vec![]); let mut b = [(-dom, dom); 3];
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
