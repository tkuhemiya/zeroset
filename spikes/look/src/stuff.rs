//! `gather`: how much there is along a ray, for things with no surface such as smoke, fire and haze. Stuff is a formula
//! for how thick it is at a point and how much light it gives. The answer is the light that arrives and the share of
//! what lies behind that still gets through. Rays skip the stretches where a region program proves there is nothing,
//! and take long steps where the stuff is even and short ones where it isn't.
use crate::{graph::{Op::*, *}, jit::{compile, Code}, plan::Ray, run::{Worker, BATCH, RAYS}};
use std::simd::{cmp::*, num::*, *};
type F = f32x8;
type M = Mask<i32, 8>;
fn s(v: f32) -> F { F::splat(v) }
/// Values stuff may take from outside, the same all along one ray.
pub const ALSO: usize = 24;
/// `also`: those values. In the programs they come after the point. `code` gives thickness and light at a point, `wide`
/// their lowest and highest over a region.
pub struct Stuff { pub also: Vec<Id>, pub name: u128, code: Code, wide: Code }
impl Stuff {
    /// `roots`: thickness and light in terms of P. What doesn't depend on P is worked out before.
    pub fn new(g: &G, roots: [Id; 4], dom: f32, outside: impl Fn(u8) -> bool) -> Result<Stuff, &'static str> {
        let ord = g.order(&roots, true); let mut kind = vec![0u8; g.ops.len()]; // 0 plain number, 1 the same all along a ray, 2 moves
        for &i in &ord { let o = g.ops[i as usize]; let most = o.args().into_iter().flatten().map(|a| kind[a as usize]).max().unwrap_or(0); kind[i as usize] = match o { Var(v) if v >= P => 2, Var(_) => 1, Hit(j, _) => if outside(j) { 1 } else { return Err("a ray can't start inside `gather` yet: use a short `fold` to look towards a lamp") }, Read(..) if most == 2 => return Err("stuff can't read a stored picture at a point along the ray"), Read(..) => 1, _ => most } }
        let mut also = vec![]; let mut o = G::default(); let r = o.copy(g, &roots, true, |o, i| (kind[i as usize] == 1).then(|| { let k = also.iter().position(|a| *a == i).unwrap_or_else(|| { also.push(i); also.len() - 1 }); o.raw(Var(P + 3 + k as u16)) }));
        // only those really used, and in an order that doesn't depend on other formulas
        let mut used = vec![]; for i in o.deep(&r, true) { if let Var(v) = o.ops[i as usize] { if v >= P + 3 { used.push(v) } } } let list: Vec<Id> = used.iter().map(|v| also[(v - P - 3) as usize]).collect(); if list.len() > ALSO { return Err("stuff uses too many values from outside: work them out inside it, from the point") }
        let mut q = G::default(); let r = q.copy(&o, &r, true, |q, i| if let Var(v) = o.ops[i as usize] { used.iter().position(|u| *u == v).map(|k| q.raw(Var(P + 3 + k as u16))) } else { None });
        let mut f = G::default(); let p = f.copy(&q, &r, false, |f, i| if let Var(v) = q.ops[i as usize] { Some(f.raw(Var(v - P))) } else { None }); let (w, b) = crate::region::over(&q, &r, dom, &[]);
        Ok(Stuff { also: list, name: q.full_name(&r, 14), code: compile(&f, &p.iter().enumerate().map(|(k, &i)| (i, k)).collect::<Vec<_>>()), wide: compile(&w, &b.iter().enumerate().flat_map(|(n, b)| [(b[0], 2 * n), (b[1], 2 * n + 1)]).collect::<Vec<_>>()) })
    }
    #[inline(always)]
    fn at(&self, a: &[F; 6], more: &[F; ALSO], t: F) -> [F; 4] { let mut x = [s(0.0); 3 + ALSO]; for k in 0..3 { x[k] = a[k] + a[k + 3] * t } x[3..3 + self.also.len()].copy_from_slice(&more[..self.also.len()]); let mut y = [s(0.0); 4]; unsafe { self.code.run(x.as_ptr() as _, y.as_mut_ptr() as _, std::ptr::null()) } y[0] = y[0].simd_max(s(0.0)); y }
    /// The plain sum over many small steps, for one ray: the meaning that everything else has to match.
    pub fn plain(&self, from: [f32; 3], dir: [f32; 3], far: f32, also: &[f32]) -> [f32; 4] {
        const N: usize = 4096; if !(far > 0.0) { return [0.0, 0.0, 0.0, 1.0] } let a: [F; 6] = std::array::from_fn(|k| s(if k < 3 { from[k] } else { dir[k - 3] })); let mut more = [s(0.0); ALSO]; for (m, v) in more.iter_mut().zip(also) { *m = s(*v) }
        let h = far / N as f32; let mut soak = 0f64; let mut sum = [0f64; 3]; for i in 0..N / 8 { let t = F::from_array(std::array::from_fn(|k| ((i * 8 + k) as f32 + 0.5) * h)); let v = self.at(&a, &more, t); for k in 0..8 { let own = (v[0][k] * h) as f64; let left = (-soak - own * 0.5).exp() * h as f64; soak += own; for c in 0..3 { sum[c] += v[c + 1][k] as f64 * left } } }
        [sum[0] as f32, sum[1] as f32, sum[2] as f32, (-soak).exp() as f32]
    }
}
/// e to the x, for x at or below zero.
#[inline(always)]
fn exp(x: F) -> F { let x = x.simd_max(s(-80.0)) * s(std::f32::consts::LOG2_E); let i = x.round(); let f = (x - i) * s(std::f32::consts::LN_2); let e = s(1.0) + f * (s(1.0) + f * (s(0.5) + f * (s(1.0 / 6.0) + f * (s(1.0 / 24.0) + f * s(1.0 / 120.0))))); e * F::from_bits(((i.cast::<i32>() + i32x8::splat(127)) << i32x8::splat(23)).cast::<u32>()) }
use std::simd::StdFloat;
fn get(w: &Worker, q: usize, n: usize, slot: usize) -> F { F::from_slice(&w.st[(q * n + slot) * 8..]) }
fn put(w: &mut Worker, q: usize, n: usize, slot: usize, v: F) { v.copy_to_slice(&mut w.st[(q * n + slot) * 8..][..8]) }
/// A stretch of a group of rays where there may be something.
struct Stretch { from: f32, to: f32 }
/// Results go to four slots from `r.hits` on: light, then what is left of the light from behind.
pub fn collect(n: usize, r: &Ray, w: &mut Worker, ri: usize, np: usize) {
    let stuff = r.stuff.as_ref().unwrap(); let na = r.also.len(); let slot = |k: usize| if k < 7 { r.args[k] } else { r.also[k - 7] };
    let mut on = [M::splat(false); BATCH]; for q in 0..np { let mut m = get(w, q, n, r.args[6]).simd_gt(s(0.0)); for &(c, y) in &r.active { let v = get(w, q, n, c).to_bits().simd_ne(u32x8::splat(0)); m &= if y { v } else { !v } } on[q] = m; for k in 0..4 { put(w, q, n, r.hits + k, s(if k == 3 { 1.0 } else { 0.0 })) } }
    if w.brute { for q in 0..np { for i in 0..8 { if on[q].test(i) { let x = |k: usize| get(w, q, n, slot(k))[i]; let also: Vec<f32> = (0..na).map(|k| x(7 + k)).collect(); let v = stuff.plain([x(0), x(1), x(2)], [x(3), x(4), x(5)], x(6), &also); for k in 0..4 { w.st[((q * n) + r.hits + k) * 8 + i] = v[k] } } } } return }
    // bounds of everything that goes in, for each set of 8 rays, then for groups of 8 sets
    const NONE: (f32, f32) = (f32::MAX, f32::MIN); let all = 7 + na; let mut groups: Vec<(std::ops::Range<usize>, Vec<(f32, f32)>)> = vec![];
    for b in 0..np.div_ceil(8) { let qs = b * 8..(b * 8 + 8).min(np); let mut sum = vec![NONE; all]; let mut each = vec![]; for q in qs.clone() { if !on[q].any() { continue } let v: Vec<(f32, f32)> = (0..all).map(|k| { let v = get(w, q, n, slot(k)); (on[q].select(v, s(f32::MAX)).reduce_min(), on[q].select(v, s(f32::MIN)).reduce_max()) }).collect(); for (a, b) in sum.iter_mut().zip(&v) { *a = (a.0.min(b.0), a.1.max(b.1)) } each.push((q..q + 1, v)) }
        if each.is_empty() { continue } let wide = |r: std::ops::Range<usize>| r.map(|k| sum[k].1 - sum[k].0).fold(0.0, f32::max); if wide(3..6) > 0.04 || wide(0..3) > 0.3 { groups.extend(each) } else { groups.push((qs, sum)) } }
    let mut found: Vec<Vec<Stretch>> = groups.iter().map(|_| vec![]).collect();
    for (gi, g) in groups.chunks(8).enumerate() {
        let a: Vec<[F; 2]> = (0..all).map(|k| [F::from_array(std::array::from_fn(|i| g.get(i).map_or(0.0, |g| g.1[k].0))), F::from_array(std::array::from_fn(|i| g.get(i).map_or(0.0, |g| g.1[k].1)))]).collect();
        let far = a[6][1]; let mut go = M::from_bitmask((1u64 << g.len()) - 1); let mut t = s(0.0); let fine = far * s(1.0 / 64.0); let mut h = far * s(0.125); let mut x = [s(0.0); 12 + 2 * ALSO]; for k in 0..3 { x[6 + 2 * k] = a[k + 3][0]; x[7 + 2 * k] = a[k + 3][1] } for k in 0..na { x[12 + 2 * k] = a[7 + k][0]; x[13 + 2 * k] = a[7 + k][1] }
        while go.any() { w.steps[RAYS + ri] += 1; w.evals[RAYS + ri] += 1; let end = (t + h).simd_min(far); let end = (far - end).simd_lt(fine * s(0.01)).select(far, end);
            for k in 0..3 { x[2 * k] = a[k][0] + (a[k + 3][0] * t).simd_min(a[k + 3][0] * end); x[2 * k + 1] = a[k][1] + (a[k + 3][1] * t).simd_max(a[k + 3][1] * end) }
            let mut y = [s(0.0); 8]; unsafe { stuff.wide.run(x.as_ptr() as _, y.as_mut_ptr() as _, std::ptr::null()) }
            // so thin that it couldn't be seen even if all of the ray were like this
            let mut most = y[1]; for k in 1..4 { most = most.simd_max(y[2 * k + 1]).simd_max(-y[2 * k]) } let none = (most * far).simd_lt(s(2e-4)); let small = h.simd_le(fine * s(1.01)); let take = go & !none & small; let next = go & (none | small);
            for i in 0..8 { if take.test(i) { let v = &mut found[gi * 8 + i]; match v.last_mut() { Some(l) if l.to == t[i] => l.to = end[i], _ => v.push(Stretch { from: t[i], to: end[i] }) } } }
            t = next.select(end, t); h = (go & !none & !small).select(h * s(0.5), (go & none).select(h * s(2.0), h)); go &= !(next & t.simd_ge(far)) } }
    // three points in each step, placed and weighed so that a smooth curve comes out right
    let r15 = 15f32.sqrt(); let at = [s(0.5 - r15 / 10.0), s(0.5), s(0.5 + r15 / 10.0)]; let weigh = [s(5.0 / 18.0), s(8.0 / 18.0), s(5.0 / 18.0)];
    let up_to = [[5.0 / 36.0, 2.0 / 9.0 - r15 / 15.0, 5.0 / 36.0 - r15 / 30.0], [5.0 / 36.0 + r15 / 24.0, 2.0 / 9.0, 5.0 / 36.0 - r15 / 24.0], [5.0 / 36.0 + r15 / 30.0, 2.0 / 9.0 + r15 / 15.0, 5.0 / 36.0]].map(|r| r.map(s));
    for ((qs, _), found) in groups.iter().zip(&found) { for q in qs.clone() { if !on[q].any() || found.is_empty() { continue }
        let a: [F; 6] = std::array::from_fn(|k| get(w, q, n, r.args[k])); let far = get(w, q, n, r.args[6]); let mut more = [s(0.0); ALSO]; for k in 0..na { more[k] = get(w, q, n, r.also[k]) }
        let mut left = s(1.0); let mut sum = [s(0.0); 3]; let fine = far * s(1.0 / 64.0); let mut h = fine; let mut live = on[q];
        for st in found { let end = s(st.to).simd_min(far); let mut t = s(st.from); let mut go = live & t.simd_lt(end); while go.any() {
            w.steps[ri] += 1; w.evals[ri] += 3; let rest = end - t; let last = (h * s(1.001)).simd_ge(rest); let d = last.select(rest, h); let v = at.map(|c| stuff.at(&a, &more, t + d * c));
            let soak: [F; 3] = std::array::from_fn(|i| ((up_to[i][0] * v[0][0] + up_to[i][1] * v[1][0] + up_to[i][2] * v[2][0]) * d).simd_max(s(0.0))); let whole = (weigh[0] * v[0][0] + weigh[1] * v[1][0] + weigh[2] * v[2][0]) * d; let through = soak.map(|v| exp(-v));
            // how far the middle is from the line between the ends says how much a step this long misses
            let half = s(0.5); let bend = |x: F, y: F, z: F| (y - (x + z) * half).abs(); let mut off = bend(v[0][0], v[1][0], v[2][0]) * d; let mut add = [s(0.0); 3]; let mut bright = s(0.05); for c in 0..3 { let e: [F; 3] = std::array::from_fn(|i| v[i][c + 1] * through[i]); add[c] = (weigh[0] * e[0] + weigh[1] * e[1] + weigh[2] * e[2]) * d; bright = bright.simd_max(sum[c]).simd_max(add[c].abs()); off = off.simd_max(bend(e[0], e[1], e[2]) * d / bright) }
            let off = off * left; let allowed = s(w.rough); let good = off.simd_le(allowed) | d.simd_le(fine * s(1.0 / 64.0)); let take = go & good;
            for c in 0..3 { sum[c] = take.select(sum[c] + left * add[c], sum[c]) } left = take.select(left * exp(-whole), left); t = take.select(t + d, t);
            let grow = (allowed / off.simd_max(s(1e-9))).sqrt().simd_clamp(s(0.35), s(2.0)) * s(0.9); let new = (d * grow).simd_min(fine * s(2.0)); h = (go & !(good & last & grow.simd_gt(s(1.0)))).select(new, h); go &= !(take & last) & left.simd_gt(s(1e-3)) } live &= left.simd_gt(s(1e-3)); if !live.any() { break } }
        for c in 0..3 { put(w, q, n, r.hits + c, sum[c]) } put(w, q, n, r.hits + 3, left) } }
}
