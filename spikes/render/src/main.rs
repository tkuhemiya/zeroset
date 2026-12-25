#![feature(portable_simd)]
mod carry; mod grid; mod scene; mod tape; mod tiles;
use grid::*; use scene::*; use tape::*;
use std::io::Write;
use std::simd::{cmp::*, num::*, *};
use std::simd::StdFloat as _;
use std::sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Barrier};
use std::time::Instant;

#[cfg(feature = "stats")]
thread_local! { pub static STAT: std::cell::Cell<[u64; 6]> = const { std::cell::Cell::new([0; 6]) }; }
#[cfg(feature = "stats")]
thread_local! { pub static PH_T: std::cell::Cell<[u64; 12]> = const { std::cell::Cell::new([0; 12]) }; }
#[cfg(feature = "stats")]
static PTOT: [std::sync::atomic::AtomicU64; 12] = [const { std::sync::atomic::AtomicU64::new(0) }; 12];
#[inline(always)]
fn timed<R>(_i: usize, f: impl FnOnce() -> R) -> R {
    #[cfg(feature = "stats")]
    { let a = unsafe { std::arch::x86_64::_rdtsc() }; let r = f(); let b = unsafe { std::arch::x86_64::_rdtsc() }; PH_T.with(|c| { let mut v = c.get(); v[_i] += b - a; c.set(v) }); return r }
    #[cfg(not(feature = "stats"))]
    f()
}
#[cfg(feature = "stats")]
static TOT: [std::sync::atomic::AtomicU64; 6] = [const { std::sync::atomic::AtomicU64::new(0) }; 6];

#[derive(Clone, Copy)]
struct Opt { shadow: bool, aa: bool, bounces: u32, beam: bool, prune: bool, threads: usize, h: f32, relax: f32, fastn: bool, shbeam: bool, reuse: bool, cache: bool, geo: bool, tiles: bool, keep: bool, carry: bool, tol: f32, refresh: usize, share: f32, light: bool, tidy: bool }
#[derive(Clone, Copy)]
struct Cam { o: [f32; 3], r: [f32; 3], u: [f32; 3], f: [f32; 3], w: usize, h: usize, px: f32 }
fn norm(a: [f32; 3]) -> [f32; 3] { let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt(); a.map(|v| v / l) }
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
impl Cam {
    fn look(o: [f32; 3], at: [f32; 3], fov: f32, w: usize, h: usize) -> Cam {
        let f = norm([at[0] - o[0], at[1] - o[1], at[2] - o[2]]);
        let r = norm(cross(f, [0., 1., 0.]));
        Cam { o, r, u: cross(r, f), f, w, h, px: 2.0 * (fov * 0.5).tan() / h as f32 }
    }
    #[inline(always)]
    fn ray(&self, x: F, y: F) -> [F; 3] {
        let a = (x - s(self.w as f32 * 0.5)) * s(self.px);
        let b = (s(self.h as f32 * 0.5) - y) * s(self.px);
        let d: [F; 3] = std::array::from_fn(|i| s(self.f[i]) + a * s(self.r[i]) + b * s(self.u[i]));
        let l = s(1.0) / sq(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
        d.map(|v| v * l)
    }
}
#[inline(always)]
fn sq(a: F) -> F { use std::simd::StdFloat; a.sqrt() }

struct World<'a> { sc: &'a Scene, g: &'a Grid, opt: Opt }
const KEY: [f32; 3] = [1.2, 2.75, 1.4];

impl World<'_> {
    #[inline(always)]
    fn dist(&self, x: F, y: F, z: F, a: M) -> F {
        if self.opt.prune { self.g.dist(&self.sc.prims, x, y, z, a) } else { eval(&self.sc.tape, &self.sc.prims, x, y, z) }
    }
    /// Cone march for a block of pixels; every ray inside the cone is free up to the returned t.
    fn beam(&self, o: [f32; 3], d: [F; 3], cr: f32) -> F { self.beam_v(o, d, s(cr), s(20.0)) }
    fn beam_v(&self, o: [f32; 3], d: [F; 3], cr: F, tmax: F) -> F {
        let mut t = s(0.0);
        let mut a = tmax.simd_gt(t);
        let q = s(1.0) / (s(1.0) + cr);
        for _ in 0..48 {
            let r = self.dist(s(o[0]) + d[0] * t, s(o[1]) + d[1] * t, s(o[2]) + d[2] * t, a) - t * cr;
            a &= r.simd_gt(t * cr * s(0.5) + s(0.002)) & t.simd_lt(tmax);
            if !a.any() { break }
            t = a.select(t + r * q, t);
        }
        t * s(0.998)
    }
    fn march(&self, o: [F; 3], d: [F; 3], t0: F, tmax: F, eps0: f32, eps1: f32, active: M) -> (F, M) { let (t, h, _) = self.march_k(o, d, t0, tmax, eps0, eps1, active); (t, h) }
    fn march_k(&self, o: [F; 3], d: [F; 3], t0: F, tmax: F, eps0: f32, eps1: f32, active: M) -> (F, M, F) {
        let (mut t, mut a, mut hit) = (t0, active, M::splat(false));
        let mut pen = s(1.0);
        let (mut om, mut prev, mut step) = (s(self.opt.relax), s(0.0), s(0.0));
        for _ in 0..112 {
            #[cfg(feature = "stats")]
            STAT.with(|st| { let mut v = st.get(); v[3] += 1; v[4] += a.to_bitmask().count_ones() as u64; st.set(v) });
            let r = self.dist(o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t, a);
            // over-relaxation: if the last two empty spheres do not touch, back up and go plain
            let bad = a & (r + prev).simd_lt(step) & om.simd_gt(s(1.0));
            let h = a & !bad & r.simd_lt(s(eps0) + t * s(eps1));
            hit |= h;
            if eps1 == 0.0 { let q = r * s(70.0) / (t + s(1e-3)); pen = (a & !bad & t.simd_gt(s(0.02)) & q.simd_lt(pen)).select(q, pen); }
            step = bad.select(prev - step, r * om);
            om = bad.select(s(1.0), om);
            prev = bad.select(s(0.0), r);
            t = a.select(t + h.select(r, step), t);
            a &= !h & (t.simd_lt(tmax) | bad);
            if !a.any() { break }
        }
        (t, hit & t.simd_lt(tmax), pen)
    }
    /// Colour, shape id, depth for a packet.
    fn trace(&self, o: [F; 3], d: [F; 3], t0: F, px: f32, active: M, depth: u32) -> ([F; 3], U, F) {
        let (t, hit) = self.march(o, d, t0, s(40.0), 2e-4, px * 0.5, active);
        let (id, n) = if hit.any() { self.surf(&o, &d, t, px, hit) } else { (U::splat(u32::MAX), [s(0.0); 3]) };
        (self.shade(o, d, t, hit, id, n, px, depth, s(1e9), None), id, t)
    }
    fn surf(&self, o: &[F; 3], d: &[F; 3], t: F, px: f32, hit: M) -> (U, [F; 3]) {
        let p: [F; 3] = std::array::from_fn(|i| o[i] + d[i] * t);
        let e = t * s(px * 0.5) + s(3e-4);
        if self.opt.prune { self.g.surface(&self.sc.prims, p, e, hit, self.opt.fastn) } else { self.flat_surface(p, e) }
    }
    /// `shmax`: beyond this distance from the surface the way to the light is already known to be clear.
    fn shade(&self, o: [F; 3], d: [F; 3], t: F, hit: M, id: U, n: [F; 3], px: f32, depth: u32, shmax: F, pre: Option<F>) -> [F; 3] {
        let fogc = [0.62f32, 0.74, 0.82];
        let mut col = fogc.map(s);
        if !hit.any() { return col }
        let p: [F; 3] = std::array::from_fn(|i| o[i] + d[i] * t);
        let mut alb = [[0f32; N]; 3];
        let (mut refl, mut glow) = ([0f32; N], [0f32; N]);
        for i in 0..N { if let Some(m) = self.sc.mats.get(id[i] as usize) { for k in 0..3 { alb[k][i] = m.c[k] } refl[i] = m.refl; glow[i] = m.glow } }
        let (refl, glow) = (F::from_array(refl) * hit.select(s(1.0), s(0.0)), F::from_array(glow));
        let l: [F; 3] = std::array::from_fn(|i| s(KEY[i]) - p[i]);
        let ld = sq(l[0] * l[0] + l[1] * l[1] + l[2] * l[2]);
        let l = l.map(|v| v / ld);
        let mut nl = n[0] * l[0] + n[1] * l[1] + n[2] * l[2];
        nl = nl.simd_gt(s(0.0)).select(nl, s(0.0));
        if let Some(v) = pre { nl *= v } else if self.opt.shadow {
            let a = hit & nl.simd_gt(s(0.0));
            if a.any() {
                let e = s(2e-3) + t * s(px);
                let (_, sh, pen) = timed(5, || self.march_k(std::array::from_fn(|i| p[i] + n[i] * e), l, s(0.0), (ld - s(0.02)).simd_min(shmax), 5e-4, 0.0, a));
                nl = sh.select(s(0.0), if self.opt.geo { a.select(nl * pen, nl) } else { nl });
            }
        }
        // three soft bands, sky/ground fill
        let b = nl * s(3.0);
        let fl = b.cast::<i32>().cast::<f32>();
        let fr = (b - fl) * s(8.0);
        let q = (fl + fr.simd_lt(s(1.0)).select(fr, s(1.0))) * s(1.0 / 3.0) * s(0.85);
        let amb = s(0.34) + n[1] * s(0.12);
        let mut lit = [q + amb, q * s(0.95) + amb, q * s(0.86) + amb * s(1.08)];
        for (gp, gc) in &self.sc.glows {
            let v: [F; 3] = std::array::from_fn(|i| s(gp[i]) - p[i]);
            let r2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2] + s(0.05);
            let c = (n[0] * v[0] + n[1] * v[1] + n[2] * v[2]) / (r2 * sq(r2));
            let c = c.simd_gt(s(0.0)).select(c, s(0.0));
            for k in 0..3 { lit[k] += c * s(gc[k] * 0.35) }
        }
        let mut c: [F; 3] = std::array::from_fn(|k| F::from_array(alb[k]) * (lit[k] + glow));
        let ra = refl.simd_gt(s(0.0));
        if depth > 0 && ra.any() {
            let dn = (d[0] * n[0] + d[1] * n[1] + d[2] * n[2]) * s(2.0);
            let rd: [F; 3] = std::array::from_fn(|i| d[i] - n[i] * dn);
            let e = s(2e-3) + t * s(px);
            let (rc, _, _) = self.trace(std::array::from_fn(|i| p[i] + n[i] * e), rd, s(0.0), px * 2.0, ra, depth - 1);
            for k in 0..3 { c[k] = ra.select(c[k] * (s(1.0) - refl) + rc[k] * refl, c[k]) }
        }
        let f = t * s(0.012);
        for k in 0..3 { col[k] = hit.select(c[k] * (s(1.0) - f) + s(fogc[k]) * f, col[k]) }
        col
    }
    fn flat_surface(&self, p: [F; 3], e: F) -> (U, [F; 3]) {
        let ev = |a: F, b: F, c: F| eval(&self.sc.tape, &self.sc.prims, a, b, c);
        let (_, id) = eval_id(&self.sc.tape, &self.sc.prims, p[0], p[1], p[2]);
        let (a, b, c, d) = (ev(p[0] + e, p[1] - e, p[2] - e), ev(p[0] - e, p[1] - e, p[2] + e), ev(p[0] - e, p[1] + e, p[2] - e), ev(p[0] + e, p[1] + e, p[2] + e));
        let g = [a - b - c + d, c + d - a - b, b + d - a - c];
        let l = s(1.0) / sq(g[0] * g[0] + g[1] * g[1] + g[2] * g[2] + s(1e-20));
        (id, g.map(|v| v * l))
    }
}

unsafe fn put(rgb: &[P<f32>; 3], st: usize, x: usize, y: usize, c: &[F; 3]) {
    for k in 0..3 { for r in 0..PH { let v: Simd<f32, PW> = Simd::from_slice(&c[k].as_array()[r * PW..]); (rgb[k].at((y + r) * st + x) as *mut Simd<f32, PW>).write_unaligned(v) } }
}

struct Renderer { w: usize, h: usize, rgb: [Vec<f32>; 3], t0: Vec<f32>, id: Vec<u32>, tz: Vec<f32>, nr: [Vec<f32>; 3], yuv: Vec<u8>, arenas: Vec<Vec<Ins>>, fixed: Vec<Vec<Ins>>, base: Option<Base>, lhist: [Vec<u32>; 2], lcam: Option<Cam>, hist: [carry::Hist; 2], fno: usize, seen: Vec<Seen>, last: Option<([f32; 3], [f32; 3])> }
/// Everything a 64px tile's pixels depended on last frame: the view cone and up to four light cones.
#[derive(Clone, Default)]
struct Seen { cones: Vec<([f32; 3], [f32; 3], f32, f32, f32)>, moved: bool, refl: bool }
struct Base { ds: Vec<f32>, dc: Vec<f32>, ptr: Vec<*const Ins>, len: Vec<u32>, was: Vec<bool> }
#[derive(Default, Clone, Copy, Debug)]
struct Times { grid: f64, primary: f64, aa: f64, yuv: f64, total: f64, edge: f64, vis: f64, blocks: f64, drawn: f64, carried: f64 }
const T: usize = 64;
const BM: usize = 8;
const PW: usize = 4;
const PH: usize = N / PW;

impl Renderer {
    fn new(w: usize, h: usize, threads: usize) -> Renderer {
        let n = w.next_multiple_of(T) * h.next_multiple_of(T);
        Renderer { w, h, rgb: std::array::from_fn(|_| vec![0.0; n]), t0: vec![0.0; n / BM / BM], id: vec![0; n], tz: vec![0.0; n], nr: std::array::from_fn(|_| vec![0.0; n]), yuv: vec![0; w * h * 3 / 2], arenas: (0..threads).map(|_| Vec::with_capacity(4 << 20)).collect(), fixed: (0..threads).map(|_| Vec::with_capacity(4 << 20)).collect(), base: None, lhist: [vec![2; n], vec![2; n]], lcam: None, hist: [carry::Hist::new(n), carry::Hist::new(n)], fno: 0, seen: vec![], last: None }
    }
    fn frame(&mut self, sc: &Scene, cam: &Cam, opt: Opt, grid: &mut Grid) -> Times {
        let (w, h) = (self.w, self.h);
        let st = w.next_multiple_of(T);
        let (tw, th) = (w.div_ceil(T), h.div_ceil(T));
        let rgb = [P(self.rgb[0].as_mut_ptr()), P(self.rgb[1].as_mut_ptr()), P(self.rgb[2].as_mut_ptr())];
        let bt = P(self.t0.as_mut_ptr());
        let yuv = P(self.yuv.as_mut_ptr());
        let nrb = [P(self.nr[0].as_mut_ptr()), P(self.nr[1].as_mut_ptr()), P(self.nr[2].as_mut_ptr())];
        let (idb, tzb) = (P(self.id.as_mut_ptr()), P(self.tz.as_mut_ptr()));
        let c: [AtomicUsize; 4] = Default::default();
        let carried = AtomicUsize::new(0);
        self.fno += 1; let fno = self.fno;
        let (la, lb) = self.lhist.split_at_mut(1);
        let (lprev, lcur) = (&la[0], P(lb[0].as_mut_ptr()));
        let lcam = self.lcam;
        let (ha, hb) = self.hist.split_at_mut(1);
        let (prev, cur) = (&ha[0], &mut hb[0]);
        let (htex, hobj, hmat) = (P(cur.tex.as_mut_ptr()), P(cur.obj.as_mut_ptr()), P(cur.mat.as_mut_ptr()));
        let (edges, visc) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let bar = Barrier::new(opt.threads);
        let start = Instant::now();
        let obs = tiles::Objs::build(sc);
        let all: Vec<u32> = (0..obs.v.len() as u32).collect();
        // With tile lists the grid only serves reflected rays.
        let grid_on = !opt.tiles || (opt.bounces > 0 && sc.mats.iter().any(|m| m.refl > 0.0));
        // Which grid blocks to rebuild: all of them once, then only those the moving shapes touch or touched.
        let split = opt.cache && opt.prune && grid_on;
        let g: &Grid = grid;
        let (tape, blocks, rebuild): (&[Ins], Vec<u32>, bool) = if !split { (&sc.tape, (0..g.nblocks() as u32).collect(), true) } else {
            let first = self.base.is_none();
            if first {
                let next = AtomicUsize::new(0); let all: Vec<u32> = (0..g.nblocks() as u32).collect();
                let stat = &sc.stat;
                std::thread::scope(|sp| for a in self.fixed.iter_mut() { let (next, all) = (&next, &all); sp.spawn(move || unsafe { g.build_worker(stat, &sc.prims, all, next, a) }); });
                let ds = (0..g.nblocks()).map(|b| g.centre(&sc.stat, &sc.prims, b)).collect();
                self.base = Some(Base { ds, dc: g.dc.clone(), ptr: g.ptr.clone(), len: g.len.clone(), was: vec![false; g.nblocks()] });
            }
            let base = self.base.as_mut().unwrap();
            let now = g.touched(&sc.dynm, &sc.prims, &base.ds);
            for b in 0..now.len() { if base.was[b] && !now[b] { unsafe { g.restore(b, &base.dc, &base.ptr, &base.len) } } }
            let l = (0..now.len() as u32).filter(|&b| now[b as usize]).collect();
            base.was = now;
            (&sc.both, l, true)
        };
        // Fixed camera: redraw only tiles whose cones a moving shape crosses now or crossed last frame.
        let movers: Vec<u32> = all.iter().copied().filter(|&i| { let r = &obs.v[i as usize].tape; sc.moving[r.start] }).collect();
        let same = opt.keep && self.last == Some((cam.o, cam.f)) && self.seen.len() == tw * th;
        self.last = Some((cam.o, cam.f));
        if !same { self.seen = vec![Seen::default(); tw * th] }
        let mut out = vec![];
        let dirty: Vec<bool> = self.seen.iter_mut().map(|e| {
            let now = e.cones.iter().any(|c| { obs.cull(&movers, c.0, c.1, c.2, c.3, c.4, &mut out); !out.is_empty() });
            let d = !same || now || e.moved || e.refl; e.moved = now; d }).collect();
        // experiment: redraw an evenly scattered share of tiles, different each frame
        let dirty = if opt.share < 0.0 || !same { dirty } else { (0..dirty.len()).map(|i| (((i * 7919 + fno * 104729) % 1009) as f32) < opt.share * 1009.0).collect() };
        let ndraw = dirty.iter().filter(|d| **d).count();
        let seen = P(self.seen.as_mut_ptr());
        let lists: Vec<std::sync::OnceLock<Vec<Vec<(f32, u32)>>>> = (0..tw * th).map(|_| Default::default()).collect();
        let world = World { sc, g, opt };
        let pre = start.elapsed().as_secs_f64() * 1e3;
        let work = |arena: &mut Vec<Ins>| -> Times {
            let mut tm = Times::default();
            let mut last = Instant::now();
            let mut lap = |v: &mut f64| { bar.wait(); let n = Instant::now(); *v = (n - last).as_secs_f64() * 1e3; last = n };
            if opt.prune && rebuild && grid_on { unsafe { g.build_worker(tape, &sc.prims, &blocks, &c[0], arena) } }
            lap(&mut tm.grid);
            let co = cam.o.map(s);
            let mut ncarry = 0usize;
            let mut gb: Vec<(usize, usize, [F; 3], F, M, U, [F; 3])> = Vec::with_capacity(T * T / N);
            loop {
                let ti = c[1].fetch_add(1, Relaxed);
                if ti >= tw * th { break }
                if !dirty[ti] { continue }
                let (x0, y0) = (ti % tw * T, ti / tw * T);
                let nb = T / BM;
                if opt.tiles {
                    let dir = |x: usize, y: usize, q: usize| { let d = cam.ray(s((x + q / 2) as f32), s((y + q / 2) as f32)); [d[0][0], d[1][0], d[2][0]] };
                    let (mut big, mut sm) = (vec![], vec![]);
                    timed(0, || obs.cull(&all, cam.o, dir(x0, y0, T), cam.px * T as f32 * 0.7072, 40.0, 0.0, &mut big));
                    let mut cones = vec![(cam.o, dir(x0, y0, T), cam.px * T as f32 * 0.7072, 40.0, 0.0)];
                    let mut big: Vec<u32> = big.iter().map(|v: &(f32, u32)| v.1).collect();
                    big.sort_unstable();
                    let mut keep: Vec<Vec<(f32, u32)>> = Vec::with_capacity(nb * nb);
                    type Pk = [([F; 3], F, U, U, [F; 3], Option<[F; 3]>); BM * BM / N];
                    let mut gbuf: Vec<(usize, usize, Pk, [f32; 3], [f32; 3], bool)> = Vec::with_capacity(nb * nb);
                    let cone = |lo: &[f32; 3], hi: &[f32; 3]| {
                        let v: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5 - KEY[k]);
                        let r = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt() * 0.5 + 0.006;
                        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                        (v.map(|a| a / len), r / (len - r).max(0.05), len + r, len / tiles::SOFT)
                    };
                    for b in 0..nb * nb {
                        let (bx, by) = (x0 + b % nb * BM, y0 + b / nb * BM);
                        if bx >= w || by >= h { keep.push(vec![]); continue }
                        let mut li = vec![];
                        timed(0, || obs.cull(&big, cam.o, dir(bx, by, BM), cam.px * BM as f32 * 0.7072, 40.0, 0.0, &mut li));
                        let mut pk: Pk = [(co, s(0.0), U::splat(0), U::splat(0), co, None); BM * BM / N];
                        let (mut wl, mut wh) = ([1e9f32; 3], [-1e9f32; 3]);
                        for (q, pk) in pk.iter_mut().enumerate() {
                            let (x, y) = (bx + q % (BM / PW) * PW, by + q / (BM / PW) * PH);
                            let d = cam.ray(F::from_array(std::array::from_fn(|i| (x + i % PW) as f32 + 0.5)), F::from_array(std::array::from_fn(|i| (y + i / PW) as f32 + 0.5)));
                            let (t, oid) = timed(1, || tiles::nearest(sc, &obs, &li, &co, &d, 2e-4, cam.px * 0.5));
                            if opt.carry || opt.light { let m: M = oid.simd_ne(U::splat(u32::MAX)).cast(); for k in 0..3 { let p = co[k] + d[k] * t; wl[k] = wl[k].min(m.select(p, s(1e9)).reduce_min()); wh[k] = wh[k].max(m.select(p, s(-1e9)).reduce_max()) } }
                            pk.0 = d; pk.1 = t; pk.2 = oid;
                        }
                        // Could a moving shape shade this block, now? (Whether it could last frame is recorded in the history.)
                        let touched = (opt.carry || opt.light) && opt.shadow && wl[0] <= wh[0] && { let c = cone(&wl, &wh); obs.cull(&movers, KEY, c.0, c.1, c.2, c.3, &mut sm); !sm.is_empty() };
                        let askl = if opt.light && opt.shadow && !touched { lcam.as_ref() } else { None };
                        let ask = opt.carry && !touched && (bx / BM * 7 + by / BM * 13 + fno) % opt.refresh != 0;
                        let (mut lo, mut hi) = ([1e9f32; 3], [-1e9f32; 3]);
                        for (q, pk) in pk.iter_mut().enumerate() {
                            let (x, y) = (bx + q % (BM / PW) * PW, by + q / (BM / PW) * PH);
                            let (d, t, oid) = (pk.0, pk.1, pk.2);
                            let p: [F; 3] = std::array::from_fn(|k| co[k] + d[k] * t);
                            if ask { if let Some((c, n, id)) = timed(6, || unsafe { carry::look(prev, st, &p, oid, opt.tol) }) {
                                *pk = (d, t, oid, id, n, Some(c));
                                ncarry += N;
                                unsafe { for r in 0..PH.min(h - y) { for i in 0..PW { idb.set((y + r) * st + x + i, id[r * PW + i]); tzb.set((y + r) * st + x + i, t[r * PW + i]) } } put(&nrb, st, x, y, &n) }
                                continue;
                            } }
                            let (id, n) = timed(2, || tiles::surface(sc, &obs, &p, t * s(cam.px * 0.5) + s(3e-4), oid, opt.tidy));
                            let l = (s(KEY[0]) - p[0]) * n[0] + (s(KEY[1]) - p[1]) * n[1] + (s(KEY[2]) - p[2]) * n[2];
                            let m = l.simd_gt(s(0.0));
                            let m = m & oid.simd_ne(U::splat(u32::MAX)).cast();
                            if let Some(c) = askl { if let Some(v) = timed(6, || unsafe { carry::look_light(lprev, c, st, &p, oid, m) }) {
                                ncarry += N; *pk = (d, t, oid, id, n, Some([v; 3]));
                                unsafe { for r in 0..PH.min(h - y) { for i in 0..PW { idb.set((y + r) * st + x + i, id[r * PW + i]); tzb.set((y + r) * st + x + i, t[r * PW + i]) } } put(&nrb, st, x, y, &n) }
                                continue;
                            } }
                            for k in 0..3 { lo[k] = lo[k].min(m.select(p[k], s(1e9)).reduce_min()); hi[k] = hi[k].max(m.select(p[k], s(-1e9)).reduce_max()) }
                            *pk = (d, t, oid, id, n, None);
                            unsafe { for r in 0..PH.min(h - y) { for i in 0..PW { idb.set((y + r) * st + x + i, id[r * PW + i]); tzb.set((y + r) * st + x + i, t[r * PW + i]) } } put(&nrb, st, x, y, &n) }
                        }
                        gbuf.push((bx, by, pk, lo, hi, touched));
                        keep.push(li);
                    }
                    // Shadow casters: narrow the whole scene to groups of 2x2 blocks' parents, then to each block.
                    let mut quads: [Vec<u32>; 4] = Default::default();
                    if opt.shadow { for (qi, qd) in quads.iter_mut().enumerate() {
                        let (mut lo, mut hi) = ([1e9f32; 3], [-1e9f32; 3]);
                        for g in &gbuf { if ((g.0 - x0) / (T / 2)) + 2 * ((g.1 - y0) / (T / 2)) == qi { for k in 0..3 { lo[k] = lo[k].min(g.3[k]); hi[k] = hi[k].max(g.4[k]) } } }
                        if lo[0] <= hi[0] { let c = cone(&lo, &hi); timed(3, || obs.cull(&all, KEY, c.0, c.1, c.2, c.3, &mut sm)); cones.push((KEY, c.0, c.1, c.2, c.3)); *qd = sm.iter().map(|v| v.1).collect(); qd.sort_unstable(); }
                    } }
                    for (bx, by, pk, lo, hi, touched) in &gbuf {
                        let (bx, by) = (*bx, *by);
                        let shadows = opt.shadow && lo[0] <= hi[0];
                        if shadows {
                            let c = cone(lo, hi);
                            timed(3, || obs.cull(&quads[(bx - x0) / (T / 2) + 2 * ((by - y0) / (T / 2))], KEY, c.0, c.1, c.2, c.3, &mut sm));
                        }
                        for (q, (d, t, oid, id, n, old)) in pk.iter().enumerate() {
                            let (x, y) = (bx + q % (BM / PW) * PW, by + q / (BM / PW) * PH);
                            const FOG: [f32; 3] = [0.62, 0.74, 0.82];
                            let hit: M = oid.simd_ne(U::splat(u32::MAX)).cast();
                            let f = hit.select(*t * s(0.012), s(1.0));
                            let iz = s(1.0) / (*t * (d[0] * s(cam.f[0]) + d[1] * s(cam.f[1]) + d[2] * s(cam.f[2])));
                            if let (Some(c), false) = (old, opt.light) {
                                let out: [F; 3] = std::array::from_fn(|k| c[k] * (s(1.0) - f) + s(FOG[k]) * f);
                                unsafe { put(&rgb, st, x, y, &out); timed(7, || carry::store(&htex, &hobj, &hmat, y * st + x, st, PW, c, n, iz, *oid, *id, M::splat(true))) }
                                continue;
                            }
                            let pre = if !opt.shadow { s(1.0) } else if let Some(v) = old { v[0] } else if !shadows { s(0.0) } else { timed(5, || {
                                let e = s(2e-3) + *t * s(cam.px);
                                let p: [F; 3] = std::array::from_fn(|k| co[k] + d[k] * *t + n[k] * e);
                                let l: [F; 3] = std::array::from_fn(|k| s(KEY[k]) - p[k]);
                                let ld = sq(l[0] * l[0] + l[1] * l[1] + l[2] * l[2]);
                                let act = (l[0] * n[0] + l[1] * n[1] + l[2] * n[2]).simd_gt(s(0.0)) & oid.simd_ne(U::splat(u32::MAX)).cast();
                                tiles::lit(sc, &obs, &sm, &p, &l.map(|v| v / ld), ld - s(0.02), *oid, act) }) };
                            let c = timed(4, || world.shade(co, *d, *t, oid.simd_ne(U::splat(u32::MAX)).cast(), *id, *n, cam.px, opt.bounces, s(1e9), Some(pre)));
                            unsafe { put(&rgb, st, x, y, &c) }
                            if opt.light {
                                let faces = ((s(KEY[0]) - co[0] - d[0] * *t) * n[0] + (s(KEY[1]) - co[1] - d[1] * *t) * n[1] + (s(KEY[2]) - co[2] - d[2] * *t) * n[2]).simd_gt(s(0.0));
                                let mv = M::from_array(std::array::from_fn(|i| oid[i] != u32::MAX && sc.moving[obs.v[oid[i] as usize].tape.start]));
                                let v = timed(7, || carry::pack(iz, *oid, pre, M::splat(!touched) & faces & !mv));
                                for r in 0..PH { for i in 0..PW { unsafe { lcur.set((y + r) * st + x + i, v[r * PW + i]) } } }
                            }
                            if opt.carry {
                                let raw: [F; 3] = std::array::from_fn(|k| (c[k] - s(FOG[k]) * f) / (s(1.0) - f).simd_max(s(1e-3)));
                                let lend = M::from_array(std::array::from_fn(|i| !touched && oid[i] != u32::MAX && !sc.moving[obs.v[oid[i] as usize].tape.start] && sc.mats.get(id[i] as usize).is_some_and(|m| m.refl == 0.0)));
                                unsafe { timed(7, || carry::store(&htex, &hobj, &hmat, y * st + x, st, PW, &raw, n, iz, *oid, *id, lend)) }
                            }
                        }
                    }
                    let refl = gbuf.iter().any(|g| g.2.iter().any(|k| k.3.as_array().iter().any(|&i| sc.mats.get(i as usize).is_some_and(|m| m.refl > 0.0))));
                    unsafe { let e = &mut *seen.at(ti); e.cones = cones; e.refl = refl && opt.bounces > 0; }
                    let _ = lists[ti].set(keep);
                    continue;
                }
                if opt.beam { for b in (0..nb * nb).step_by(N) {
                    let bx = F::from_array(std::array::from_fn(|i| (x0 + (b + i) % nb * BM + BM / 2) as f32));
                    let by = F::from_array(std::array::from_fn(|i| (y0 + (b + i) / nb * BM + BM / 2) as f32));
                    let t = timed(0, || world.beam(cam.o, cam.ray(bx, by), cam.px * BM as f32 * 0.7072));
                    for i in 0..N { unsafe { bt.set((y0 / BM + (b + i) / nb) * (st / BM) + x0 / BM + (b + i) % nb, t[i]) } }
                } }
                let deferred = opt.shbeam && opt.shadow;
                gb.clear();
                for y in (y0..(y0 + T).min(h)).step_by(PH) { for x in (x0..(x0 + T).min(w)).step_by(PW) {
                    let fx = F::from_array(std::array::from_fn(|i| (x + i % PW) as f32 + 0.5));
                    let fy = F::from_array(std::array::from_fn(|i| (y + i / PW) as f32 + 0.5));
                    let t = if opt.beam { unsafe { *bt.at(y / BM * (st / BM) + x / BM) } } else { 0.0 };
                    let d = cam.ray(fx, fy);
                    let (t, hit) = timed(1, || world.march(co, d, s(t), s(40.0), 2e-4, cam.px * 0.5, M::splat(true)));
                    let (id, n) = timed(2, || if hit.any() { world.surf(&co, &d, t, cam.px, hit) } else { (U::splat(u32::MAX), [s(0.0); 3]) });
                    if deferred { gb.push((x, y, d, t, hit, id, n)) } else {
                        let c = world.shade(co, d, t, hit, id, n, cam.px, opt.bounces, s(1e9), None);
                        unsafe { put(&rgb, st, x, y, &c) }
                    }
                    unsafe { for r in 0..PH { for i in 0..PW { idb.set((y + r) * st + x + i, id[r * PW + i]); tzb.set((y + r) * st + x + i, t[r * PW + i]) } } if opt.geo { put(&nrb, st, x, y, &n) } }
                } }
                if deferred {
                    // One cone per 8x8 block from the light to the block's lit points tells how much of each shadow ray is already clear.
                    let mut lo = [[1e9f32; 3]; 64]; let mut hi = [[-1e9f32; 3]; 64];
                    for (x, y, d, t, hit, _, _) in &gb { if hit.any() {
                        let b = (y - y0) / BM * nb + (x - x0) / BM;
                        for k in 0..3 { let p = co[k] + d[k] * *t; lo[b][k] = lo[b][k].min(hit.select(p, s(1e9)).reduce_min()); hi[b][k] = hi[b][k].max(hit.select(p, s(-1e9)).reduce_max()); }
                    } }
                    let mut clear = [0f32; 64];
                    for b in (0..64).step_by(N) {
                        let mut dir = [[0f32; N]; 3]; let mut cr = [1.0f32; N];
                        for i in 0..N { let (l, h) = (lo[b + i], hi[b + i]); if l[0] > h[0] { continue }
                            let v: [f32; 3] = std::array::from_fn(|k| (l[k] + h[k]) * 0.5 - KEY[k]);
                            let r = ((h[0] - l[0]).powi(2) + (h[1] - l[1]).powi(2) + (h[2] - l[2]).powi(2)).sqrt() * 0.5 + 0.004;
                            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                            for k in 0..3 { dir[k][i] = v[k] / len } cr[i] = r / (len - r).max(0.05) }
                        let far = F::from_array(std::array::from_fn(|i| if lo[b + i][0] > hi[b + i][0] { 0.0 } else { 20.0 }));
                        let t = timed(3, || world.beam_v(KEY, dir.map(F::from_array), F::from_array(cr), far));
                        for i in 0..N { clear[b + i] = t[i] }
                    }
                    for (x, y, d, t, hit, id, n) in &gb {
                        let cl = clear[(y - y0) / BM * nb + (x - x0) / BM];
                        let l: [F; 3] = std::array::from_fn(|k| s(KEY[k]) - co[k] - d[k] * *t);
                        let ld = sq(l[0] * l[0] + l[1] * l[1] + l[2] * l[2]);
                        let c = timed(4, || world.shade(co, *d, *t, *hit, *id, *n, cam.px, opt.bounces, ld - s(cl), None));
                        unsafe { put(&rgb, st, *x, *y, &c) }
                    }
                }
            }
            carried.fetch_add(ncarry, Relaxed);
            lap(&mut tm.primary);
            if opt.aa {
                // Pixels that differ from a neighbour get 4 new samples. Marks are read before any write (two sub-phases).
                let mut list: Vec<u32> = Vec::new();
                loop {
                    let ti = c[2].fetch_add(1, Relaxed);
                    if ti >= tw * th { break }
                    if !dirty[ti] { continue }
                    let (x0, y0) = (ti % tw * T, ti / tw * T);
                    let mut rows = [0u64; T];
                    for y in y0.max(1)..(y0 + T).min(h - 1) {
                        let mut e = [false; T];
                        if opt.geo { let e = &mut e; timed(8, || unsafe {
                            let ld = |p: &P<f32>, q: usize| (p.at(q) as *const F).read_unaligned();
                            let li = |q: usize| (idb.at(q) as *const U).read_unaligned();
                            for i in (0..T).step_by(N) {
                                let q = y * st + (x0 + i).clamp(1, w - 1 - N);
                                let off = q - (y * st + x0);
                                let (id, n) = (li(q), [ld(&nrb[0], q), ld(&nrb[1], q), ld(&nrb[2], q)]);
                                let (mut diff, mut low) = (id.simd_ne(id), s(1.0));
                                for z in [q - 1, q + 1, q - st, q + st] {
                                    diff |= li(z).simd_ne(id);
                                    low = low.simd_min(n[0] * ld(&nrb[0], z) + n[1] * ld(&nrb[1], z) + n[2] * ld(&nrb[2], z));
                                }
                                let m = diff | (low.simd_lt(s(0.9)).cast() & id.simd_ne(U::splat(u32::MAX)));
                                let mut b = m.to_bitmask() as u64;
                                while b != 0 { let j = off + b.trailing_zeros() as usize; if j < T { e[j] = true } b &= b - 1 }
                            }
                        }) } else { for k in 0..3 { unsafe {
                            let r = |yy: usize, xx: usize| *rgb[k].at(yy * st + xx);
                            for (i, e) in e.iter_mut().enumerate() { let x = (x0 + i).clamp(1, w - 2); let v = r(y, x);
                                let m = (v - r(y, x - 1)).abs().max((v - r(y, x + 1)).abs()).max((v - r(y - 1, x)).abs()).max((v - r(y + 1, x)).abs());
                                *e |= m > 0.05 }
                        } } }
                        if opt.tidy { let mut b = 0u64; for i in 0..T.min(w - x0) { b |= (e[i] as u64) << i } rows[y - y0] = b } else { for i in 0..T.min(w - x0) { if e[i] { list.push((y * st + x0 + i) as u32) } } }
                    }
                    if opt.tidy { for by in 0..T / BM { let any = (0..BM).fold(0, |a, r| a | rows[by * BM + r]); if any == 0 { continue } for bx in 0..T / BM { if any >> (bx * BM) & 0xff == 0 { continue } for r in 0..BM { let mut m = rows[by * BM + r] >> (bx * BM) & 0xff; while m != 0 { list.push(((y0 + by * BM + r) * st + x0 + bx * BM + m.trailing_zeros() as usize) as u32); m &= m - 1 } } } } }
                }
                edges.fetch_add(list.len(), Relaxed);
                bar.wait();
                const O: [(f32, f32); 4] = [(0.375, 0.125), (0.875, 0.375), (0.125, 0.625), (0.625, 0.875)];
                if opt.reuse && !opt.tidy { timed(9, || list.sort_unstable_by_key(|&i| { let (x, y) = (i as usize % st, i as usize / st); (y / BM * (st / BM) + x / BM, y, x) })) }
                // Shape edges: retrace visibility only and borrow the colour of the neighbour that shows the same shape.
                let (vis, full): (Vec<u32>, Vec<u32>) = list.iter().partition(|&&i| opt.geo || opt.reuse && unsafe {
                    let i = i as usize; let v = *idb.at(i);
                    v != *idb.at(i - 1) || v != *idb.at(i + 1) || v != *idb.at(i - st) || v != *idb.at(i + st) });
                visc.fetch_add(vis.len(), Relaxed);
                let mut res: Vec<(u32, [f32; 3])> = Vec::with_capacity(list.len());
                for (set, isv) in [(&vis, true), (&full, false)] { for ch in set.chunk_by(|a, b| !opt.tiles || { let q = |i: u32| { let i = i as usize; i / st / BM * (st / BM) + i % st / BM }; q(*a) == q(*b) }).flat_map(|c| c.chunks(N / 4)) {
                    let g = |i: usize| ch[(i / 4).min(ch.len() - 1)] as usize;
                    let fx = F::from_array(std::array::from_fn(|i| (g(i) % st) as f32 + O[i % 4].0));
                    let fy = F::from_array(std::array::from_fn(|i| (g(i) / st) as f32 + O[i % 4].1));
                    let t = F::from_array(std::array::from_fn(|i| if opt.beam { unsafe { *bt.at(g(i) / st / BM * (st / BM) + g(i) % st / BM) } } else { 0.0 }));
                    let d = cam.ray(fx, fy);
                    let col = if isv {
                        let (t, id) = if opt.tiles {
                            // all samples of one 8x8 block share its list; other blocks in the packet are masked in turn
                            let blk: [usize; N] = std::array::from_fn(|i| g(i) / st / BM * (st / BM) + g(i) % st / BM);
                            let (mut t, mut o) = (s(40.0), U::splat(u32::MAX));
                            for i in 0..N { if blk[..i].contains(&blk[i]) { continue }
                                let (bx, by) = (blk[i] % (st / BM), blk[i] / (st / BM)); let nb = T / BM;
                                let li = &lists[by / nb * tw + bx / nb].get().unwrap()[by % nb * nb + bx % nb];
                                let (t2, o2) = timed(10, || tiles::nearest(sc, &obs, li, &co, &d, 2e-4, cam.px * 0.5));
                                let m = M::from_array(std::array::from_fn(|j| blk[j] == blk[i]));
                                t = m.select(t2, t); o = m.select(o2, o); }
                            let id = U::from_array(std::array::from_fn(|i| if o[i] == u32::MAX { u32::MAX } else { let ob = &obs.v[o[i] as usize]; if ob.kind == Kind::Merge { u32::MAX - 1 } else { ob.prim } }));
                            (t, id)
                        } else {
                            let (t, hit) = world.march(co, d, t, s(40.0), 2e-4, cam.px * 0.5, M::splat(true));
                            (t, world.g.id(&sc.prims, std::array::from_fn(|k| co[k] + d[k] * t), hit))
                        };
                        let mut c = [[0f32; N]; 3];
                        if opt.geo && opt.tiles { timed(11, || {
                            let ty = |v: f32| Simd::<f32, 4>::splat(v);
                            let v3 = |a: &F, j: usize| Simd::<f32, 4>::from_slice(&a.as_array()[j * 4..]);
                            for j in 0..ch.len() { let q = g(j * 4);
                                let tt = v3(&t, j); let p: [Simd<f32, 4>; 3] = std::array::from_fn(|k| v3(&d[k], j) * tt);
                                let sid = Simd::<u32, 4>::from_slice(&id.as_array()[j * 4..]);
                                let grp = sid.simd_eq(Simd::splat(u32::MAX - 1));
                                let mut best = ty(f32::MAX); let mut col = [ty(0.0); 3];
                                for (dy, dx) in [(0, 0), (0, 1), (0, usize::MAX), (st, 0), (usize::MAX - st + 1, 0), (st, 1), (st, usize::MAX), (usize::MAX - st + 1, 1), (usize::MAX - st + 1, usize::MAX)].into_iter().take(if opt.tidy { 5 } else { 9 }) { { let z = q.wrapping_add(dy).wrapping_add(dx); unsafe {
                                    let (jx, jy) = (((z % st) as f32 + 0.5 - w as f32 * 0.5) * cam.px, (h as f32 * 0.5 - (z / st) as f32 - 0.5) * cam.px);
                                    let l = *tzb.at(z) / (1.0 + jx * jx + jy * jy).sqrt();
                                    let mut e = ty(0.0);
                                    for k in 0..3 { e += (p[k] - ty((cam.f[k] + jx * cam.r[k] + jy * cam.u[k]) * l)) * ty(*nrb[k].at(z)) }
                                    let zi = *idb.at(z);
                                    let same = sid.simd_eq(Simd::splat(zi)) | (grp & Simd::splat(zi).simd_ne(Simd::splat(u32::MAX)));
                                    let (px, py) = ((z % st) as f32 - (q % st) as f32 + 0.5, (z / st) as f32 - (q / st) as f32 + 0.5);
                                    let near = (Simd::from_array(O.map(|o| o.0)) - ty(px)).abs() + (Simd::from_array(O.map(|o| o.1)) - ty(py)).abs();
                                    let e = same.select(e.abs() + near * tt * ty(cam.px * 0.25), ty(100.0) + (tt - ty(*tzb.at(z))).abs());
                                    let m = e.simd_lt(best); best = m.select(e, best);
                                    for k in 0..3 { col[k] = m.select(ty(*rgb[k].at(z)), col[k]) }
                                } } }
                                for k in 0..3 { c[k][j * 4..j * 4 + 4].copy_from_slice(col[k].as_array()) }
                            }
                            for k in 0..3 { for i in ch.len() * 4..N { c[k][i] = 0.0 } } })
                        } else { for i in 0..N { let q = g(i); let (mut best, mut at) = (f32::MAX, q);
                            for dy in [0, st, usize::MAX - st + 1] { for dx in [0, 1, usize::MAX] { let j = q.wrapping_add(dy).wrapping_add(dx);
                                let e = unsafe { let m = if *idb.at(j) == id[i] || (id[i] == u32::MAX - 1 && *idb.at(j) != u32::MAX) { 0.0 } else { 100.0 };
                                    if opt.geo && id[i] != u32::MAX { // distance from the sample to the neighbour's tangent plane
                                        let (jx, jy) = ((j % st) as f32 + 0.5 - w as f32 * 0.5, h as f32 * 0.5 - (j / st) as f32 - 0.5);
                                        let v: [f32; 3] = std::array::from_fn(|k| cam.f[k] + jx * cam.px * cam.r[k] + jy * cam.px * cam.u[k]);
                                        let l = *tzb.at(j) / (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                                        m + (0..3).map(|k| (cam.o[k] + d[k][i] * t[i] - cam.o[k] - v[k] * l) * *nrb[k].at(j)).sum::<f32>().abs()
                                    } else { m + (*tzb.at(j) - t[i]).abs() } };
                                if e < best { best = e; at = j } } }
                            for k in 0..3 { c[k][i] = unsafe { *rgb[k].at(at) } } } }
                        c.map(F::from_array)
                    } else { world.trace(co, d, t, cam.px, M::splat(true), opt.bounces).0 };
                    for (j, &i) in ch.iter().enumerate() { res.push((i, std::array::from_fn(|k| { let v = &col[k].as_array()[j * 4..j * 4 + 4]; (v[0] + v[1] + v[2] + v[3]) * 0.25 }))) }
                } }
                bar.wait();
                for (i, c) in res { for k in 0..3 { unsafe { rgb[k].set(i as usize, c[k]) } } }
            }
            lap(&mut tm.aa);
            loop {
                let r = c[3].fetch_add(1, Relaxed);
                if r * 16 >= h { break }
                for y in (r * 16..(r * 16 + 16).min(h)).step_by(2) { unsafe { to_yuv(&rgb, st, w, h, y, &yuv) } }
            }
            lap(&mut tm.yuv);
            #[cfg(feature = "stats")]
            PH_T.with(|c| { for (a, b) in PTOT.iter().zip(c.get()) { a.fetch_add(b, Relaxed); } c.set([0; 12]) });
            #[cfg(feature = "stats")]
            STAT.with(|st| { for (a, b) in TOT.iter().zip(st.get()) { a.fetch_add(b, std::sync::atomic::Ordering::Relaxed); } st.set([0; 6]) });
            tm
        };
        let mut tm = std::thread::scope(|sp| {
            let mut it = self.arenas.iter_mut();
            let first = it.next().unwrap();
            for a in it { let w = &work; sp.spawn(move || w(a)); }
            work(first)
        });
        tm.grid += pre;
        tm.total = start.elapsed().as_secs_f64() * 1e3;
        tm.drawn = ndraw as f64 / (tw * th) as f64;
        tm.carried = carried.load(Relaxed) as f64 / (w * h) as f64;
        self.lhist.swap(0, 1);
        self.lcam = opt.light.then_some(*cam);
        self.hist.swap(0, 1);
        self.hist[0].cam = opt.carry.then_some(*cam);
        tm.vis = visc.load(Relaxed) as f64 / (w * h) as f64;
        tm.blocks = blocks.len() as f64 / g.nblocks() as f64;
        tm.edge = edges.load(Relaxed) as f64 / (w * h) as f64;
        tm
    }
}
/// Two rows of linear RGB to BT.709 limited-range 4:2:0.
unsafe fn to_yuv(rgb: &[P<f32>; 3], st: usize, w: usize, h: usize, y: usize, out: &P<u8>) {
    let sl = |k: usize, r: usize| std::slice::from_raw_parts(rgb[k].at(r * st), w);
    let mut enc = [[[0f32; 8192]; 3]; 2];
    for r in 0..2 {
        for k in 0..3 { for (o, i) in enc[r][k][..w].iter_mut().zip(sl(k, y + r)) { *o = i.max(0.0).min(1.0).sqrt() } }
        let yo = std::slice::from_raw_parts_mut(out.at((y + r) * w), w);
        let [a, b, c] = &enc[r];
        for x in 0..w { yo[x] = (16.5 + 219.0 * (0.2126 * a[x] + 0.7152 * b[x] + 0.0722 * c[x])).to_int_unchecked::<i32>() as u8 }
    }
    let uo = std::slice::from_raw_parts_mut(out.at(w * h + y / 2 * (w / 2)), w / 2);
    let vo = std::slice::from_raw_parts_mut(out.at(w * h + w * h / 4 + y / 2 * (w / 2)), w / 2);
    for x in 0..w / 2 {
        let q = |k: usize| (enc[0][k][2 * x] + enc[0][k][2 * x + 1] + enc[1][k][2 * x] + enc[1][k][2 * x + 1]) * 0.25;
        let (r, g, b) = (q(0), q(1), q(2));
        uo[x] = (128.5 + 224.0 * (-0.1146 * r - 0.3854 * g + 0.5 * b)).to_int_unchecked::<i32>() as u8;
        vo[x] = (128.5 + 224.0 * (0.5 * r - 0.4542 * g - 0.0458 * b)).to_int_unchecked::<i32>() as u8;
    }
}

fn camera(level: Level, mode: &str, t: f32, w: usize, h: usize) -> Cam {
    if level == Level::Light { let a = if mode == "still" { 0. } else { t * 0.15 }; return Cam::look([0.6 * a.sin() + 0.1, 1.75, -0.2], [0., 1.3, -2.6], 1.0, w, h) }
    if mode == "still" { return Cam::look([-3.0, 2.2, 3.1], [0.6, 0.8, -0.8], 1.15, w, h) }
    let a = 0.7 + t * 0.1;
    Cam::look([-3.3 * a.cos(), 2.0, 3.0 * a.sin()], [0.3, 0.8, -0.4], 1.15, w, h)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str, d: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned().unwrap_or(d.into());
    let has = |k: &str| a.iter().any(|x| x == k);
    let level = match get("--level", "medium").as_str() { "light" => Level::Light, "heavy" => Level::Heavy, _ => Level::Medium };
    let h: usize = get("--h", "1080").parse().unwrap();
    let w = h * 16 / 9;
    let threads: usize = get("--threads", "4").parse().unwrap();
    let fin = !has("--draft");
    let opt = Opt { shadow: fin && !has("--noshadow"), aa: fin && !has("--noaa"), bounces: if fin { 4 } else { 2 }, beam: !has("--nobeam"), prune: !has("--noprune"), threads, h: get("--cell", "0.125").parse().unwrap(),
        relax: get("--relax", if has("--base") { "1" } else { "1.3" }).parse().unwrap(), fastn: !has("--base") && !has("--nofastn"), shbeam: !has("--base") && !has("--noshbeam"),
        reuse: !has("--base") && !has("--noreuse"), cache: !has("--base") && !has("--nocache"), geo: !has("--base") && !has("--nogeo"), tiles: !has("--base") && !has("--grid"), keep: has("--keep"), carry: has("--carry-colour"), light: has("--carry"), tidy: !has("--untidy"), tol: get("--tol", "0.04").parse().unwrap(), refresh: get("--refresh", "24").parse().unwrap(), share: get("--share", "-1").parse().unwrap() };
    assert!(!(opt.keep && (opt.light || opt.carry)), "--keep and --carry do not combine: skipped tiles leave no history");
    let speed: f32 = get("--speed", "1").parse().unwrap();
    let frames: usize = get("--frames", "20").parse().unwrap();
    let mode = get("--cam", "orbit");
    let from: usize = get("--start", "0").parse().unwrap();
    let mut r = Renderer::new(w, h, threads);
    let sc = Scene::build(level, 0.0);
    let mut g = Grid::new(sc.lo, sc.hi, opt.h);
    match a[1].as_str() {
        "bench" => {
            let mut v = vec![];
            for i in 0..frames + 2 { let t = i as f32 / 30.0; let sc = Scene::build(level, t); let tm = r.frame(&sc, &camera(level, &mode, t * speed, w, h), opt, &mut g); if i >= 2 { v.push(tm) } }
            let med = |f: fn(&Times) -> f64| { let mut q: Vec<f64> = v.iter().map(f).collect(); q.sort_by(f64::total_cmp); q[q.len() / 2] };
            let tot = med(|t| t.total);
            println!("{:6} {}x{} N={} {} shapes={} grid={:.2} primary={:.2} aa={:.2} yuv={:.2} total={:.2} ms edge={:.1}% (vis {:.1}%) tiles drawn={:.0}% carried={:.0}% ns/px-core={:.1}", get("--level", "medium"), w, h, N, a[2..].join(" "), sc.prims.len(), med(|t| t.grid), med(|t| t.primary), med(|t| t.aa), med(|t| t.yuv), tot, med(|t| t.edge) * 100.0, med(|t| t.vis) * 100.0, med(|t| t.drawn) * 100.0, med(|t| t.carried) * 100.0, tot * 1e6 * threads as f64 / (w * h) as f64);
            #[cfg(feature = "stats")]
            { let t: Vec<f64> = TOT.iter().map(|a| a.load(Relaxed) as f64 / (frames + 2) as f64 / (w * h) as f64).collect();
              println!("  per pixel: tape evals {:.3} (avg tape len {:.2}, avg useful lanes {:.1}/{}), march iters {:.2}, lane occupancy {:.0}%", t[0], t[1] / t[0], t[2] / t[0], N, t[3] * N as f64, 100.0 * t[4] / t[3] / N as f64); 
              let q: Vec<f64> = PTOT.iter().map(|a| a.load(Relaxed) as f64 / 2.1e6 / (frames + 2) as f64).collect();
              println!("  core-ms per frame: tile cones {:.1}, primary march {:.1}, id+normal {:.1}, light cones {:.1}, shade {:.1} shadow march {:.1}, carry lookup {:.1}, store {:.1}; smoothing: find edges {:.1}, sort {:.1}, samples {:.1}, pick colour {:.1}", q[0], q[1], q[2], q[3], q[4], q[5], q[6], q[7], q[8], q[9], q[10], q[11]);
              let n: Vec<u32> = g.len.iter().copied().filter(|v| *v > 0).collect(); if n.is_empty() { return } println!("  grid: {} cells, {:.1}% near, near-cell tape mean {:.2} max {}", g.len.len(), 100.0 * n.len() as f64 / g.len.len() as f64, n.iter().sum::<u32>() as f64 / n.len() as f64, n.iter().max().unwrap()) }
        }
        "ppm" => {
            let t: f32 = get("--time", "1").parse().unwrap();
            let sc = Scene::build(level, t);
            r.frame(&sc, &camera(level, &mode, t * speed, w, h), opt, &mut g);
            let st = w.next_multiple_of(T);
            let mut o = format!("P6\n{w} {h}\n255\n").into_bytes();
            for y in 0..h { for x in 0..w { for k in 0..3 { o.push((r.rgb[k][y * st + x].clamp(0., 1.).sqrt() * 255.0 + 0.5) as u8) } } }
            std::fs::write(get("--out", "out.ppm"), o).unwrap();
        }
        "y4m" => {
            let mut o = std::io::stdout().lock();
            write!(o, "YUV4MPEG2 W{w} H{h} F30:1 Ip A1:1 C420jpeg\n").unwrap();
            let (mut rt, s0) = (0.0, Instant::now());
            for i in from..from + frames { let t = i as f32 / 30.0; let sc = Scene::build(level, t); rt += r.frame(&sc, &camera(level, &mode, t * speed, w, h), opt, &mut g).total; o.write_all(b"FRAME\n").unwrap(); o.write_all(&r.yuv).unwrap() }
            eprintln!("rendered {frames} frames: render {:.2} ms/frame, wall {:.2} s", rt / frames as f64, s0.elapsed().as_secs_f64());
        }
        c => panic!("unknown command {c}"),
    }
}
