//! How much does interpretation cost? Same shapes as (a) whole-shape instructions, (b) one instruction
//! per math op, (c) code compiled ahead of time for exactly this scene (the best a JIT could do).
#![feature(portable_simd)]
#[path = "../tape.rs"] #[allow(dead_code)] mod tape;
use tape::*;
use std::{hint::black_box, simd::{cmp::*, *}, time::Instant};

#[derive(Clone, Copy)]
enum Op { X, Y, Z, C(f32), Add(u8, u8), Sub(u8, u8), Mul(u8, u8), Min(u8, u8), Max(u8, u8), Abs(u8), Sqrt(u8) }
/// Register machine over elementary ops; destination register is stored beside each op.
#[inline(never)]
fn eval_ops(ops: &[(Op, u8)], x: F, y: F, z: F) -> F {
    use std::simd::StdFloat;
    let mut r = [s(0.0); 32];
    let g = |r: &[F; 32], i: u8| r[(i & 31) as usize];
    let mut last = s(0.0);
    for (o, d) in ops {
        last = match *o {
            Op::X => x, Op::Y => y, Op::Z => z, Op::C(v) => s(v),
            Op::Add(a, b) => g(&r, a) + g(&r, b), Op::Sub(a, b) => g(&r, a) - g(&r, b), Op::Mul(a, b) => g(&r, a) * g(&r, b),
            Op::Min(a, b) => { let (a, b) = (g(&r, a), g(&r, b)); a.simd_lt(b).select(a, b) }
            Op::Max(a, b) => { let (a, b) = (g(&r, a), g(&r, b)); a.simd_gt(b).select(a, b) }
            Op::Abs(a) => vabs(g(&r, a)), Op::Sqrt(a) => g(&r, a).sqrt(),
        };
        r[(*d & 31) as usize] = last;
    }
    last
}
/// Rounded box, r31 accumulates the union. Constants are loaded into registers as needed.
fn box_ops(o: &mut Vec<(Op, u8)>, p: &Prim, first: bool) {
    for (k, ax) in [Op::X, Op::Y, Op::Z].into_iter().enumerate() {
        let b = k as u8 * 4;
        o.extend([(ax, b), (Op::C(p.t[k]), b + 1), (Op::Sub(b, b + 1), b), (Op::Abs(b), b), (Op::C(p.s[k]), b + 1), (Op::Sub(b, b + 1), b), (Op::C(0.0), 30), (Op::Max(b, 30), b + 2), (Op::Mul(b + 2, b + 2), b + 2)]);
    }
    o.extend([(Op::Add(2, 6), 12), (Op::Add(12, 10), 12), (Op::Sqrt(12), 12), (Op::Max(4, 8), 13), (Op::Max(0, 13), 13), (Op::Min(13, 30), 13), (Op::Add(12, 13), 12), (Op::C(p.s[3]), 14), (Op::Sub(12, 14), 12)]);
    if first { o.push((Op::Add(12, 30), 31)) } else { o.push((Op::Min(31, 12), 31)) }
}
const fn mk(i: usize) -> Prim { let f = i as f32; Prim { t: [f * 0.3, f * 0.1, 1.0 - f * 0.2], m: [0.0; 9], s: [0.2 + f * 0.01, 0.1, 0.15, 0.01] } }
#[inline(never)]
fn native<const K: usize>(x: F, y: F, z: F) -> F {
    let mut d = prim_dist(Kind::Box, false, &const { mk(0) }, x, y, z);
    let mut i = 1;
    while i < K { let e = prim_dist(Kind::Box, false, &mk(i), x, y, z); d = e.simd_lt(d).select(e, d); i += 1 }
    d
}
fn time(name: &str, k: usize, mut f: impl FnMut(F, F, F) -> F) {
    let x = F::from_array(std::array::from_fn(|i| i as f32 * 0.1));
    let mut best = f64::MAX;
    for _ in 0..7 {
        let n = 400_000 / k; let t = Instant::now(); let mut a = s(0.0);
        for _ in 0..n { a = f(black_box(x), black_box(x + a * s(1e-9)), black_box(x)); }
        black_box(a); best = best.min(t.elapsed().as_secs_f64() * 1e9 / n as f64);
    }
    println!("{name:28} {k:3} shapes: {best:8.1} ns per packet of {N}, {:.2} ns per shape-point", best / k as f64 / N as f64);
}
fn go<const K: usize>() {
    let prims: Vec<Prim> = (0..K).map(mk).collect();
    let tape: Vec<Ins> = (0..K).map(|i| Ins { kind: Kind::Box, join: if i == 0 { Join::Push } else { Join::Min }, rot: false, prim: i as u16, k: 0.0 }).collect();
    let mut ops = vec![]; for (i, p) in prims.iter().enumerate() { box_ops(&mut ops, p, i == 0) }
    let x = s(0.37); assert!((eval(&tape, &prims, x, x, x)[0] - native::<K>(x, x, x)[0]).abs() < 1e-5 && (eval_ops(&ops, x, x, x)[0] - native::<K>(x, x, x)[0]).abs() < 1e-5);
    time("whole-shape interpreter", K, |x, y, z| eval(&tape, &prims, x, y, z));
    time("per-op interpreter", K, |x, y, z| eval_ops(&ops, x, y, z));
    time("compiled (JIT ceiling)", K, native::<K>);
}
fn main() {
    let t = Instant::now(); let mut a = 1u64; for _ in 0..400_000_000u64 { a = black_box_add(a) } black_box(a);
    println!("clock about {:.2} GHz, {N} lanes", 0.4 / t.elapsed().as_secs_f64());
    go::<3>(); go::<10>(); go::<40>();
}
#[inline(always)]
fn black_box_add(a: u64) -> u64 { let mut a = a; unsafe { std::arch::asm!("add {0}, 1", inout(reg) a, options(nomem, nostack)) }; a }
