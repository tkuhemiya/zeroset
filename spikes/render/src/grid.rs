//! World grid: each cell holds either a far distance or a pruned tape valid inside that cell.
use crate::tape::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::simd::{cmp::*, num::*, *};

pub struct P<T>(pub *mut T);
unsafe impl<T> Sync for P<T> {}
unsafe impl<T> Send for P<T> {}
impl<T> P<T> { #[inline(always)] pub unsafe fn set(&self, i: usize, v: T) { *self.0.add(i) = v } #[inline(always)] pub fn at(&self, i: usize) -> *mut T { unsafe { self.0.add(i) } } }

pub struct Grid {
    pub lo: [f32; 3], pub n: [usize; 3], pub h: f32, pub far: f32, pub blocks: [usize; 3],
    pub dc: Vec<f32>, pub ptr: Vec<*const Ins>, pub len: Vec<u32>,
}
unsafe impl Sync for Grid {}
unsafe impl Send for Grid {}
const B: usize = 8;

impl Grid {
    pub fn new(lo: [f32; 3], hi: [f32; 3], h: f32) -> Grid {
        let b = [0, 1, 2].map(|i| (((hi[i] - lo[i]) / h).ceil() as usize).div_ceil(B));
        let n = b.map(|v| v * B);
        let t = n[0] * n[1] * n[2];
        Grid { lo, n, h, far: h * 1.7321, blocks: b, dc: vec![0.; t], ptr: vec![std::ptr::null(); t], len: vec![0; t] }
    }
    pub fn nblocks(&self) -> usize { self.blocks[0] * self.blocks[1] * self.blocks[2] }
    fn corner(&self, b: usize) -> [usize; 3] { [b % self.blocks[0], b / self.blocks[0] % self.blocks[1], b / self.blocks[0] / self.blocks[1]].map(|v| v * B) }
    /// Worker loop over `list` of blocks. Arenas must outlive the grid's use and never reallocate.
    pub unsafe fn build_worker(&self, tape: &[Ins], prims: &[Prim], list: &[u32], next: &AtomicUsize, arena: &mut Vec<Ins>) {
        arena.clear();
        let mut lv: [(Vec<Ins>, Vec<F>); 3] = Default::default();
        loop {
            let k = next.fetch_add(8, Relaxed);
            if k >= list.len() { break }
            for &b in &list[k..(k + 8).min(list.len())] { self.rec(tape, prims, self.corner(b as usize), B / 2, 0, &mut lv, arena); }
        }
    }
    /// Blocks whose distance the moving shapes can change. `ds` holds the static distance at block centres.
    pub fn touched(&self, dynamic: &[Ins], prims: &[Prim], ds: &[f32]) -> Vec<bool> {
        let r = B as f32 * 0.5 * self.h * 1.7321;
        (0..self.nblocks()).map(|b| !dynamic.is_empty() && self.centre(dynamic, prims, b) - ds[b] <= 2.0 * r + 1e-3).collect()
    }
    pub fn centre(&self, tape: &[Ins], prims: &[Prim], b: usize) -> f32 {
        let c = self.corner(b); let q = |i: usize| s(self.lo[i] + (c[i] as f32 + B as f32 * 0.5) * self.h);
        eval(tape, prims, q(0), q(1), q(2))[0]
    }
    /// Split a cube of side 2q into 8 children of side q.
    unsafe fn rec(&self, tape: &[Ins], prims: &[Prim], c: [usize; 3], q: usize, l: usize, lv: &mut [(Vec<Ins>, Vec<F>); 3], arena: &mut Vec<Ins>) {
        let o = |i: usize, bit: usize| F::from_array(std::array::from_fn(|k| self.lo[i] + ((c[i] + (k >> bit & 1) * q) as f32 + q as f32 * 0.5) * self.h));
        let (mut mine, mut vals) = std::mem::take(&mut lv[l]);
        let d = node_vals(tape, prims, o(0, 0), o(1, 1), o(2, 2), &mut vals);
        for k in 0..8 {
            let cc = [c[0] + (k & 1) * q, c[1] + (k >> 1 & 1) * q, c[2] + (k >> 2) * q];
            if q > 1 {
                mine.clear();
                prune(tape, &vals, d[k], k, q as f32 * 0.8661 * self.h, &mut mine);
                self.rec(&mine, prims, cc, q / 2, l + 1, lv, arena);
            } else {
                let i = cc[0] + self.n[0] * (cc[1] + self.n[1] * cc[2]);
                *(self.dc.as_ptr() as *mut f32).add(i) = d[k];
                let mut n = 0;
                if d[k] <= self.far {
                    let st = arena.len();
                    assert!(st + tape.len() <= arena.capacity());
                    prune(tape, &vals, d[k], k, self.h * 0.8661, arena);
                    n = arena.len() - st;
                    *(self.ptr.as_ptr() as *mut *const Ins).add(i) = arena.as_ptr().add(st);
                }
                *(self.len.as_ptr() as *mut u32).add(i) = n as u32;
            }
        }
        lv[l] = (mine, vals);
    }

    #[inline(always)]
    fn locate(&self, x: F, y: F, z: F) -> (Simd<i32, N>, M, F) {
        let ih = s(1.0 / self.h);
        let g = [(x - s(self.lo[0])) * ih, (y - s(self.lo[1])) * ih, (z - s(self.lo[2])) * ih];
        let mut inside = M::splat(true);
        let mut c = [Simd::<i32, N>::splat(0); 3];
        let mut r2 = s(0.0);
        for i in 0..3 {
            inside &= g[i].simd_ge(s(0.0)) & g[i].simd_lt(s(self.n[i] as f32));
            c[i] = unsafe { inside.select(g[i], s(0.0)).to_int_unchecked::<i32>() };
            let q = g[i] - c[i].cast::<f32>() - s(0.5);
            r2 += q * q;
        }
        (c[0] + Simd::splat(self.n[0] as i32) * (c[1] + Simd::splat(self.n[1] as i32) * c[2]), inside, r2)
    }
    /// Safe step distance at each active lane.
    #[inline(always)]
    pub fn dist(&self, prims: &[Prim], x: F, y: F, z: F, active: M) -> F {
        let (idx, inside, r2) = self.locate(x, y, z);
        let act = active & inside;
        let dc = unsafe { F::gather_select_unchecked(&self.dc, act.cast(), idx.cast::<usize>(), s(1e9)) };
        use std::simd::StdFloat;
        let mut out = act.select(dc - r2.sqrt() * s(self.h), s(1e9));
        let mut todo = (act & dc.simd_le(s(self.far))).to_bitmask();
        while todo != 0 {
            let i = idx[todo.trailing_zeros() as usize];
            let m = idx.simd_eq(Simd::splat(i));
            todo &= !m.to_bitmask();
            let tp = unsafe { std::slice::from_raw_parts(*self.ptr.get_unchecked(i as usize), *self.len.get_unchecked(i as usize) as usize) };
            #[cfg(feature = "stats")]
            crate::STAT.with(|st| { let mut v = st.get(); v[0] += 1; v[1] += tp.len() as u64; v[2] += (m & act).to_bitmask().count_ones() as u64; st.set(v) });
            out = m.select(eval(tp, prims, x, y, z), out);
        }
        out
    }
    pub unsafe fn restore(&self, b: usize, dc: &[f32], ptr: &[*const Ins], len: &[u32]) {
        let c = self.corner(b);
        for z in 0..B { for y in 0..B { let i = c[0] + self.n[0] * (c[1] + y + self.n[1] * (c[2] + z));
            std::ptr::copy_nonoverlapping(dc.as_ptr().add(i), self.dc.as_ptr().add(i) as *mut f32, B);
            std::ptr::copy_nonoverlapping(ptr.as_ptr().add(i), self.ptr.as_ptr().add(i) as *mut *const Ins, B);
            std::ptr::copy_nonoverlapping(len.as_ptr().add(i), self.len.as_ptr().add(i) as *mut u32, B);
        } }
    }
    pub fn id(&self, prims: &[Prim], p: [F; 3], active: M) -> U {
        let (idx, inside, _) = self.locate(p[0], p[1], p[2]);
        let mut todo = (active & inside).to_bitmask();
        let mut id = U::splat(u32::MAX);
        while todo != 0 {
            let i = idx[todo.trailing_zeros() as usize];
            let m = idx.simd_eq(Simd::splat(i)) & active;
            todo &= !m.to_bitmask();
            let l = self.len[i as usize] as usize;
            if l == 0 { continue }
            id = m.select(eval_id(unsafe { std::slice::from_raw_parts(self.ptr[i as usize], l) }, prims, p[0], p[1], p[2]).1, id);
        }
        id
    }
    /// Shape id and normal at a hit point.
    pub fn surface(&self, prims: &[Prim], p: [F; 3], e: F, active: M, fast: bool) -> (U, [F; 3]) {
        let (idx, inside, _) = self.locate(p[0], p[1], p[2]);
        let mut todo = (active & inside).to_bitmask();
        let (mut id, mut n) = (U::splat(u32::MAX), [s(0.0), s(1.0), s(0.0)]);
        while todo != 0 {
            let i = idx[todo.trailing_zeros() as usize];
            let m = idx.simd_eq(Simd::splat(i)) & active;
            todo &= !m.to_bitmask();
            let l = self.len[i as usize] as usize;
            if l == 0 { continue }
            let tp = unsafe { std::slice::from_raw_parts(self.ptr[i as usize], l) };
            let (d0, ii) = eval_id(tp, prims, p[0], p[1], p[2]);
            id = m.select(ii, id);
            if fast {
                let mut t2 = m.to_bitmask();
                let plain = tp.iter().all(|i| matches!(i.join, Join::Push | Join::Min) && i.kind != Kind::Merge);
                while t2 != 0 {
                    let w = ii[t2.trailing_zeros() as usize];
                    let m2 = if plain { m & ii.simd_eq(U::splat(w)).cast() } else { m };
                    t2 &= !m2.to_bitmask();
                    let one = if plain { std::slice::from_ref(tp.iter().find(|i| i.prim as u32 == w).unwrap()) } else { tp };
                    let ev = |a: F, b: F, c: F| -> F { if plain { eval_first(one, prims, a, b, c) } else { eval(tp, prims, a, b, c) } };
                    let g = [ev(p[0] + e, p[1], p[2]) - d0, ev(p[0], p[1] + e, p[2]) - d0, ev(p[0], p[1], p[2] + e) - d0];
                    use std::simd::StdFloat;
                    let l = s(1.0) / (g[0] * g[0] + g[1] * g[1] + g[2] * g[2] + s(1e-20)).sqrt();
                    for k in 0..3 { n[k] = m2.select(g[k] * l, n[k]) }
                }
                continue;
            }
            let a = eval(tp, prims, p[0] + e, p[1] - e, p[2] - e);
            let b = eval(tp, prims, p[0] - e, p[1] - e, p[2] + e);
            let c = eval(tp, prims, p[0] - e, p[1] + e, p[2] - e);
            let d = eval(tp, prims, p[0] + e, p[1] + e, p[2] + e);
            let g = [a - b - c + d, c + d - a - b, b + d - a - c];
            use std::simd::StdFloat;
            let l = s(1.0) / (g[0] * g[0] + g[1] * g[1] + g[2] * g[2] + s(1e-20)).sqrt();
            for k in 0..3 { n[k] = m.select(g[k] * l, n[k]) }
        }
        (id, n)
    }
}
