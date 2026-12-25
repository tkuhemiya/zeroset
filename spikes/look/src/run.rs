//! Runs a plan over a picture, tile by tile. Rays are followed eight at a time.
use crate::{jit::Code, plan::*};
use std::{simd::{cmp::*, num::*, *}, sync::Arc};
type F = f32x8;
type M = Mask<i32, 8>;
fn s(v: f32) -> F { F::splat(v) }
/// Most pixels handled together: 64 groups of 8.
pub const BATCH: usize = 64;
/// Most rays one picture may follow, one after another or side by side. Counters keep the search for
/// where to look apart from the steps along single rays, so there are two for each.
pub const RAYS: usize = 64;
pub struct Worker { pub st: Vec<f32>, tmp: Vec<f32>, pub ids: Vec<Vec<[i32; 8]>>, cache: Vec<Vec<(u64, Arc<Code>)>>, pub steps: [u64; 2 * RAYS], pub evals: [u64; 2 * RAYS], pub no_cull: bool, pub brute: bool, /** How much a step through stuff may miss, as a share of the light. */ pub rough: f32, /** How far off an average may be. */ pub fuzz: f32, /** Workers for averages, one for each kind of ray that is one. */ pub bits: u32, pub even: f32, pub inner: Vec<Option<Box<Worker>>>, pub seed: Vec<[u32; 8]>, /** Inside an average: which try each set of 8 is part of, and the seed of whoever is trying. */ pub which: Vec<usize>, pub base: Vec<[u32; 8]>, /** Notes on rays are wanted. */ pub keep: bool, /** Where rays inside an average went, for each set of 8 outside. */ pub gone: Vec<Vec<crate::snap::Note>>, pub tries: u64, pub lanes: u64, pub time: [u64; 4], pub each: [u64; RAYS], old: Option<u32>, tune: [f32; 7], bend: bool, skip: [bool; BATCH] }
fn tick() -> u64 { unsafe { std::arch::x86_64::_rdtsc() } }
impl Worker {
    /// Which tries averages make depends only on where the pixel is, so a picture comes out the same every time.
    pub fn seeds(&mut self, n: usize, np: usize) { for q in 0..np { for i in 0..8 { self.seed[q][i] = crate::many::mix(self.st[q * n * 8 + i].to_bits(), self.st[(q * n + 1) * 8 + i].to_bits()) } } }
    /// Add up what this worker and those inside it did. `f` gets each worker with the number of its first kind of ray.
    pub fn all(&self, p: &Plan, at: usize, f: &mut dyn FnMut(&Worker, usize)) -> usize { f(self, at); let mut at = at + p.rays.len(); for (r, w) in p.rays.iter().zip(&self.inner) { if let (Some(m), Some(w)) = (&r.many, w) { at = w.all(m, at, f) } } at }
    pub fn new(p: &Plan) -> Worker { Worker { st: vec![0.0; p.slots * 8 * BATCH], tmp: vec![0.0; p.slots * 8], ids: vec![vec![[0; 8]; BATCH]; p.rays.len()], cache: vec![vec![]; p.stages], steps: [0; 2 * RAYS], evals: [0; 2 * RAYS], time: [0; 4], each: [0; RAYS], old: std::env::var("OLD").ok().map(|v| v.parse().unwrap()), tune: { let v = std::env::var("TUNE").unwrap_or("0.4,0.06,0.1,400,2,0.1,0".into()); let v: Vec<f32> = v.split(',').map(|x| x.parse().unwrap()).collect(); [v[0], v[1], v[2], v[3], v[4], v[5], v[6]] }, bend: std::env::var("NO_BEND").is_err() && std::env::var("BRUTE").is_err(), no_cull: std::env::var("NO_CULL").is_ok() || std::env::var("BRUTE").is_ok(), brute: std::env::var("BRUTE").is_ok(), skip: [false; BATCH], rough: std::env::var("ROUGH").map_or(0.03, |v| v.parse().unwrap()), fuzz: std::env::var("FUZZ").map_or(0.03, |v| v.parse().unwrap()), even: std::env::var("EVEN").map_or(8.0, |v| v.parse().unwrap()), bits: std::env::var("BITS").map_or(3, |v| v.parse().unwrap()), inner: p.rays.iter().map(|r| r.many.as_ref().map(|m| { let mut w = Worker::new(m); w.tune[4] = 1e9; w.tune[6] = 1.2; /* tries of one pixel head the same way: always a bundle */ Box::new(w) })).collect(), seed: vec![[0; 8]; BATCH], which: vec![0; BATCH], base: vec![[0; 8]; BATCH], keep: false, gone: vec![vec![crate::snap::NONE; p.flat().len()]; BATCH], tries: 0, lanes: 0 } } }
fn get(st: &[f32], p: usize, n: usize, slot: usize) -> F { F::from_slice(&st[(p * n + slot) * 8..]) }
fn put(st: &mut [f32], p: usize, n: usize, slot: usize, v: F) { v.copy_to_slice(&mut st[(p * n + slot) * 8..][..8]) }
fn mask(st: &[f32], p: usize, n: usize, slot: usize) -> M { get(st, p, n, slot).to_bits().cast::<i32>().simd_ne(i32x8::splat(0)) }

/// Positions are in slots 0 and 1; results land in the plan's root slots.
/// Where answers of rays are kept between runs. `units`: a block, its sets of 8 rays, which kinds of ray may still use
/// their old answers because nothing near them moved, and whether to keep new ones.
pub struct Kept<'a> { pub snap: &'a crate::snap::Snap, pub k: usize, pub more: bool, pub units: &'a [(usize, std::ops::Range<usize>, u64, bool)] }
/// A name for everything that goes into these rays, 0 if none is needed.
fn asked(w: &Worker, n: usize, r: &Ray, qs: std::ops::Range<usize>) -> u64 {
    let (mut a, mut b) = (u32x8::splat(0x9e37_79b9 ^ r.has_soft as u32), u32x8::splat(0x85eb_ca6b)); let mut any = false; let (p1, p2) = (u32x8::splat(0x9e37_79b1), u32x8::splat(0xc2b2_ae35));
    for q in qs { let mut on = M::splat(true); for &(c, y) in &r.active { let v = mask(&w.st, q, n, c); on &= if y { v } else { !v } } any |= on.any(); let m = on.to_simd().cast::<u32>();
        for v in std::iter::once(m).chain(r.args.iter().map(|&s| get(&w.st, q, n, s).to_bits() & m)) { a = (a ^ v) * p1; a ^= a >> u32x8::splat(15); b = (b ^ v) * p2; b ^= b >> u32x8::splat(13) } }
    if !any { return 0 } let mut h = crate::store::Hash::new(21); for v in [a.to_array(), b.to_array()] { for c in v.chunks(2) { h.add(c[0] as u64 | (c[1] as u64) << 32) } } (h.get() as u64).max(1)
}
/// Follow one kind of ray, but only where the last run's answer won't do.
fn rays(n: usize, r: &Ray, shape: &Shape, w: &mut Worker, ri: usize, np: usize, kept: &Kept) {
    let mut names = [0u64; BATCH]; let mut same = [false; BATCH]; w.skip = [false; BATCH]; let mut left = false;
    for (i, (block, qs, ok, _)) in kept.units.iter().enumerate() { names[i] = asked(w, n, r, qs.clone()); let have = kept.snap.have(kept.k, kept.more, *block).is_some_and(|h| *h >> ri & 1 == 1); same[i] = names[i] != 0 && ok >> ri & 1 == 1 && have && *kept.snap.answer(kept.k, kept.more, ri, *block).0 == names[i]; if same[i] { w.skip[qs.clone()].fill(true) } left |= !same[i] }
    if left { trace(n, r, shape, w, ri, np) } w.skip = [false; BATCH];
    for (i, (block, qs, _, keep)) in kept.units.iter().enumerate() { let Some(have) = kept.snap.have(kept.k, kept.more, *block) else { continue }; if names[i] == 0 { if *keep && *have >> ri & 1 == 1 { *have &= !(1 << ri) } continue } if !same[i] && !keep { continue }
        let (name, ids, far, near) = kept.snap.answer(kept.k, kept.more, ri, *block); let at = |q: usize| (q - qs.start) * 8..(q - qs.start) * 8 + 8;
        if same[i] { for q in qs.clone() { let l = at(q); let id = u8x8::from_slice(&ids[l.clone()]); let hit = id.simd_ne(u8x8::splat(255)).cast::<i32>(); put(&mut w.st, q, n, r.hits, F::from_slice(&far[l.clone()])); put(&mut w.st, q, n, r.hits + 1, hit.select(F::from_bits(u32x8::splat(u32::MAX)), s(0.0))); put(&mut w.st, q, n, r.hits + 2, if r.has_soft { F::from_slice(&near[l]) } else { hit.select(s(0.0), s(1.0)) }); w.ids[ri][q] = hit.select(id.cast::<i32>(), i32x8::splat(0)).to_array() } }
        else { *name = names[i]; *have |= 1 << ri; for q in qs.clone() { let l = at(q); get(&w.st, q, n, r.hits).copy_to_slice(&mut far[l.clone()]); if r.has_soft { get(&w.st, q, n, r.hits + 2).copy_to_slice(&mut near[l.clone()]) } let hit = mask(&w.st, q, n, r.hits + 1); hit.select(i32x8::from_array(w.ids[ri][q]), i32x8::splat(255)).cast::<u8>().copy_to_slice(&mut ids[l]) } } }
}
fn trace(n: usize, r: &Ray, shape: &Shape, w: &mut Worker, ri: usize, np: usize) { if w.brute || w.old.map_or(r.has_soft, |o| o >> ri & 1 == 1) { follow(n, r, shape, w, ri, np) } else { chase(n, r, shape, w, ri, np) } }
pub fn batch(p: &Plan, shapes: &[Shape], pics: &[*const f32], w: &mut Worker, np: usize, kept: Option<&Kept>) {
    let n = p.slots;
    // the pixel's own position picks which tries an average makes there
    if let Some(k) = kept { w.keep = !k.units.is_empty() }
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
        for (ri, r) in p.rays.iter().enumerate().filter(|(_, r)| r.level == stage) { let t = tick(); if r.many.is_some() { crate::many::collect(n, r, shapes, pics, w, ri, np) } else if r.stuff.is_some() { crate::stuff::collect(n, r, w, ri, np); w.time[3] += tick() - t } else if let Some(k) = kept { rays(n, r, &shapes[r.shape], w, ri, np, k) } else { trace(n, r, &shapes[r.shape], w, ri, np) } w.each[ri] += tick() - t }
    }
}
/// Distance to a part's box: never more than the distance to the part.
#[inline(always)]
fn to_box(q: &Term, x: &[F; 3]) -> F { let mut d = s(0.0); for k in 0..3 { let v = (s(q.lo[k]) - x[k]).simd_max(x[k] - s(q.hi[k])).simd_max(s(0.0)); d += v * v } d.sqrt() }
/// How far can we move without touching this part, and what is its raw value?
/// Skips the formula if its box is already farther than `least`.
/// `care`: values at or above this can be underestimates.
#[inline(always)]
fn reach(q: &Term, bv: &[F; 64], x: &[F; 3], inv: F, least: F, care: F, go: M, evals: &mut u64) -> (F, F) {
    let b = to_box(q, x); let clip = |o: F| ((o * inv).simd_max(b.simd_gt(s(0.0)).select(b, s(f32::MIN))), o);
    if let Some(i) = q.base { return clip(bv[i]) } if !(b.simd_lt(least) & go).any() { return (b, b) } *evals += 1;
    if let Some(g) = &q.gate { let mut o = [s(0.0); 2]; unsafe { g.run(x.as_ptr() as _, o.as_mut_ptr() as _, std::ptr::null()) } if passes(o[0], o[1], care, go) { return clip(o[0]) } }
    let mut o = s(0.0); unsafe { q.code.run(x.as_ptr() as _, &mut o as *mut F as _, std::ptr::null()) } clip(o)
}
#[inline(always)]
fn passes(cheap: F, mask: F, care: F, go: M) -> bool { (mask.to_bits().simd_ne(u32x8::splat(0)) & cheap.simd_ge(care) | !go).all() }
/// Values of all endless parts at once.
#[inline(always)]
fn shared(q: &Shape, c: &Option<Code>, x: &mut [F], old: &mut [[F; 4]; 4], bv: &mut [F; 64], care: F, go: M, evals: &mut u64) {
    let Some(c) = c else { return }; *evals += 1; unsafe { c.run(x.as_ptr() as _, bv.as_mut_ptr() as _, std::ptr::null()) }
    for (g, old) in q.groups.iter().zip(old) { if passes(bv[g.cheap], bv[g.mask], care, go) { for &k in &g.slots { bv[k] = bv[g.cheap] } for &k in &g.slopes { bv[k - 1] = s(0.0) } } else if let (Some(c), true) = (&g.cell, x.len() > 6) { *evals += 1; let mut key = [s(0.0); 4]; unsafe { c.keys.run(x.as_ptr() as _, key.as_mut_ptr() as _, std::ptr::null()) }
            // still in the cells of the last step? (rays that are done don't count)
            let mut same = !go; let mut all = M::splat(true); for k in 0..c.nkeys { all &= key[k].simd_eq(old[k]) } same |= all; if !same.all() { *old = key; unsafe { c.code.run(x.as_ptr() as _, x[6..].as_mut_ptr() as _, std::ptr::null()) } }
            unsafe { c.rest.run(x.as_ptr() as _, bv.as_mut_ptr() as _, std::ptr::null()) }
        } else { *evals += 1; unsafe { (if x.len() > 3 { g.bent.as_ref().unwrap_or(&g.code) } else { &g.code }).run(x.as_ptr() as _, bv.as_mut_ptr() as _, std::ptr::null()) } } }
}
fn follow(n: usize, r: &Ray, shape: &Shape, w: &mut Worker, ri: usize, np: usize) {
    let terms = &shape.terms; assert!(shape.groups.len() <= 4); let mut old = [[s(f32::NAN); 4]; 4]; let mut y = [s(0.0); 64]; let mut bv = [s(0.0); 64]; let t0 = tick(); let nb = np.div_ceil(8); let mut on = [M::splat(false); BATCH]; for q in 0..np { let mut m = M::splat(true); for &(c, y) in &r.active { let v = mask(&w.st, q, n, c); m &= if y { v } else { !v } } on[q] = if w.skip[q] { M::splat(false) } else { m } }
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
        let mut x = [c[0] + c[3] * t, c[1] + c[4] * t, c[2] + c[5] * t]; let mut least = s(f32::MAX); shared(shape, &shape.base, &mut x, &mut old, &mut bv, s(0.0), go, &mut w.evals[ri]); for (k, q) in terms.iter().enumerate() { e[k] = reach(q, &bv, &x, s(q.inv), least, s(0.0), go, &mut w.evals[ri]).0; least = least.simd_min(e[k]) }
        let rad = c[6] + c[7] * t; let clear = (least - rad - c[9] * t) / (s(1.0) + c[7] + c[9]); let step = (clear * s(0.98)).simd_max(rad * s(0.4) + t * s(0.004) + s(0.01));
        start = fresh.select(t + clear.simd_max(s(0.0)) * s(0.98), start); fresh &= clear.simd_gt(s(0.0)) & step.simd_eq(clear * s(0.98));
        let end = t + step; let reach = step + c[6] + c[7] * end + c[9] * end + s(0.002) + end * s(0.001); for (k, f) in flags.iter_mut().enumerate() { *f |= (e[k].simd_lt(reach) & go).to_bitmask() as u8 }
        for k in 0..terms.len() { if terms[k].guide { let m = flags[k]; if m != 0 { for (f, q) in flags.iter_mut().zip(terms) { if q.group == terms[k].group { *f |= m } } } } }
        t = go.select(end, t); go &= t.simd_lt(c[8]) & least.simd_gt(-rad - s(0.05)) }
    let t1 = tick(); w.time[2] += t1 - t0;
    if w.no_cull { flags.fill(255); start = s(0.0) }
    let start = start.to_array(); let mut list: Vec<usize> = vec![]; let mut along = vec![s(0.0); terms.len()];
    for q in 0..np { let b = q / 8; if q % 8 == 0 { list.clear(); list.extend((0..terms.len()).filter(|&k| flags[k] >> b & 1 == 1)) }
        let a: [F; 8] = std::array::from_fn(|k| get(&w.st, q, n, r.args[k])); let (far, soft) = (a[6], a[7]); let mut go = on[q]; let mut t = s(if r.has_soft && start[b] < far.reduce_max() { 0.0 } else { start[b] }); let mut hit = M::splat(false); let mut near = s(1.0); let mut id = i32x8::splat(0);
        go &= t.simd_lt(far); if list.is_empty() { go = M::splat(false) }
        // a ray only meets a formula's steepness in its own direction
        for (i, &k) in list.iter().enumerate() { let x = terms[k].axes; along[i] = s(1.0) / (a[3].abs() * s(x[0]) + a[4].abs() * s(x[1]) + a[5].abs() * s(x[2])).simd_min(s(terms[k].steep)).simd_max(s(1e-4)) }
        let bent = shape.bent.is_some() && w.bend; let mut far_ok = [s(0.0); 16]; old = [[s(f32::NAN); 4]; 4]; y[3..6].copy_from_slice(&a[3..6]);  let based = list.iter().any(|&k| terms[k].base.is_some());
        for it in 0..if w.brute { 20000 } else { 2000 } { if !go.any() { break } w.steps[ri] += 1;
            let x = [a[0] + a[3] * t, a[1] + a[4] * t, a[2] + a[5] * t]; let care = t * soft; if based { y[..3].copy_from_slice(&x); shared(shape, if bent { &shape.bent } else { &shape.base }, if bent { &mut y } else { &mut y[..3] }, &mut old, &mut bv, care, go, &mut w.evals[ri]) }
            if based && bent { let keep = near * soft * s(w.tune[2]); for (i, b) in shape.bends.iter().enumerate() { let (v0, d0) = (bv[b.slot], bv[b.slope]); let (v, d) = if r.has_soft { (v0 - keep * t, d0 - keep) } else { (v0, d0) };
                // v + d s - most s^2 / 2 stays above zero until here
                let root = (d * d + s(2.0 * b.most) * v.simd_max(s(0.0))).sqrt() - d; far_ok[i] = v.simd_gt(s(0.0)).select(s(2.0) * v / root.simd_max(s(1e-9)), s(0.0)) * s(0.999); } } let (mut least, mut raw, mut who) = (s(f32::MAX), s(f32::MAX), i32x8::splat(0));
            for (i, &k) in list.iter().enumerate() { let (v, o) = reach(&terms[k], &bv, &x, along[i], if r.has_soft { least.simd_max(raw.simd_min(care)) } else { least }, care, go, &mut w.evals[ri]); let v = if let (Some(b), true) = (terms[k].bend, bent) { v.simd_max(far_ok[b]) } else { v }; let v = if let (Some(b), true) = (terms[k].core, bent) { v.simd_max(far_ok[b]) } else { v }; let m = v.simd_lt(least); least = m.select(v, least); who = m.select(i32x8::splat(k as i32), who); if !terms[k].guide { raw = raw.simd_min(o) } }
            if r.has_soft { near = go.select(near.simd_min((raw / (t * soft + s(1e-5))).simd_max(s(0.0))), near) }
            let h = go & if w.brute { /* the value itself: divided by a loose steepness it would stop short */ raw.simd_lt(t * s(0.00002) + s(0.00002)) } else { least.simd_lt((t * s(0.0004) + s(0.0002)) * s(w.tune[5])) }; hit |= h; near = h.select(s(0.0), near); id = h.select(who, id); go &= !h;
            // rays that ask for closeness sample at the same distances everywhere, so it varies smoothly
            if r.has_soft { let end = t.simd_ge(far * s(0.9999)); t = go.select((t + least).simd_min(t * s(if w.brute { 1.02 } else { 9.0 }) + s(if w.brute { 0.002 } else { 0.02 })).simd_min(far), t); go &= !end }
            else { t = go.select(t + least, t); go &= t.simd_lt(far) } }
        hit &= t.simd_lt(far); t = hit.select(t, far); w.ids[ri][q] = id.to_array(); put(&mut w.st, q, n, r.hits, t); put(&mut w.st, q, n, r.hits + 1, hit.select(F::from_bits(u32x8::splat(u32::MAX)), s(0.0))); put(&mut w.st, q, n, r.hits + 2, near.simd_min(s(1.0))) }
    w.time[3] += tick() - t1;
}

/// One bit for each part.
type Set = u128;
/// A stretch of a group of rays that some parts may touch.
/// `walled`: parts that may jump at walls inside it.
struct Stretch { from: f32, to: f32, parts: Set, walled: Set }
/// Follow rays with region programs: first find, for a whole group, the stretches where something
/// can be hit and how fast each part can fall there; then step single rays through those only.
fn chase(n: usize, r: &Ray, shape: &Shape, w: &mut Worker, ri: usize, np: usize) {
    let t0 = tick(); let terms = &shape.terms; let nt = terms.len(); assert!(nt <= crate::snap::PARTS);
    let mut on = [M::splat(false); BATCH]; for q in 0..np { let mut m = M::splat(true); for &(c, y) in &r.active { let v = mask(&w.st, q, n, c); m &= if y { v } else { !v } } on[q] = if w.skip[q] { M::splat(false) } else { m } }
    // bounds of origins, directions, lengths and softness for each set of 8 rays, then for groups of 8 sets
    let bound = |q: usize| -> [(f32, f32); 8] { std::array::from_fn(|a| { let v = get(&w.st, q, n, r.args[a]); (on[q].select(v, s(f32::MAX)).reduce_min(), on[q].select(v, s(f32::MIN)).reduce_max()) }) };
    let none = [(f32::MAX, f32::MIN); 8]; let sets: Vec<[(f32, f32); 8]> = (0..np).map(|q| if on[q].any() { bound(q) } else { none }).collect();
    let mut groups: Vec<(std::ops::Range<usize>, [(f32, f32); 8])> = vec![];
    for b in 0..np.div_ceil(8) { let qs = b * 8..(b * 8 + 8).min(np); let mut a = none; for q in qs.clone() { for k in 0..8 { a[k] = (a[k].0.min(sets[q][k].0), a[k].1.max(sets[q][k].1)) } } if a[6].1 < 0.0 { continue }
        // rays that spread out are handled in smaller sets
        let spread = (3..6).map(|k| a[k].1 - a[k].0).fold(0.0, f32::max); let apart = (0..3).map(|k| a[k].1 - a[k].0).fold(0.0, f32::max); // tries of one average already fan out by themselves: a few pixels together are hardly wider
        let own = qs.clone().filter(|&q| on[q].any()).map(|q| (3..6).map(|k| sets[q][k].1 - sets[q][k].0).fold(0.0, f32::max)).fold(0.0, f32::max); if spread > own.mul_add(w.tune[6], 0.04) || apart > 0.3 { for q in qs { if on[q].any() { groups.push((q..q + 1, sets[q])) } } } else { groups.push((qs, a)) } }
    // region programs pay off for bundles only
    if w.old.is_none() && groups.len() as f32 > np.div_ceil(8) as f32 * w.tune[4] { return follow(n, r, shape, w, ri, np) }
    let mut found: Vec<Vec<Stretch>> = groups.iter().map(|_| vec![]).collect(); let mut rates: Vec<Vec<f32>> = groups.iter().map(|_| vec![]).collect();
    let mut wide = [s(0.0); 128]; let mut lows = vec![[s(0.0); 3]; nt];
    for (gi, g) in groups.chunks(8).enumerate() {
        let a: [[F; 2]; 8] = std::array::from_fn(|k| [F::from_array(std::array::from_fn(|i| g.get(i).map_or(0.0, |g| g.1[k].0))), F::from_array(std::array::from_fn(|i| g.get(i).map_or(0.0, |g| g.1[k].1)))]);
        let far = a[6][1]; let soft = a[7][1]; let mut go = M::from_bitmask((1u64 << g.len()) - 1); let mut t = s(0.0); let mut h = (far * s(0.25)).simd_min(s(2.0));
        for it in 0..w.tune[3] as u32 + 1 { if !go.any() { break }
            // out of patience: leave the rest to the single rays, with every part
            if it == w.tune[3] as u32 { for i in 0..8 { if go.test(i) { let q = gi * 8 + i; found[q].push(Stretch { from: t[i], to: far[i], parts: terms.iter().enumerate().filter(|t| !t.1.guide).fold(0, |m, (k, _)| m | (1 as Set) << k), walled: shape.splits.iter().flat_map(|s| &s.parts).fold(0, |m, k| m | (1 as Set) << k) }); rates[q].extend(terms.iter().map(|t| t.steep)) } } break }
            w.steps[RAYS + ri] += 1; let end = (t + h).simd_min(far); let mut x = [s(0.0); 18];
            for k in 0..3 { x[2 * k] = a[k][0] + (a[k + 3][0] * t).simd_min(a[k + 3][0] * end); x[2 * k + 1] = a[k][1] + (a[k + 3][1] * t).simd_max(a[k + 3][1] * end); x[6 + 2 * k] = a[k + 3][0]; x[7 + 2 * k] = a[k + 3][1] }
            let care = soft * end + s(1e-4) + end * s(2e-6); let (mut any, mut solid) = (M::splat(false), M::splat(false)); let mut parts = [0 as Set; 8];
            if let Some(c) = &shape.wide { w.evals[RAYS + ri] += 1; unsafe { c.run(x.as_ptr() as _, wide.as_mut_ptr() as _, std::ptr::null()) } }
            let small = h.simd_le(s(w.tune[0]) + t * s(w.tune[1])); let tiny = h.simd_le(s(0.02) + t * s(0.002)); let mut split = [0 as Set; 8]; let mut rough = M::splat(false);
            for (k, q) in terms.iter().enumerate() { if q.guide || q.region.is_none() && q.wide.is_none() { continue }
                let mut near = go; for c in 0..3 { near &= x[2 * c].simd_lt(s(q.hi[c]) + care) & x[2 * c + 1].simd_gt(s(q.lo[c]) - care) } if !near.any() { continue }
                let v: &[F] = if let Some(i) = q.region { &wide[i * 5..i * 5 + 5] } else { w.evals[RAYS + ri] += 1; unsafe { q.wide.as_ref().unwrap().run(x.as_ptr() as _, wide[123..].as_mut_ptr() as _, std::ptr::null()) } &wide[123..128] };
                let touch = near & !v[0].simd_gt(care); lows[k] = [v[2], v[4], v[1]]; for i in 0..8 { if touch.test(i) { parts[i] |= 1 << k } } }
            // parts that jump: skip them outside their outline, and look at each side of a wall by itself
            for sp in &shape.splits { let mut m = go; if let Some(g) = sp.gate { m &= !wide[g * 5].simd_gt(care) } let mut near = M::splat(false); for &k in &sp.parts { let q = &terms[k]; let mut b = m; for c in 0..3 { b &= x[2 * c].simd_lt(s(q.hi[c]) + care) & x[2 * c + 1].simd_gt(s(q.lo[c]) - care) } near |= b } let m = m & near; if !m.any() { continue }
                for i in 0..8 { if m.test(i) { any.set(i, true) } } let m = m & small; if !m.any() { continue }
                let np = sp.parts.len(); let mut sum = [[s(f32::MAX), s(f32::MAX), s(f32::MIN), s(0.0)]; 8]; let mut out = [s(0.0); 44]; for i in 12..18 { x[i] = s(0.0) }
                w.evals[RAYS + ri] += 1; unsafe { sp.code.run(x.as_ptr() as _, out.as_mut_ptr() as _, std::ptr::null()) } let on = |v: F| v.to_bits().simd_ne(u32x8::splat(0)); let crossed: [bool; 3] = std::array::from_fn(|i| i < sp.walls && (on(out[np * 5 + i]) & m).any()); let mut cross = M::splat(false); for i in 0..sp.walls { cross |= on(out[np * 5 + i]) }
                let first = out; for c in 0..1usize << sp.walls { if (0..sp.walls).any(|i| !crossed[i] && c >> i & 1 == 1) { continue } if crossed.iter().any(|c| *c) { for i in 0..sp.walls { let up = c >> i & 1 == 1; let f = |b: bool| s(f32::from_bits(if b { u32::MAX } else { 0 })); x[12 + 2 * i] = f(!up); x[13 + 2 * i] = f(up) }
                    w.evals[RAYS + ri] += 1; unsafe { sp.code.run(x.as_ptr() as _, out.as_mut_ptr() as _, std::ptr::null()) } } for n in 0..np { let v = &out[n * 5..n * 5 + 5]; let q = &mut sum[n]; q[0] = q[0].simd_min(v[0]); q[1] = q[1].simd_min(v[2]); q[2] = q[2].simd_max(v[1]); q[3] = F::from_bits(q[3].to_bits() | v[4].to_bits()) } }
                let _ = first; for i in 0..8 { if m.test(i) { any.set(i, false) } }
                for (n, &k) in sp.parts.iter().enumerate() { let q = &sum[n]; let hit = m & !q[0].simd_gt(care); lows[k] = [q[1], q[3], q[2]]; for i in 0..8 { if hit.test(i) { parts[i] |= 1 << k; if cross.test(i) { split[i] |= 1 << k } } } } }
            for i in 0..8 { let p = parts[i]; if p != 0 { any.set(i, true) } for k in 0..nt { if p >> k & 1 == 1 { if lows[k][2][i] < -1e-4 { solid.set(i, true) } if lows[k][1][i].to_bits() != 0 { rough.set(i, true) } } } }
            // a region that still jumps is cut further
            let small = small & (!rough | tiny); let take = go & any & small; let next = go & (!any | small);
            for i in 0..8 { if take.test(i) { let q = gi * 8 + i; found[q].push(Stretch { from: t[i], to: end[i], parts: parts[i], walled: split[i] }); for k in 0..nt { rates[q].push(if parts[i] >> k & 1 == 0 { 0.0 } else if lows[k][1][i].to_bits() != 0 { f32::INFINITY } else { -lows[k][0][i] }) } } }
            t = next.select(end, t); h = (go & any & !small).select(h * s(0.5), (go & !any).select(h * s(2.0), h)); go &= !(next & (t.simd_ge(far) | (solid & any))) } }
    let t1 = tick(); w.time[2] += t1 - t0; if w.no_cull { for q in 0..groups.len() { found[q] = vec![Stretch { from: 0.0, to: 1e9, parts: terms.iter().enumerate().filter(|t| !t.1.guide).fold(0, |m, (k, _)| m | (1 as Set) << k), walled: shape.splits.iter().flat_map(|s| &s.parts).fold(0, |m, k| m | (1 as Set) << k) }]; rates[q] = terms.iter().map(|t| t.steep).collect() } }
    for q in 0..np { let far = get(&w.st, q, n, r.args[6]); put(&mut w.st, q, n, r.hits, far); put(&mut w.st, q, n, r.hits + 1, s(0.0)); put(&mut w.st, q, n, r.hits + 2, s(1.0)); }
    // parts in the order they can first be met
    let mut order: Vec<usize> = vec![];
    for ((qs, _), (found, rates)) in groups.iter().zip(found.iter().zip(&rates)) {
        order.clear(); let mut seen = 0 as Set; for st in found { let new = st.parts & !seen; seen |= new; for k in 0..nt { if new >> k & 1 == 1 { order.push(k) } } }
        for q in qs.clone() {
            let a: [F; 8] = std::array::from_fn(|k| get(&w.st, q, n, r.args[k])); let soft = a[7]; let on = on[q]; if !on.any() { continue }
            let mut best = a[6]; let mut hit = M::splat(false); let mut near = s(1.0); let mut id = i32x8::splat(0);
            for &k in &order { let q = &terms[k]; let mut t = s(0.0); let mut left = s(0.0); let mut end = -1.0; let mut go = on;
                for (si, st) in found.iter().enumerate() { if st.parts >> k & 1 == 0 { continue } let ahead = go & s(st.from).simd_lt(best); if !ahead.any() { break }
                    // `left`: the value can't be below this at t. Lost whenever there is a gap.
                    if st.from != end { left = s(0.0) } end = st.to; t = t.simd_max(s(st.from)); let v = rates[si * nt + k]; let walled = st.walled >> k & 1 == 1; let smooth = v.is_finite(); let mut wall = s(1e9); if walled { left = s(0.0) } /* a stretch's own bound can be sound and still far looser than the part's */ let rate = s(if smooth { v.min(q.steep) } else { q.steep }); let to = s(st.to).simd_min(best); let mut act = go & t.simd_lt(to); if !smooth { left = s(0.0) }
                    for _ in 0..4000 { if !act.any() { break }
                        let floor = if r.has_soft { near * s(w.tune[2]) * soft } else { s(0.0) }; // values above floor * t can't matter
                        let close = (t * s(0.0004) + s(0.0002)) * rate.simd_max(s(0.05)) * s(w.tune[5]); // this near counts as a hit
                        if (act & left.simd_le(floor * t + close)).any() { w.steps[ri] += 1; w.evals[ri] += 1; let x = [a[0] + a[3] * t, a[1] + a[4] * t, a[2] + a[5] * t]; let mut o = s(0.0); if walled { let y = [x[0], x[1], x[2], a[3], a[4], a[5]]; let mut z = [s(0.0); 2]; unsafe { q.walled.as_ref().unwrap().run(y.as_ptr() as _, z.as_mut_ptr() as _, std::ptr::null()) } o = z[0]; wall = z[1] } else { unsafe { q.code.run(x.as_ptr() as _, &mut o as *mut F as _, std::ptr::null()) } }
                            let h = act & o.simd_lt(close); if r.has_soft { near = act.select(near.simd_min((o / (t * soft + s(1e-5))).simd_max(s(0.0))), near); near = h.select(s(0.0), near) }
                            best = h.select(t, best); id = h.select(i32x8::splat(k as i32), id); hit |= h; act &= !h; go &= !h; left = o }
                        let floor = if r.has_soft { near * s(w.tune[2]) * soft } else { s(0.0) };
                        // a value rising faster than the floor can never come back to it here
                        // and the smallest step can't reach zero either: a thin skin has no inside to notice a miss by
                        let fall = rate + floor; let least = (t * s(0.0002) + s(0.0001)).simd_min(close / rate.simd_max(s(1e-6)));
                        let mut step = fall.simd_gt(s(1e-6)).select(((left - floor * t) / fall).simd_max(least), s(1e9)); if !smooth { step = step.simd_min(s((st.to - st.from) * 0.25)) }
                        let cross = if walled { step.simd_gt(wall) } else { M::splat(false) }; step = cross.select(wall + t * s(2e-6) + s(2e-5), step); let over = (t + step).simd_ge(to); let step = over.select(to - t, step); left = act.select(if smooth { over.select(left - rate * step, floor * (t + step)) } else { s(0.0) }, left); left = cross.select(s(-1e9), left); wall -= step; t = act.select(t + step, t); act &= !over } } }
            hit &= on; w.ids[ri][q] = id.to_array(); put(&mut w.st, q, n, r.hits, best); put(&mut w.st, q, n, r.hits + 1, hit.select(F::from_bits(u32x8::splat(u32::MAX)), s(0.0))); put(&mut w.st, q, n, r.hits + 2, if r.has_soft { near } else { hit.select(s(0.0), s(1.0)) }) } }
    w.time[3] += tick() - t1;
}
