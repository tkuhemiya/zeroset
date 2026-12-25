//! Turns a formula into one that answers for a whole region at once: the lowest and highest value
//! anywhere inside, and the fastest it can fall along a ray. The result is ordinary arithmetic, so
//! the same compiler turns it into machine code.
use crate::store::HashSet;
use crate::graph::{Op::*, *};
/// Value range `lo..hi`, range of the rate of change along the ray `dl..dh`, and whether it can jump.
/// For yes/no values `lo` is "certainly" and `hi` is "possibly".
#[derive(Clone, Copy)]
struct R { lo: Id, hi: Id, dl: Id, dh: Id, jump: Id }
struct B { o: G, zero: Id, no: Id }
impl B {
    fn min(&mut self, a: Id, b: Id) -> Id { self.o.op(Min(a, b)) }
    fn max(&mut self, a: Id, b: Id) -> Id { self.o.op(Max(a, b)) }
    fn sel(&mut self, c: Id, a: Id, b: Id) -> Id { self.o.op(Sel(c, a, b)) }
    fn lt(&mut self, a: Id, b: Id) -> Id { self.o.op(Lt(a, b)) }
    fn or(&mut self, a: Id, b: Id) -> Id { self.o.op(Or(a, b)) }
    fn neg(&mut self, a: Id) -> Id { let z = self.zero; self.o.op(Sub(z, a)) }
    /// Largest size either end can have.
    fn size(&mut self, a: (Id, Id)) -> Id { let n = self.neg(a.0); self.max(n, a.1) }
    fn mul(&mut self, a: (Id, Id), b: (Id, Id), a_pos: bool, b_pos: bool) -> (Id, Id) {
        if a.0 == a.1 && self.o.val(a.0).is_some() && !(b.0 == b.1 && self.o.val(b.0).is_some()) { return self.mul(b, a, b_pos, a_pos) }
        if b.0 == b.1 { let (p, q) = (self.o.mul(a.0, b.0), self.o.mul(a.1, b.0)); return match self.o.val(b.0) { Some(c) if c >= 0.0 => (p, q), Some(_) => (q, p), None if b_pos => (p, q), None => (self.min(p, q), self.max(p, q)) } }
        if a_pos && b_pos { return (self.o.mul(a.0, b.0), self.o.mul(a.1, b.1)) } if b_pos { return self.mul(b, a, true, false) }
        if a_pos { let (p, q, r, s) = (self.o.mul(a.0, b.0), self.o.mul(a.1, b.0), self.o.mul(a.0, b.1), self.o.mul(a.1, b.1)); return (self.min(p, q), self.max(r, s)) }
        let (p, q, r, s) = (self.o.mul(a.0, b.0), self.o.mul(a.1, b.0), self.o.mul(a.0, b.1), self.o.mul(a.1, b.1)); let (l1, l2, h1, h2) = (self.min(p, q), self.min(r, s), self.max(p, q), self.max(r, s)); (self.min(l1, l2), self.max(h1, h2))
    }
    fn add(&mut self, a: (Id, Id), b: (Id, Id)) -> (Id, Id) { (self.o.add(a.0, b.0), self.o.add(a.1, b.1)) }
    fn sub(&mut self, a: (Id, Id), b: (Id, Id)) -> (Id, Id) { (self.o.sub(a.0, b.1), self.o.sub(a.1, b.0)) }
    /// Length of the largest vector with these component ranges.
    fn norm(&mut self, v: &[(Id, Id)], largest: bool) -> Id { let mut s = None; for &x in v { let m = self.size(x); let q = if largest { m } else { self.o.mul(m, m) }; s = Some(match s { None => q, Some(s) => if largest { self.max(s, q) } else { self.o.add(s, q) } }) } let s = s.unwrap(); if largest { s } else { self.o.op(Sqrt(s)) } }
}
/// Inputs: x, y, z ranges as (low, high) pairs in slots 0-5, direction ranges in slots 6-11.
/// Each root gives five results: lowest, highest, lowest and highest rate of change, and a jump mask.
/// `walls` are roundings to split at: slots 12.. hold two yes/no values for each, "only the side below" and
/// "only the side above". With a side chosen, a region that crosses one wall no longer jumps there.
pub fn over(g: &G, roots: &[Id], dom: f32, walls: &[Id]) -> (G, Vec<[Id; 5]>) {
    let ord = g.order(roots, true); let v = crate::facts::ranges(g, &ord, dom); let pos = |i: Id| v[i as usize].0 >= 0.0;
    let mut o = G::default(); let zero = o.c(0.0); let no = o.yes(false); let mut b = B { o, zero, no };
    let mut m = vec![R { lo: 0, hi: 0, dl: 0, dh: 0, jump: 0 }; g.ops.len()]; let mut big = vec![(0f64, 0f64); g.ops.len()];
    for i in ord { let x = |a: Id| m[a as usize]; let val = |r: R| (r.lo, r.hi); let rate = |r: R| (r.dl, r.dh);
        let q = g.ops[i as usize]; let mut jump = b.no; for a in q.args().into_iter().flatten() { let j = x(a).jump; jump = b.or(jump, j) }
        let mk = |v: (Id, Id), d: (Id, Id), jump: Id| R { lo: v.0, hi: v.1, dl: d.0, dh: d.1, jump }; let flat = (b.zero, b.zero);
        m[i as usize] = match q {
            // a value from outside, the same all along each ray
            Var(k) if k >= P + 3 => { let k = 12 + (k - P - 3) * 2; let (l, h) = (b.o.raw(Var(k)), b.o.raw(Var(k + 1))); mk((l, h), flat, no) }
            Var(k) => { let k = (k - P) * 2; let mut r = |n: u16| b.o.raw(Var(n)); mk((r(k), r(k + 1)), (r(6 + k), r(7 + k)), no) }
            C(c) => { let c = b.o.raw(C(c)); mk((c, c), flat, no) }
            Add(p, q) => { let (p, q) = (x(p), x(q)); mk(b.add(val(p), val(q)), b.add(rate(p), rate(q)), jump) }
            // what is left after rounding: exact inside one cell, the full span across several
            Sub(p, q) if matches!(g.ops[q as usize], Floor(a) | Round(a) if a == p) => { let (a, f) = (x(p), x(q)); let (l, h) = if let Floor(_) = g.ops[q as usize] { (0.0, 1.0) } else { (-0.5, 0.5) }; let (l, h) = (b.o.c(l), b.o.c(h)); let c = b.lt(f.lo, f.hi); let (u, w) = (b.o.sub(a.lo, f.lo), b.o.sub(a.hi, f.lo)); let (u, w) = (b.max(u, l), b.min(w, h)); mk((b.sel(c, l, u), b.sel(c, h, w)), rate(a), jump) }
            Sub(p, q) => { let (p, q) = (x(p), x(q)); mk(b.sub(val(p), val(q)), b.sub(rate(p), rate(q)), jump) }
            Mul(p, q) if p == q => { let a = x(p); let n = b.neg(a.hi); let k = b.max(a.lo, n); let k = b.max(k, b.zero); let s = b.size(val(a)); let d = b.mul(val(a), rate(a), pos(p), false); let d = (b.o.add(d.0, d.0), b.o.add(d.1, d.1)); mk((b.o.mul(k, k), b.o.mul(s, s)), d, jump) }
            Mul(p, q) => { let (a, c) = (x(p), x(q)); let v = b.mul(val(a), val(c), pos(p), pos(q)); let d1 = b.mul(val(a), rate(c), pos(p), false); let d2 = b.mul(val(c), rate(a), pos(q), false); mk(v, b.add(d1, d2), jump) }
            Div(p, q) => { let (a, c) = (x(p), x(q)); let big = b.o.c(1e20); let nbig = b.o.c(-1e20); let one = b.o.c(1.0); let z = b.zero; let bad = { let m = b.o.mul(c.lo, c.hi); let k = b.lt(z, m); b.o.op(Not(k)) }; let (l, h) = (b.o.op(Div(one, c.hi)), b.o.op(Div(one, c.lo))); let inv = (b.sel(bad, nbig, l), b.sel(bad, big, h));
                let v = b.mul(val(a), inv, pos(p), pos(q)); let t = b.mul(v, rate(c), pos(i), false); let n = b.sub(rate(a), t); mk(v, b.mul(n, inv, false, pos(q)), jump) }
            Min(p, q) | Max(p, q) => { let lo = matches!(g.ops[i as usize], Min(..)); let (a, c) = (x(p), x(q)); let v = if lo { (b.min(a.lo, c.lo), b.min(a.hi, c.hi)) } else { (b.max(a.lo, c.lo), b.max(a.hi, c.hi)) };
                let (oa, oc) = if lo { (b.lt(a.hi, c.lo), b.lt(c.hi, a.lo)) } else { (b.lt(c.hi, a.lo), b.lt(a.hi, c.lo)) }; let (l, h) = (b.min(a.dl, c.dl), b.max(a.dh, c.dh)); let (l, h) = (b.sel(oc, c.dl, l), b.sel(oc, c.dh, h)); let d = (b.sel(oa, a.dl, l), b.sel(oa, a.dh, h));
                let jm = b.sel(oc, c.jump, jump); let jm = b.sel(oa, a.jump, jm); mk(v, d, jm) }
            Abs(p) => { let a = x(p); let n = b.neg(a.hi); let k = b.max(a.lo, n); let k = b.max(k, b.zero); let s = b.size(val(a)); let z = b.zero; let (below, above) = (b.lt(a.lo, z), b.lt(z, a.hi)); let (nl, nh) = (b.neg(a.dh), b.neg(a.dl)); let (l, h) = (b.min(a.dl, nl), b.max(a.dh, nh)); let (l, h) = (b.sel(above, l, nl), b.sel(above, h, nh)); mk((k, s), (b.sel(below, l, a.dl), b.sel(below, h, a.dh)), jump) }
            Sqrt(p) => { let a = x(p); let v = (b.o.op(Sqrt(a.lo)), b.o.op(Sqrt(a.hi))); let tiny = b.o.c(1e-9); let half = b.o.c(0.5); let k = { let l = b.max(v.0, tiny); let h = b.max(v.1, tiny); (b.o.op(Div(half, h)), b.o.op(Div(half, l))) }; let (p1, p2, p3, p4) = (b.o.mul(a.dl, k.0), b.o.mul(a.dl, k.1), b.o.mul(a.dh, k.0), b.o.mul(a.dh, k.1)); let mut d = (b.min(p1, p2), b.max(p3, p4));
                // a vector's length changes no faster than the vector does
                let (mut st, mut u, mut ok) = (vec![p], vec![], true); while let Some(i) = st.pop() { match g.ops[i as usize] { Add(p, q) => { st.push(p); st.push(q) } Mul(p, q) if p == q => u.push(rate(x(p))), _ => ok = false } }
                if ok { let n = b.norm(&u, false); let l = b.neg(n); d = (b.max(d.0, l), b.min(d.1, n)) } mk(v, d, jump) }
            Floor(p) | Round(p) => { let a = x(p); let f = |b: &mut B, v: Id| b.o.op(if let Floor(_) = g.ops[i as usize] { Floor(v) } else { Round(v) }); let v = (f(&mut b, a.lo), f(&mut b, a.hi)); let c = b.lt(v.0, v.1);
                if let Some(n) = walls.iter().position(|w| *w == i) { let (below, above) = (b.o.raw(Var(12 + 2 * n as u16)), b.o.raw(Var(13 + 2 * n as u16))); let one = b.o.c(1.0); let next = b.o.add(v.0, one); let far = b.lt(next, v.1); let any = b.or(below, above); let c = b.sel(any, far, c); let (lo, hi) = (b.sel(above, v.1, v.0), b.sel(below, v.0, v.1)); /* more than one wall: the cells between count too */ mk((b.sel(far, v.0, lo), b.sel(far, v.1, hi)), flat, b.or(jump, c)) } else { mk(v, flat, b.or(jump, c)) } }
            Known(k, p) => { let t = &g.facts[k as usize]; let mut r = x(p); if t.low.is_finite() { let c = b.o.c(t.low); r.lo = b.max(r.lo, c); r.hi = b.max(r.hi, c) } if t.high.is_finite() { let c = b.o.c(t.high); r.hi = b.min(r.hi, c); r.lo = b.min(r.lo, c) }
                // a steepness fact also promises there are no jumps, unless an input jumps
                if t.steep.is_finite() { let ins: Vec<(Id, Id)> = t.inputs.iter().map(|&a| rate(x(a))).collect(); let n = b.norm(&ins, t.average); let s = b.o.c(t.steep); let n = b.o.mul(n, s); let l = b.neg(n); let (dl, dh) = (b.max(r.dl, l), b.min(r.dh, n)); r.dl = b.sel(r.jump, l, dl); r.dh = b.sel(r.jump, n, dh); let mut j = b.no; for &a in &t.inputs { let q = x(a).jump; j = b.or(j, q) } r.jump = j } r }
            Lt(p, q) => { let (a, c) = (x(p), x(q)); mk((b.lt(a.hi, c.lo), b.lt(a.lo, c.hi)), flat, no) }
            And(p, q) => { let (a, c) = (x(p), x(q)); mk((b.o.op(And(a.lo, c.lo)), b.o.op(And(a.hi, c.hi))), flat, no) } Or(p, q) => { let (a, c) = (x(p), x(q)); mk((b.o.op(Or(a.lo, c.lo)), b.o.op(Or(a.hi, c.hi))), flat, no) } Not(p) => { let a = x(p); mk((b.o.op(Not(a.hi)), b.o.op(Not(a.lo))), flat, no) }
            Sel(c, p, q) => { let (c, a, e) = (x(c), x(p), x(q)); let mut pick = |f: fn(&mut B, Id, Id) -> Id, u: Id, w: Id| { let h = f(&mut b, u, w); let h = b.sel(c.hi, h, w); b.sel(c.lo, u, h) }; let v = (pick(B::min, a.lo, e.lo), pick(B::max, a.hi, e.hi)); let d = (pick(B::min, a.dl, e.dl), pick(B::max, a.dh, e.dh)); let j = pick(|b, _, _| b.o.yes(true), a.jump, e.jump); mk(v, d, j) }
            Hit(..) | Read(..) => unreachable!("shapes can't depend on rays or pictures"),
        };
        // Bounds that grow past what a number can hold turn into "not a number" further on, and a later
        // min or max then quietly drops that. Worked out here, once: only what could get there is held back.
        let (a, d) = { let y = |a: Id| big[a as usize]; 
            let least = |a: Id| { let (l, h) = v[a as usize]; if l <= 0.0 && h >= 0.0 { 1e-20 } else { l.abs().min(h.abs()) as f64 } };
            match q { Var(k) if k >= P + 3 => (1e6, 0.0), Var(_) => (dom as f64 * 2.0, 1.1), C(c) => (f32::from_bits(c).abs() as f64, 0.0), Add(p, q) | Sub(p, q) => (y(p).0 + y(q).0, y(p).1 + y(q).1), Mul(p, q) => (y(p).0 * y(q).0, y(p).0 * y(q).1 + y(q).0 * y(p).1),
                Div(p, q) => { let k = 1.0 / least(q); (y(p).0 * k, (y(p).1 + y(p).0 * k * y(q).1) * k) } Sqrt(p) => (y(p).0.sqrt(), { let (mut st, mut u) = (vec![p], Some(0.0)); while let Some(i) = st.pop() { match g.ops[i as usize] { Add(p, q) => { st.push(p); st.push(q) } Mul(p, q) if p == q => u = u.map(|u| u + y(p).1 * y(p).1), _ => u = None } } u.map_or(y(p).1 * 5e8, f64::sqrt) }),
                Min(p, q) | Max(p, q) => (y(p).0.max(y(q).0), y(p).1.max(y(q).1)), Abs(p) => y(p), Floor(p) | Round(p) => (y(p).0 + 1.0, 0.0), Sel(_, p, q) => (y(p).0.max(y(q).0), y(p).1.max(y(q).1)), Known(_, p) => y(p), _ => (0.0, 0.0) } };
        let (a, d) = (if a.is_nan() { f64::INFINITY } else { a }, if d.is_nan() { f64::INFINITY } else { d }); let most = 1e18; let r = m[i as usize];
        if a > most { let (l, h) = (b.o.c(-1e18), b.o.c(1e18)); m[i as usize].lo = b.max(r.lo, l); m[i as usize].hi = b.min(r.hi, h) } if d > most { let (l, h) = (b.o.c(-1e18), b.o.c(1e18)); m[i as usize].dl = b.max(r.dl, l); m[i as usize].dh = b.min(r.dh, h) } big[i as usize] = (a.min(most), d.min(most)); }
    let r = roots.iter().map(|&r| { let r = m[r as usize]; [r.lo, r.hi, r.dl, r.dh, r.jump] }).collect(); (b.o, r)
}
/// Roundings that can make the value jump: those not under a promise of steepness.
pub fn walls(g: &G, root: Id) -> Vec<Id> {
    let (mut st, mut seen, mut out) = (vec![root], HashSet::default(), vec![]);
    while let Some(i) = st.pop() { if !seen.insert(i) { continue } match g.ops[i as usize] { Known(k, _) if g.facts[k as usize].steep.is_finite() => st.extend(&g.facts[k as usize].inputs), o => { if let Floor(_) | Round(_) = o { out.push(i) } st.extend(o.args().into_iter().flatten()) } } }
    // a rounding of something that itself only changes at another wall (a cell's random number) isn't one
    out.retain(|&i| { let mut st: Vec<Id> = g.ops[i as usize].args().into_iter().flatten().collect(); while let Some(k) = st.pop() { match g.ops[k as usize] { Var(_) => return true, Floor(_) | Round(_) => {} o => st.extend(o.args().into_iter().flatten()) } } false });
    out.sort(); out
}
/// How far along a ray until one of these roundings changes. The ray's direction is in slots 3-5.
pub fn wall_distance(g: &mut G, walls: &[Id]) -> Id {
    let mut least = g.c(1e9); let tiny = g.c(1e-9); let zero = g.c(0.0);
    for &w in walls { let (u, top) = match g.ops[w as usize] { Floor(u) => (u, 1.0), Round(u) => (u, 0.5), _ => unreachable!() }; let d = g.slopes(u); let mut rate = zero; for k in 0..3 { let v = g.raw(Var(P + 3 + k)); let m = g.mul(d[k as usize], v); rate = g.add(rate, m) }
        let v = g.sub(u, w); let up = { let t = g.c(top); g.sub(t, v) }; let down = { let t = g.c(1.0 - top); g.add(v, t) }; let back = g.op(Lt(rate, zero)); let gap = g.op(Sel(back, down, up)); let speed = g.op(Abs(rate)); let speed = g.op(Max(speed, tiny)); let t = g.op(Div(gap, speed)); least = g.op(Min(least, t)) }
    least
}
/// Try random regions and points inside them. Returns how many values fell outside the promised range,
/// how many fell faster than promised, and how many regions were tried.
pub fn check(g: &G, root: Id, near: [(f32, f32); 3]) -> (usize, usize, usize) {
    let (w, q) = over(g, &[root], 200.0, &[]); let wide = crate::jit::compile(&w, &std::array::from_fn::<_, 5, _>(|k| (q[0][k], k)));
    let mut o = G::default(); let r = o.copy(g, &[root], false, |o, i| if let Var(k) = g.ops[i as usize] { Some(o.raw(Var(k - P))) } else { None })[0]; let point = crate::jit::compile(&o, &[(r, 0)]);
    let mut s = 7u32; let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 }; let (mut out, mut fast, mut n, mut bad, mut rate, mut cnt, mut wideness) = (0, 0, 0, 0, 0f64, 0, 0f64);
    for i in 0..4000 { let size = [8.0, 3.0, 1.0, 0.3, 0.05][i % 5]; n += 8; let mut x = [[0f32; 8]; 12]; let mut r = [[0f32; 8]; 5];
        for l in 0..8 { let d: [f32; 3] = std::array::from_fn(|_| rnd() * 2.0 - 1.0); for k in 0..3 { let c = near[k].0 + (near[k].1 - near[k].0) * rnd(); x[2 * k][l] = c; x[2 * k + 1][l] = c + size * rnd(); x[6 + 2 * k][l] = d[k] - 0.02; x[7 + 2 * k][l] = d[k] + 0.02 } }
        unsafe { wide.run(x.as_ptr() as _, r.as_mut_ptr() as _, std::ptr::null()) }
        for _ in 0..8 { let u: [[f32; 8]; 3] = std::array::from_fn(|_| std::array::from_fn(|_| rnd())); let mut p = [[0f32; 8]; 3]; let mut e = [[0f32; 8]; 3]; let h = 2e-3; for k in 0..3 { for l in 0..8 { p[k][l] = x[2 * k][l] + (x[2 * k + 1][l] - x[2 * k][l]) * u[k][l]; e[k][l] = p[k][l] + (x[6 + 2 * k][l] + 0.02) * h } } let (mut a, mut b) = ([0f32; 8], [0f32; 8]); unsafe { point.run(p.as_ptr() as _, a.as_mut_ptr(), std::ptr::null()); point.run(e.as_ptr() as _, b.as_mut_ptr(), std::ptr::null()) }
            for l in 0..8 { if (0..4).any(|k| r[k][l].is_nan()) { bad += 1 } if r[4][l].to_bits() == 0 { rate += (-r[2][l]).max(0.0) as f64; cnt += 1 } wideness += (r[1][l] - r[0][l]) as f64; if a[l] < r[0][l] - 1e-3 || a[l] > r[1][l] + 1e-3 { out += 1 } let inside = (0..3).all(|k| e[k][l] <= x[2 * k + 1][l] && e[k][l] >= x[2 * k][l]); if inside && r[4][l].to_bits() == 0 && (b[l] - a[l]) / h < r[2][l] - 0.05 { fast += 1 } } } }
    println!("  invalid {bad}, jumps {:.0}%, mean rate {:.2}, mean width {:.2}", 100.0 - cnt as f64 * 100.0 / (n * 8) as f64, rate / cnt as f64, wideness / (n * 8) as f64); (out, fast, n * 8)
}
