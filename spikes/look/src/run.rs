//! Runs a plan over a picture, tile by tile. Rays are followed eight at a time.
use crate::{jit::Code, plan::*};
use std::{simd::{cmp::*, num::*, *}, sync::Arc};
type F = f32x8;
type M = Mask<i32, 8>;
fn s(v: f32) -> F { F::splat(v) }
/// Most pixels handled together: 64 groups of 8.
pub const BATCH: usize = 64;
pub struct Worker { pub st: Vec<f32>, tmp: Vec<f32>, ids: Vec<Vec<[i32; 8]>>, cache: Vec<Vec<(u64, Arc<Code>)>>, pub steps: [u64; 16], pub evals: [u64; 16], pub no_cull: bool, pub time: [u64; 4] }
fn tick() -> u64 { unsafe { std::arch::x86_64::_rdtsc() } }
impl Worker { pub fn new(p: &Plan) -> Worker { Worker { st: vec![0.0; p.slots * 8 * BATCH], tmp: vec![0.0; p.slots * 8], ids: vec![vec![[0; 8]; BATCH]; p.rays.len()], cache: vec![vec![]; p.stages], steps: [0; 16], evals: [0; 16], time: [0; 4], no_cull: std::env::var("NO_CULL").is_ok() } } }
fn get(st: &[f32], p: usize, n: usize, slot: usize) -> F { F::from_slice(&st[(p * n + slot) * 8..]) }
fn put(st: &mut [f32], p: usize, n: usize, slot: usize, v: F) { v.copy_to_slice(&mut st[(p * n + slot) * 8..][..8]) }
fn mask(st: &[f32], p: usize, n: usize, slot: usize) -> M { get(st, p, n, slot).to_bits().cast::<i32>().simd_ne(i32x8::splat(0)) }

/// Positions are in slots 0 and 1; results land in the plan's root slots.
pub fn batch(p: &Plan, shapes: &[Shape], pics: &[*const f32], w: &mut Worker, np: usize) {
    let n = p.slots;
    for stage in 0..p.stages { let t0 = tick();
        for (ri, r) in p.rays.iter().enumerate().filter(|(_, r)| r.level + 1 == stage && !r.outs.is_empty()) { for q in 0..np {
            let hit = mask(&w.st, q, n, r.hits + 1); let mut left = hit.to_bitmask(); let ids = w.ids[ri][q];
            while left != 0 { let k = ids[left.trailing_zeros() as usize]; let m = i32x8::from_array(ids).simd_eq(i32x8::splat(k)) & hit; left &= !m.to_bitmask(); let c = p.surface(r, k as usize); let x = w.st[q * n * 8..].as_mut_ptr();
                if m.all() { unsafe { c.run(x, x, pics.as_ptr()) } } else { unsafe { c.run(x, w.tmp.as_mut_ptr(), pics.as_ptr()) } for &(_, sl) in &r.outs { let v = m.select(get(&w.tmp, 0, n, sl), get(&w.st, q, n, sl)); put(&mut w.st, q, n, sl, v) } } } } }
        let t1 = tick(); w.time[0] += t1 - t0;
        for q in 0..np { let mut key = 0; for (k, m) in p.masks[stage].iter().enumerate() { key |= match mask(&w.st, q, n, m.1).to_bitmask() { 0 => 1, 255 => 2, _ => 0u64 } << (2 * k) }
            let c = match w.cache[stage].iter().position(|c| c.0 == key) { Some(i) => i, None => { w.cache[stage].push((key, p.stage(stage, key))); w.cache[stage].len() - 1 } };
            let x = w.st[q * n * 8..].as_mut_ptr(); unsafe { w.cache[stage][c].1.run(x, x, pics.as_ptr()) } }
        w.time[1] += tick() - t1;
        for (ri, r) in p.rays.iter().enumerate().filter(|(_, r)| r.level == stage) { follow(n, r, &shapes[r.shape], w, ri, np) }
    }
}
/// Distance to a part's box: never more than the distance to the part.
#[inline(always)]
fn to_box(q: &Term, x: &[F; 3]) -> F { let mut d = s(0.0); for k in 0..3 { let v = (s(q.lo[k]) - x[k]).simd_max(x[k] - s(q.hi[k])).simd_max(s(0.0)); d += v * v } d.sqrt() }
/// How far can we move without touching this part, and what is its raw value?
/// Skips the formula if its box is already farther than `least`.
/// `care`: values at or above this can be underestimates.
#[inline(always)]
fn reach(q: &Term, bv: &[F; 32], x: &[F; 3], inv: F, least: F, care: F, go: M, evals: &mut u64) -> (F, F) {
    let b = to_box(q, x); let clip = |o: F| ((o * inv).simd_max(b.simd_gt(s(0.0)).select(b, s(f32::MIN))), o);
    if let Some(i) = q.base { return clip(bv[i]) } if !(b.simd_lt(least) & go).any() { return (b, b) } *evals += 1;
    if let Some(g) = &q.gate { let mut o = [s(0.0); 2]; unsafe { g.run(x.as_ptr() as _, o.as_mut_ptr() as _, std::ptr::null()) } if passes(o[0], o[1], care, go) { return clip(o[0]) } }
    let mut o = s(0.0); unsafe { q.code.run(x.as_ptr() as _, &mut o as *mut F as _, std::ptr::null()) } clip(o)
}
#[inline(always)]
fn passes(cheap: F, mask: F, care: F, go: M) -> bool { (mask.to_bits().simd_ne(u32x8::splat(0)) & cheap.simd_ge(care) | !go).all() }
/// Values of all endless parts at once.
#[inline(always)]
fn shared(q: &Shape, x: &[F; 3], bv: &mut [F; 32], care: F, go: M, evals: &mut u64) {
    let Some(c) = &q.base else { return }; *evals += 1; unsafe { c.run(x.as_ptr() as _, bv.as_mut_ptr() as _, std::ptr::null()) }
    for g in &q.groups { if passes(bv[g.cheap], bv[g.mask], care, go) { for &k in &g.slots { bv[k] = bv[g.cheap] } } else { *evals += 1; unsafe { g.code.run(x.as_ptr() as _, bv.as_mut_ptr() as _, std::ptr::null()) } } }
}
fn follow(n: usize, r: &Ray, shape: &Shape, w: &mut Worker, ri: usize, np: usize) {
    let terms = &shape.terms; let mut bv = [s(0.0); 32]; let t0 = tick(); let nb = np.div_ceil(8); let mut on = [M::splat(false); BATCH]; for q in 0..np { let mut m = M::splat(true); for &(c, y) in &r.active { let v = mask(&w.st, q, n, c); m &= if y { v } else { !v } } on[q] = m }
    // one cone around each group of 64 rays: finds where they can start, and which parts they can touch
    let mut cone = [[0f32; 8]; 10]; let mut live = 0u8;
    for b in 0..nb { let qs = b * 8..(b * 8 + 8).min(np); let (mut c, mut k) = ([0f32; 6], 0.0); for q in qs.clone() { if !on[q].any() { continue } let z = on[q]; k += on[q].to_bitmask().count_ones() as f32; for a in 0..6 { c[a] += z.select(get(&w.st, q, n, r.args[a]), s(0.0)).reduce_sum() } }
        if k == 0.0 { continue } live |= 1 << b; for a in 0..6 { c[a] /= k; cone[a][b] = c[a] } let mut far = [0f32; 4];
        for q in qs { if !on[q].any() { continue } let v: [F; 6] = std::array::from_fn(|a| get(&w.st, q, n, r.args[a]) - s(c[a])); let len = |a: usize| (v[a] * v[a] + v[a + 1] * v[a + 1] + v[a + 2] * v[a + 2]).sqrt(); for (i, x) in [len(0), len(3), get(&w.st, q, n, r.args[6]), get(&w.st, q, n, r.args[7])].into_iter().enumerate() { far[i] = far[i].max(on[q].select(x, s(0.0)).reduce_max()) } }
        for i in 0..4 { cone[6 + i][b] = far[i] } }
    let mut flags = vec![0u8; terms.len()]; let mut start = s(0.0);
    let c = cone.map(F::from_array); let mut go = M::from_bitmask(live as u64) & c[6].simd_lt(s(1.5)); let wide = M::from_bitmask(live as u64) & !go; for f in &mut flags { *f |= wide.to_bitmask() as u8 }
    let (mut t, mut fresh) = (s(0.0), go); let mut e = vec![s(0.0); terms.len()];
    for it in 0..200 { if !go.any() { break } if it == 199 { for f in &mut flags { *f |= go.to_bitmask() as u8 } }
        let x = [c[0] + c[3] * t, c[1] + c[4] * t, c[2] + c[5] * t]; let mut least = s(f32::MAX); shared(shape, &x, &mut bv, s(0.0), go, &mut w.evals[ri]); for (k, q) in terms.iter().enumerate() { e[k] = reach(q, &bv, &x, s(q.inv), least, s(0.0), go, &mut w.evals[ri]).0; least = least.simd_min(e[k]) }
        let rad = c[6] + c[7] * t; let clear = (least - rad - c[9] * t) / (s(1.0) + c[7] + c[9]); let step = (clear * s(0.98)).simd_max(rad * s(0.4) + t * s(0.004) + s(0.01));
        start = fresh.select(t + clear.simd_max(s(0.0)) * s(0.98), start); fresh &= clear.simd_gt(s(0.0)) & step.simd_eq(clear * s(0.98));
        let end = t + step; let reach = step + c[6] + c[7] * end + c[9] * end + s(0.002) + end * s(0.001); for (k, f) in flags.iter_mut().enumerate() { *f |= (e[k].simd_lt(reach) & go).to_bitmask() as u8 }
        t = go.select(end, t); go &= t.simd_lt(c[8]) & least.simd_gt(-rad - s(0.05)) }
    let t1 = tick(); w.time[2] += t1 - t0;
    if w.no_cull { flags.fill(255); start = s(0.0) }
    let start = start.to_array(); let mut list: Vec<usize> = vec![]; let mut along = vec![s(0.0); terms.len()];
    for q in 0..np { let b = q / 8; if q % 8 == 0 { list.clear(); list.extend((0..terms.len()).filter(|&k| flags[k] >> b & 1 == 1)) }
        let a: [F; 8] = std::array::from_fn(|k| get(&w.st, q, n, r.args[k])); let (far, soft) = (a[6], a[7]); let mut go = on[q]; let mut t = s(if r.has_soft && start[b] < far.reduce_max() { 0.0 } else { start[b] }); let mut hit = M::splat(false); let mut near = s(1.0); let mut id = i32x8::splat(0);
        go &= t.simd_lt(far); if list.is_empty() { go = M::splat(false) }
        // a ray only meets a formula's steepness in its own direction
        for (i, &k) in list.iter().enumerate() { let x = terms[k].axes; along[i] = s(1.0) / (a[3].abs() * s(x[0]) + a[4].abs() * s(x[1]) + a[5].abs() * s(x[2])).simd_min(s(terms[k].steep)).simd_max(s(1e-4)) }
        let based = list.iter().any(|&k| terms[k].base.is_some());
        for it in 0..300 { if !go.any() { break } w.steps[ri] += 1;
            let x = [a[0] + a[3] * t, a[1] + a[4] * t, a[2] + a[5] * t]; let care = t * soft; if based { shared(shape, &x, &mut bv, care, go, &mut w.evals[ri]) } let (mut least, mut raw, mut who) = (s(f32::MAX), s(f32::MAX), i32x8::splat(0));
            for (i, &k) in list.iter().enumerate() { let (v, o) = reach(&terms[k], &bv, &x, along[i], if r.has_soft { least.simd_max(raw.simd_min(care)) } else { least }, care, go, &mut w.evals[ri]); let m = v.simd_lt(least); least = m.select(v, least); who = m.select(i32x8::splat(k as i32), who); if !terms[k].guide { raw = raw.simd_min(o) } }
            if r.has_soft { near = go.select(near.simd_min((raw / (t * soft + s(1e-5))).simd_max(s(0.0))), near) }
            let h = go & least.simd_lt(t * s(0.0004) + s(0.0002)); hit |= h; id = h.select(who, id); go &= !h;
            // rays that ask for closeness sample at the same distances everywhere, so it varies smoothly
            if r.has_soft { let end = t.simd_ge(far * s(0.9999)); t = go.select((t + least).simd_min(t * s(1.25) + s(0.02)).simd_min(far), t); go &= !end }
            else { t = go.select(t + least, t); go &= t.simd_lt(far) } }
        hit &= t.simd_lt(far); t = hit.select(t, far); w.ids[ri][q] = id.to_array(); put(&mut w.st, q, n, r.hits, t); put(&mut w.st, q, n, r.hits + 1, hit.select(F::from_bits(u32x8::splat(u32::MAX)), s(0.0))); put(&mut w.st, q, n, r.hits + 2, near.simd_min(s(1.0))) }
    w.time[3] += tick() - t1;
}
