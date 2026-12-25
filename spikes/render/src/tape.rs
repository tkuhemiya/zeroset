//! Scene as a postfix tape of whole-shape instructions, plus Lipschitz pruning.
use std::simd::{cmp::*, num::*, *};

#[cfg(target_feature = "avx512f")]
pub const N: usize = 16;
#[cfg(not(target_feature = "avx512f"))]
pub const N: usize = 8;
pub type F = Simd<f32, N>;
pub type U = Simd<u32, N>;
pub type M = Mask<i32, N>;
#[inline(always)]
pub fn s(v: f32) -> F { F::splat(v) }

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Kind { Box, Sphere, Cyl, Capsule, Torus, Merge }
/// How a shape (or, for Merge, the top of the stack) joins what is below it.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Join { Push, PushNeg, Min, Sub, SMin }

#[derive(Clone, Copy, Debug)]
pub struct Ins { pub kind: Kind, pub join: Join, pub rot: bool, pub prim: u16, pub k: f32 }

#[derive(Clone, Copy, Debug)]
#[repr(C, align(64))]
pub struct Prim { pub t: [f32; 3], pub m: [f32; 9], pub s: [f32; 4] }

#[inline(always)]
fn vmin(a: F, b: F) -> F { a.simd_lt(b).select(a, b) }
#[inline(always)]
fn vmax(a: F, b: F) -> F { a.simd_gt(b).select(a, b) }
#[inline(always)]
fn vsqrt(a: F) -> F { use std::simd::StdFloat; a.sqrt() }
#[inline(always)]
pub fn vabs(a: F) -> F { F::from_bits(a.to_bits() & U::splat(0x7fff_ffff)) }
#[inline(always)]
pub fn fma(a: F, b: F, c: F) -> F { use std::simd::StdFloat; a.mul_add(b, c) }

#[inline(always)]
pub fn prim_dist(kind: Kind, rot: bool, p: &Prim, x: F, y: F, z: F) -> F {
    let (mut x, mut y, mut z) = (x - s(p.t[0]), y - s(p.t[1]), z - s(p.t[2]));
    if rot {
        let m = &p.m;
        let (a, b, c) = (x, y, z);
        x = fma(a, s(m[0]), fma(b, s(m[1]), c * s(m[2])));
        y = fma(a, s(m[3]), fma(b, s(m[4]), c * s(m[5])));
        z = fma(a, s(m[6]), fma(b, s(m[7]), c * s(m[8])));
    }
    let o = s(0.0);
    match kind {
        Kind::Box => {
            let (qx, qy, qz) = (vabs(x) - s(p.s[0]), vabs(y) - s(p.s[1]), vabs(z) - s(p.s[2]));
            let (mx, my, mz) = (vmax(qx, o), vmax(qy, o), vmax(qz, o));
            vsqrt(fma(mx, mx, fma(my, my, mz * mz))) + vmin(vmax(qx, vmax(qy, qz)), o) - s(p.s[3])
        }
        Kind::Sphere => vsqrt(fma(x, x, fma(y, y, z * z))) - s(p.s[3]),
        Kind::Cyl => {
            let dx = vsqrt(fma(x, x, z * z)) - s(p.s[0]);
            let dy = vabs(y) - s(p.s[1]);
            let (mx, my) = (vmax(dx, o), vmax(dy, o));
            vmin(vmax(dx, dy), o) + vsqrt(fma(mx, mx, my * my)) - s(p.s[3])
        }
        Kind::Capsule => {
            let y = y - vmax(vmin(y, s(p.s[1])), s(-p.s[1]));
            vsqrt(fma(x, x, fma(y, y, z * z))) - s(p.s[3])
        }
        Kind::Torus => {
            let q = vsqrt(fma(x, x, z * z)) - s(p.s[0]);
            vsqrt(fma(q, q, y * y)) - s(p.s[3])
        }
        Kind::Merge => o,
    }
}
#[inline(always)]
fn dispatch(i: &Ins, p: &Prim, x: F, y: F, z: F) -> F {
    macro_rules! d { ($k:expr) => { if i.rot { prim_dist($k, true, p, x, y, z) } else { prim_dist($k, false, p, x, y, z) } } }
    match i.kind {
        Kind::Box => d!(Kind::Box),
        Kind::Sphere => prim_dist(Kind::Sphere, false, p, x, y, z),
        Kind::Cyl => d!(Kind::Cyl),
        Kind::Capsule => d!(Kind::Capsule),
        Kind::Torus => d!(Kind::Torus),
        Kind::Merge => unreachable!(),
    }
}
#[inline(always)]
pub fn smin(a: F, b: F, k: f32) -> F {
    let h = vmax(s(k) - vabs(a - b), s(0.0)) * s(1.0 / k);
    vmin(a, b) - h * h * s(k * 0.25)
}

pub fn eval(tape: &[Ins], prims: &[Prim], x: F, y: F, z: F) -> F {
    let mut st = [s(1e9); 8];
    let mut sp = 0usize;
    for i in tape {
        let b = if i.kind == Kind::Merge { sp -= 1; st[sp & 7] } else {
            dispatch(i, unsafe { prims.get_unchecked(i.prim as usize) }, x, y, z)
        };
        match i.join {
            Join::Push => { st[sp & 7] = b; sp += 1; }
            Join::PushNeg => { st[sp & 7] = -b; sp += 1; }
            j => {
                let a = st[(sp - 1) & 7];
                st[(sp - 1) & 7] = match j { Join::Min => vmin(a, b), Join::Sub => vmax(a, -b), _ => smin(a, b, i.k) };
            }
        }
    }
    st[0]
}
/// Same walk, also returning which shape is the surface.
pub fn eval_id(tape: &[Ins], prims: &[Prim], x: F, y: F, z: F) -> (F, U) {
    let mut st = [(s(1e9), U::splat(0)); 8];
    let mut sp = 0usize;
    for i in tape {
        let (b, ib) = if i.kind == Kind::Merge { sp -= 1; st[sp & 7] } else {
            (dispatch(i, &prims[i.prim as usize], x, y, z), U::splat(i.prim as u32))
        };
        match i.join {
            Join::Push => { st[sp & 7] = (b, ib); sp += 1; }
            Join::PushNeg => { st[sp & 7] = (-b, ib); sp += 1; }
            j => {
                let (a, ia) = st[(sp - 1) & 7];
                let bb = if j == Join::Sub { -b } else { b };
                let pick = if j == Join::Sub { bb.simd_gt(a) } else { bb.simd_lt(a) };
                let d = match j { Join::Min => vmin(a, b), Join::Sub => vmax(a, bb), _ => smin(a, b, i.k) };
                st[(sp - 1) & 7] = (d, pick.select(ib, ia));
            }
        }
    }
    st[0]
}

/// Value of every tape entry at N points at once; feeds `prune` for several child cells in one pass.
pub fn node_vals(tape: &[Ins], prims: &[Prim], x: F, y: F, z: F, vals: &mut Vec<F>) -> F {
    vals.clear();
    let mut st = [s(0.0); 8];
    let mut sp = 0usize;
    for i in tape {
        let b = if i.kind == Kind::Merge { sp -= 1; st[sp] } else { dispatch(i, &prims[i.prim as usize], x, y, z) };
        vals.push(b);
        match i.join {
            Join::Push => { st[sp] = b; sp += 1 }
            Join::PushNeg => { st[sp] = -b; sp += 1 }
            Join::Min => st[sp - 1] = vmin(st[sp - 1], b),
            Join::Sub => st[sp - 1] = vmax(st[sp - 1], -b),
            Join::SMin => st[sp - 1] = smin(st[sp - 1], b, i.k),
        }
    }
    st[0]
}

/// Smallest tape that equals `tape` everywhere within `r` of the point in lane `lane`. Every shape has
/// slope <= 1, so operands whose values differ by more than 2r there can never swap order inside the ball.
pub fn prune(tape: &[Ins], vals: &[F], root: f32, lane: usize, r: f32, out: &mut Vec<Ins>) {
    let mut sp;
    let r2 = 2.0 * r + 1e-3;
    let mut st: [(f32, usize); 8] = [(0.0, 0); 8];
    sp = 0;
    for (n, i) in tape.iter().enumerate() {
        let mut b = vals[n][lane];
        let mut bs = out.len();
        if i.kind == Kind::Merge { sp -= 1; b = st[sp].0; bs = st[sp].1 }
        if matches!(i.join, Join::Push | Join::PushNeg) {
            st[sp] = (if i.join == Join::Push { b } else { -b }, bs);
            sp += 1;
            out.push(*i);
            continue;
        }
        let (a, as_) = st[sp - 1];
        let bb = if i.join == Join::Sub { -b } else { b };
        let slack = r2 + if i.join == Join::SMin { i.k } else { 0.0 };
        // gap > 0 means a wins
        let gap = if i.join == Join::Sub { a - bb } else { bb - a };
        let bottom_union = sp == 1 && i.join == Join::Min;
        if gap > slack || (bottom_union && b - root > r2) {
            out.truncate(bs);
        } else if (-gap > slack || (bottom_union && a - root > r2)) && !(i.kind == Kind::Merge && i.join == Join::Sub) {
            if i.kind == Kind::Merge { out.drain(as_..bs); } else {
                out.truncate(as_);
                out.push(Ins { join: if i.join == Join::Sub { Join::PushNeg } else { Join::Push }, ..*i });
            }
            st[sp - 1].0 = bb;
        } else {
            out.push(*i);
            st[sp - 1].0 = match i.join {
                Join::Min => a.min(b), Join::Sub => a.max(bb),
                _ => { let h = (i.k - (a - b).abs()).max(0.0) / i.k; a.min(b) - h * h * i.k * 0.25 }
            };
        }
    }
}
/// Distance to one shape, ignoring how it joins the rest.
pub fn eval_first(tape: &[Ins], prims: &[Prim], x: F, y: F, z: F) -> F { dispatch(&tape[0], &prims[tape[0].prim as usize], x, y, z) }
