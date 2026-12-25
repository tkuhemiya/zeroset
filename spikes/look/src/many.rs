//! `average`: what a formula comes out as on average, when the four numbers it is given can be anything from 0 to 1.
//! Its body is a small plan of its own. Each pixel tries eight choices at once, spread evenly, and stops as soon as
//! more of them would change nothing that can be seen.
use crate::{graph::*, plan::{Plan, Ray, Shape}, run::{batch, Worker}};
use std::{simd::{cmp::*, num::*, *}, sync::OnceLock};
/// Stand-ins for the four numbers. An average inside another one uses the next four.
pub const U: u16 = 50000;
/// `inputs`: what the body needs from outside. `inner`: what depends on the four numbers, in order.
/// `once`: averages inside for which one try is enough, see `Lang::once`.
pub struct Body { pub u: u16, pub once: Vec<usize>, pub roots: Vec<Id>, pub inputs: Vec<Id>, pub inner: Vec<Id> }
/// Most sets of eight tries. The plain version always uses all of them.
const MOST: usize = 32;
const PLAIN: usize = 128;
/// Well spread points in 16 dimensions: any 2, 4, 8 ... in a row are spread evenly too. Averages use four dimensions each.
fn spots() -> &'static [[u32; 16]] { static S: OnceLock<Vec<[u32; 16]>> = OnceLock::new(); S.get_or_init(|| {
    // Sobol's sequence: how each binary digit of a point's number moves it, in each dimension
    let start: [(u32, &[u32]); 16] = [(0, &[]), (0, &[1]), (1, &[1, 3]), (1, &[1, 3, 1]), (2, &[1, 1, 1]), (1, &[1, 1, 3, 3]), (4, &[1, 3, 5, 13]), (2, &[1, 1, 5, 5, 17]), (4, &[1, 1, 5, 5, 5]), (7, &[1, 1, 7, 11, 19]), (11, &[1, 1, 5, 1, 1]), (13, &[1, 1, 1, 3, 11]), (14, &[1, 3, 5, 5, 31]), (1, &[1, 3, 3, 9, 7, 49]), (13, &[1, 1, 1, 15, 21, 21]), (16, &[1, 3, 1, 13, 27, 49])];
    let dirs = start.map(|(a, first)| { let n = first.len(); let mut v = [0u32; 32]; for i in 0..32 { v[i] = if n == 0 { 1 << (31 - i) } else if i < n { first[i] << (31 - i) } else { let mut x = v[i - n] ^ (v[i - n] >> n); for k in 1..n { if a >> (n - 1 - k) & 1 == 1 { x ^= v[i - k] } } x } } v });
    (0..PLAIN as u32 * 8).map(|i| std::array::from_fn(|d| (0..32).filter(|b| i >> b & 1 == 1).fold(0, |x, b| x ^ dirs[d][b]))).collect() }) }
fn place(spot: u32, nudge: [u32; 8]) -> f32x8 { let v = (u32x8::splat(spot) ^ u32x8::from_array(nudge)) >> u32x8::splat(9); (v.cast::<f32>() + f32x8::splat(0.5)) * f32x8::splat(1.0 / (1u32 << 23) as f32) }
/// Number `n` of them, in dimension `d`, from 0 to 1.
pub fn spot(n: usize, d: usize) -> f32 { ((spots()[n][d] >> 9) as f32 + 0.5) / (1u32 << 23) as f32 }
/// A number that looks random but is the same in every run.
pub fn mix(a: u32, b: u32) -> u32 { let mut h = a.wrapping_mul(0x9e37_79b1) ^ b.wrapping_mul(0x85eb_ca6b); h ^= h >> 15; h = h.wrapping_mul(0xc2b2_ae35); h ^= h >> 13; h = h.wrapping_mul(0x27d4_eb2f); h ^ h >> 16 }
/// One pixel's sums so far. `sq`: squares of each set's own average, which tell how well the sets agree.
struct Lane { q: usize, i: usize, n: usize, sum: Vec<f32>, sq: Vec<f32>, even: bool }
pub fn collect(n: usize, r: &Ray, shapes: &[Shape], pics: &[*const f32], w: &mut Worker, ri: usize, np: usize) {
    let p: &Plan = r.many.as_ref().unwrap(); let gives = p.roots.len(); let at: Vec<usize> = r.gives.iter().map(|k| r.hits + k).collect(); let keep = w.keep; let bits = w.bits; let rough = w.fuzz; let brute = w.brute; let mut inner = w.inner[ri].take().unwrap(); inner.keep = keep; inner.fuzz = rough; inner.bits = bits; inner.even = w.even; if keep { for q in 0..np { inner.gone[q].fill(crate::snap::NONE) } }
    if let Some(level) = r.once { let sn = p.slots; let spots = spots();
        // sets where nobody asks are left out, and in the others whoever doesn't ask copies someone who does
        let list: Vec<(usize, u8)> = (0..np).filter_map(|q| { let mut m = 255u8; for &(c, y) in &r.active { for i in 0..8 { if (w.st[(q * n + c) * 8 + i].to_bits() != 0) != y { m &= !(1 << i) } } } (m != 0).then_some((q, m)) }).collect(); if list.is_empty() { w.inner[ri] = Some(inner); return }
        for (x, &(q, m)) in list.iter().enumerate() { let who: [usize; 8] = std::array::from_fn(|i| if m >> i & 1 == 1 { i } else { m.trailing_zeros() as usize }); let (base, which) = (who.map(|i| w.base[q][i]), w.which[q]); inner.base[x] = base; inner.which[x] = which; inner.seed[x] = base.map(|s| mix(s, (which * 16 + level) as u32 + 7)); for d in 0..4 { place(spots[which][level * 4 + d], base.map(|s| mix(s, (level * 4 + d) as u32 + 1) >> bits)).copy_to_slice(&mut inner.st[(x * sn + d) * 8..][..8]) }
            for (m, &s) in r.also.iter().enumerate() { for i in 0..8 { inner.st[(x * sn + 4 + m) * 8 + i] = w.st[(q * n + s) * 8 + who[i]] } } }
        batch(p, shapes, pics, &mut inner, list.len(), None); let mut notes = vec![];
        for (x, &(q, _)) in list.iter().enumerate() { for (k, &s) in p.roots.iter().enumerate() { w.st[(q * n + at[k]) * 8..][..8].copy_from_slice(&inner.st[(x * sn + s) * 8..][..8]) } if keep { crate::snap::note(p, &inner, x, &mut notes); inner.gone[q].copy_from_slice(&notes) } } w.inner[ri] = Some(inner); return }
    let mut lanes: Vec<Lane> = vec![]; for q in 0..np { for i in 0..8 { if r.active.iter().all(|&(c, y)| (w.st[(q * n + c) * 8 + i].to_bits() != 0) == y) { lanes.push(Lane { q, i, n: 0, sum: vec![0.0; gives], sq: vec![0.0; gives], even: true }) } else { for k in 0..gives { w.st[(q * n + at[k]) * 8 + i] = 0.0 } } } }
    let deep = inner.inner.iter().any(|i| i.is_some()); let spots = spots(); let sn = p.slots; let mut left: Vec<usize> = (0..lanes.len()).collect(); let mut notes = vec![];
    for upto in if brute { &[PLAIN][..] } else { &[1, 4, 8, 16, MOST][..] } { if left.is_empty() { break }
        // neighbouring pixels make the same try side by side, so their rays run close together: 64 pixels, 8 tries at once
        for part in left.chunks(64) { let vs = part.len().div_ceil(8); let who = |v: usize, i: usize| part[(v * 8 + i).min(part.len() - 1)]; let have = lanes[part[0]].n;
            // what the body needs from outside is the same for every try
            for (m, &s) in r.also.iter().enumerate() { for v in 0..vs { let x: [f32; 8] = std::array::from_fn(|i| { let a = &lanes[who(v, i)]; w.st[(a.q * n + s) * 8 + a.i] }); for k in 0..8 { inner.st[((k * vs + v) * sn + 4 + m) * 8..][..8].copy_from_slice(&x) } } }
            // each pixel nudges the tries a little, which hides that they are shared
            let nudge: Vec<[[u32; 8]; 4]> = (0..vs).map(|v| { let seed: [u32; 8] = std::array::from_fn(|i| { let a = &lanes[who(v, i)]; w.seed[a.q][a.i] }); std::array::from_fn(|d| seed.map(|s| mix(s, d as u32 + 1) >> bits)) }).collect();
            for g in have..*upto {
            for k in 0..8 { let spot = spots[g * 8 + k]; for v in 0..vs { let j = k * vs + v; if deep { inner.which[j] = g * 8 + k; for i in 0..8 { let a = &lanes[who(v, i)]; let seed = w.seed[a.q][a.i]; inner.base[j][i] = seed; inner.seed[j][i] = mix(seed, (g * 8 + k) as u32 + 77) } }
                for d in 0..4 { place(spot[d], nudge[v][d]).copy_to_slice(&mut inner.st[(j * sn + d) * 8..][..8]) } } }
            batch(p, shapes, pics, &mut inner, vs * 8, None);
            for v in 0..vs { let mine = &part[v * 8..part.len().min(v * 8 + 8)]; for (c, &s) in p.roots.iter().enumerate() { let (mut lo, mut hi, mut m) = (f32x8::splat(f32::MAX), f32x8::splat(f32::MIN), f32x8::splat(0.0)); for k in 0..8 { let x = f32x8::from_slice(&inner.st[((k * vs + v) * sn + s) * 8..]); lo = lo.simd_min(x); hi = hi.simd_max(x); m += x }
                // eight evenly spread tries miss at most about this share of the difference between them
                let m = m * f32x8::splat(0.125); let even = (hi - lo).simd_le(f32x8::splat(w.even * rough) * (f32x8::splat(0.1) + m.abs())); for (x, &l) in mine.iter().enumerate() { let a = &mut lanes[l]; a.sum[c] += m[x]; a.sq[c] += m[x] * m[x]; if a.n == 0 { a.even &= even.test(x) } } } for &l in mine { lanes[l].n += 1 } }
            if keep { for j in 0..vs * 8 { crate::snap::note(p, &inner, j, &mut notes); let mut last = usize::MAX; for i in 0..8 { let q = lanes[who(j % vs, i)].q; if q != last { last = q; for (s, o) in inner.gone[q].iter_mut().zip(&notes) { s.add(o) } } } } } } }
        // enough once the sets agree so well that their average can't be far off
        left.retain(|&l| { let a = &lanes[l]; if a.n == 1 { return !a.even } let m = a.n as f32; (0..gives).any(|k| { let mean = a.sum[k] / m; let off = ((a.sq[k] / m - mean * mean).max(0.0) / (m - 1.0)).sqrt(); off > rough * (0.1 + mean.abs()) }) }) }
    for a in &lanes { for k in 0..gives { w.st[(a.q * n + at[k]) * 8 + a.i] = a.sum[k] / a.n as f32 } } w.tries += lanes.iter().map(|a| a.n as u64 * 8).sum::<u64>(); w.lanes += lanes.len() as u64; w.inner[ri] = Some(inner);
}
