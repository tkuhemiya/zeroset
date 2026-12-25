//! Alternative to the grid for coherent rays: per-tile shape lists, then march one shape at a time from its box.
use crate::{scene::Scene, tape::*};
use std::simd::{cmp::*, num::*, *};

pub struct Obj { pub kind: Kind, pub prim: u32, pub tape: std::ops::Range<usize>, pub rot: bool, pub c: [f32; 3], pub m: [f32; 9], pub h: [f32; 3] }
/// Bounds in structure-of-arrays form so one cone tests N shapes at a time.
#[derive(Default)]
pub struct Objs { pub v: Vec<Obj>, c: [Vec<f32>; 3], m: [Vec<f32>; 9], h: [Vec<f32>; 3], r: Vec<f32> }

fn half(k: Kind, s: &[f32; 4]) -> [f32; 3] {
    match k {
        Kind::Box => [s[0] + s[3], s[1] + s[3], s[2] + s[3]],
        Kind::Sphere => [s[3]; 3],
        Kind::Cyl => [s[0] + s[3], s[1] + s[3], s[0] + s[3]],
        Kind::Capsule => [s[3], s[1] + s[3], s[3]],
        Kind::Torus => [s[0] + s[3], s[3], s[0] + s[3]],
        Kind::Merge => [0.0; 3],
    }
}
impl Objs {
    pub fn build(sc: &Scene) -> Objs {
        let mut o = Objs::default();
        let (mut i, tp) = (0, &sc.tape);
        while i < tp.len() {
            // A group runs from an inner Push to the Merge that joins it to the world union.
            let mut j = i + 1;
            if i > 0 && tp[i].join == Join::Push { while tp[j - 1].kind != Kind::Merge { j += 1 } }
            let a = &tp[i]; let p = &sc.prims[a.prim as usize];
            if j == i + 1 { o.v.push(Obj { kind: a.kind, prim: a.prim as u32, tape: i..j, rot: a.rot, c: p.t, m: p.m, h: half(a.kind, &p.s) }) } else {
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for q in &tp[i..j - 1] { if q.join == Join::Sub { continue }
                    let p = &sc.prims[q.prim as usize]; let h = half(q.kind, &p.s);
                    for k in 0..3 { let e = (0..3).map(|l| p.m[l * 3 + k].abs() * h[l]).sum::<f32>() + q.k * 0.25; lo[k] = lo[k].min(p.t[k] - e); hi[k] = hi[k].max(p.t[k] + e) } }
                o.v.push(Obj { kind: Kind::Merge, prim: 0, tape: i..j - 1, rot: false, c: std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5), m: [1., 0., 0., 0., 1., 0., 0., 0., 1.], h: std::array::from_fn(|k| (hi[k] - lo[k]) * 0.5) });
            }
            i = j;
        }
        for q in &o.v { for k in 0..3 { o.c[k].push(q.c[k]); o.h[k].push(q.h[k]) } for k in 0..9 { o.m[k].push(q.m[k]) } o.r.push((q.h[0].powi(2) + q.h[1].powi(2) + q.h[2].powi(2)).sqrt()) }
        o
    }
    /// Shapes whose box, grown by the cone's width there, is crossed by the axis. Conservative. Sorted near to far.
    pub fn cull(&self, from: &[u32], org: [f32; 3], dir: [f32; 3], cr: f32, tmax: f32, pad: f32, out: &mut Vec<(f32, u32)>) {
        out.clear();
        use std::simd::StdFloat;
        for ch in from.chunks(N) {
            let ix: Simd<usize, N> = Simd::from_array(std::array::from_fn(|i| ch[i.min(ch.len() - 1)] as usize));
            // `from` must be ascending: consecutive ids can then be loaded without a gather
            debug_assert!(ch.windows(2).all(|w| w[0] < w[1]));
            let run = ch.len() == N && ch[N - 1] - ch[0] == N as u32 - 1;
            let g = |v: &Vec<f32>| if run { F::from_slice(&v[ch[0] as usize..]) } else { unsafe { F::gather_select_unchecked(v, Mask::splat(true), ix, s(0.0)) } };
            let v: [F; 3] = std::array::from_fn(|k| s(org[k]) - g(&self.c[k]));
            let reach = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() + g(&self.r);
            let w = reach.simd_min(s(tmax)) * s(cr) + s(pad);
            let (mut tn, mut tf) = (s(0.0), s(tmax));
            for k in 0..3 {
                let m = [g(&self.m[k * 3]), g(&self.m[k * 3 + 1]), g(&self.m[k * 3 + 2])];
                let o = m[0] * v[0] + m[1] * v[1] + m[2] * v[2];
                let d = m[0] * s(dir[0]) + m[1] * s(dir[1]) + m[2] * s(dir[2]);
                let inv = s(1.0) / d.abs().simd_max(s(1e-9)).copysign(d);
                let h = (g(&self.h[k]) + w) * inv.abs();
                let c = -o * inv;
                tn = tn.simd_max(c - h); tf = tf.simd_min(c + h);
            }
            let hit = tn.simd_le(tf).to_bitmask();
            for i in 0..ch.len() { if hit >> i & 1 == 1 { out.push((tn[i], ch[i])) } }
        }
        out.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    }
}
#[inline(always)]
fn local(o: &Obj, p: &[F; 3], pt: bool) -> [F; 3] {
    let q = if pt { std::array::from_fn(|k| p[k] - s(o.c[k])) } else { *p };
    if !o.rot { return q }
    std::array::from_fn(|k| fma(q[0], s(o.m[k * 3]), fma(q[1], s(o.m[k * 3 + 1]), q[2] * s(o.m[k * 3 + 2]))))
}
/// March one shape between the points where the ray enters and leaves its box.
#[inline(always)]
fn hit1(sd: impl Fn(F, F, F) -> F, h: &[f32; 3], pad: F, o: [F; 3], d: [F; 3], t0: F, tmax: F, eps0: f32, eps1: f32, soft: Option<&mut F>, act: M) -> (F, M) {
    let (mut tn, mut tf) = (t0, tmax);
    for k in 0..3 {
        let inv = s(1.0) / d[k];
        let e = vabs(inv) * (s(h[k]) + pad); let c = -o[k] * inv;
        tn = tn.simd_max(c - e); tf = tf.simd_min(c + e);
    }
    let mut a = act & tn.simd_le(tf);
    let (mut t, mut hit) = (tn, M::splat(false));
    let mut pen = s(1.0);
    for _ in 0..40 {
        if !a.any() { break }
        let r = sd(fma(d[0], t, o[0]), fma(d[1], t, o[1]), fma(d[2], t, o[2]));
        let h = a & r.simd_lt(fma(t, s(eps1), s(eps0)));
        hit |= h;
        if soft.is_some() { pen = a.select(pen.simd_min(r * s(SOFT) / (t + s(1e-3))), pen) }
        t = a.select(t + r, t);
        a &= !h & t.simd_le(tf);
    }
    if let Some(p) = soft { *p = p.simd_min(pen) }
    (t, hit)
}
/// Penumbra width: about one part in this many of the distance to the blocker.
pub const SOFT: f32 = 200.0;
pub fn hit(sc: &Scene, ob: &Obj, o: &[F; 3], d: &[F; 3], pad: F, t0: F, tmax: F, eps0: f32, eps1: f32, soft: Option<&mut F>, act: M) -> (F, M) {
    let (lo, ld) = (local(ob, o, true), local(ob, d, false));
    let p = Prim { t: [0.0; 3], ..sc.prims[ob.prim as usize] };
    macro_rules! go { ($k:expr) => { hit1(#[inline(always)] |x, y, z| prim_dist($k, false, &p, x, y, z), &ob.h, pad, lo, ld, t0, tmax, eps0, eps1, soft, act) } }
    match ob.kind {
        Kind::Box => go!(Kind::Box), Kind::Sphere => go!(Kind::Sphere), Kind::Cyl => go!(Kind::Cyl), Kind::Capsule => go!(Kind::Capsule), Kind::Torus => go!(Kind::Torus),
        Kind::Merge => { let c = ob.c.map(s); hit1(|x, y, z| eval(&sc.tape[ob.tape.clone()], &sc.prims, x + c[0], y + c[1], z + c[2]), &ob.h, pad, lo, ld, t0, tmax, eps0, eps1, soft, act) }
    }
}
/// Nearest hit over a sorted list.
pub fn nearest(sc: &Scene, obs: &Objs, list: &[(f32, u32)], o: &[F; 3], d: &[F; 3], eps0: f32, eps1: f32) -> (F, U) {
    let (mut best, mut id) = (s(40.0), U::splat(u32::MAX));
    for &(tn, i) in list {
        if best.reduce_max() < tn { break }
        let (t, h) = hit(sc, &obs.v[i as usize], o, d, s(0.0), s(0.0), best, eps0, eps1, None, M::splat(true));
        let h = h & t.simd_lt(best);
        best = h.select(t, best); id = h.select(U::splat(i), id);
    }
    (best, id)
}
/// Light reaching each point: 0 blocked, 1 clear, between inside the thin penumbra.
pub fn lit(sc: &Scene, obs: &Objs, list: &[(f32, u32)], o: &[F; 3], d: &[F; 3], tmax: F, own: U, act: M) -> F {
    let mut v = act.select(s(1.0), s(0.0));
    for &(_, i) in list {
        let ob = &obs.v[i as usize];
        let mut a = act & v.simd_gt(s(0.0));
        // A convex shape cannot shade its own lit side.
        if !matches!(ob.kind, Kind::Merge | Kind::Torus) { a &= own.simd_ne(U::splat(i)).cast() }
        if !a.any() { continue }
        let mut pen = s(1.0);
        let (_, h) = hit(sc, ob, o, d, tmax * s(1.0 / SOFT), s(0.0), tmax, 5e-4, 0.0, Some(&mut pen), a);
        v = a.select(h.select(s(0.0), v.simd_min(pen)), v);
    }
    v.simd_max(s(0.0))
}
/// Shape (material) id and normal, one evaluation group per distinct shape in the packet.
pub fn surface(sc: &Scene, obs: &Objs, p: &[F; 3], e: F, oid: U, exact: bool) -> (U, [F; 3]) {
    let (mut id, mut n) = (U::splat(u32::MAX), [s(0.0); 3]);
    let mut todo = oid.simd_ne(U::splat(u32::MAX)).to_bitmask();
    while todo != 0 {
        let w = oid[todo.trailing_zeros() as usize];
        let m: M = oid.simd_eq(U::splat(w)).cast();
        todo &= !m.to_bitmask();
        let ob = &obs.v[w as usize];
        let tp = &sc.tape[ob.tape.clone()];
        let ev = |x: F, y: F, z: F| if ob.kind == Kind::Merge { eval(tp, &sc.prims, x, y, z) } else { eval_first(tp, &sc.prims, x, y, z) };
        id = m.select(if ob.kind == Kind::Merge { eval_id(tp, &sc.prims, p[0], p[1], p[2]).1 } else { U::splat(ob.prim) }, id);
        if ob.kind != Kind::Merge && exact {
            let q = local(ob, p, true); let pr = &sc.prims[ob.prim as usize].s;
            let g = grad(ob.kind, pr, q);
            use std::simd::StdFloat;
            let l = s(1.0) / (g[0] * g[0] + g[1] * g[1] + g[2] * g[2] + s(1e-20)).sqrt();
            let w: [F; 3] = if ob.rot { std::array::from_fn(|k| g[0] * s(ob.m[k]) + g[1] * s(ob.m[3 + k]) + g[2] * s(ob.m[6 + k])) } else { g };
            for k in 0..3 { n[k] = m.select(w[k] * l, n[k]) }
            continue;
        }
        let (a, b, c, d) = (ev(p[0] + e, p[1] - e, p[2] - e), ev(p[0] - e, p[1] - e, p[2] + e), ev(p[0] - e, p[1] + e, p[2] - e), ev(p[0] + e, p[1] + e, p[2] + e));
        let g = [a - b - c + d, c + d - a - b, b + d - a - c];
        use std::simd::StdFloat;
        let l = s(1.0) / (g[0] * g[0] + g[1] * g[1] + g[2] * g[2] + s(1e-20)).sqrt();
        for k in 0..3 { n[k] = m.select(g[k] * l, n[k]) }
    }
    (id, n)
}

/// Direction of steepest increase, in closed form, for a point at or just outside the surface.
#[inline(always)]
fn grad(k: Kind, h: &[f32; 4], p: [F; 3]) -> [F; 3] {
    use std::simd::StdFloat;
    let o = s(0.0);
    let len = |a: F, b: F| (a * a + b * b + s(1e-20)).sqrt();
    // Outside: towards the point from the nearest one on the core shape. Inside the core: the nearest face.
    let pick = |q: [F; 3], sg: [F; 3]| -> [F; 3] {
        let top = q[0].simd_max(q[1]).simd_max(q[2]);
        let out = top.simd_gt(o);
        std::array::from_fn(|k| out.select(q[k].simd_max(o), q[k].simd_ge(top).select(s(1.0), o)) * s(1.0).copysign(sg[k]))
    };
    match k {
        Kind::Box => pick([p[0].abs() - s(h[0]), p[1].abs() - s(h[1]), p[2].abs() - s(h[2])], p),
        Kind::Sphere | Kind::Merge => p,
        Kind::Cyl => { let r = len(p[0], p[2]); let g = pick([r - s(h[0]), p[1].abs() - s(h[1]), s(-1e9)], [r, p[1], o]); [g[0] * p[0] / r, g[1], g[0] * p[2] / r] }
        Kind::Capsule => [p[0], p[1] - p[1].simd_max(s(-h[1])).simd_min(s(h[1])), p[2]],
        Kind::Torus => { let r = len(p[0], p[2]); let q = (r - s(h[0])) / r; [p[0] * q, p[1], p[2] * q] }
    }
}
