#![feature(portable_simd)]
#[path = "../../render/src/tape.rs"] #[allow(dead_code)] mod tape;
#[path = "../../render/src/scene.rs"] #[allow(dead_code)] mod scene;
mod facts; mod graph; mod jit;
use graph::*; use std::{hint::black_box, time::Instant};

fn interp(g: &G, ord: &[Id], x: &[[f32; 8]; 3], r: &mut Vec<tape::F>) -> tape::F {
    use std::simd::{num::*, cmp::*, *}; use Op::*; r.resize(g.ops.len(), tape::s(0.0));
    for &i in ord { let v = |a: Id| r[a as usize]; r[i as usize] = match g.ops[i as usize] { Var(k) => Simd::from_array(x[k as usize]), C(b) => tape::s(f32::from_bits(b)), Add(a, b) => v(a) + v(b), Sub(a, b) => v(a) - v(b), Mul(a, b) => v(a) * v(b), Div(a, b) => v(a) / v(b), Min(a, b) => v(a).simd_min(v(b)), Max(a, b) => v(a).simd_max(v(b)), Abs(a) => v(a).abs(), Sqrt(a) => std::simd::StdFloat::sqrt(v(a)), Round(a) => std::simd::StdFloat::round(v(a)), Sin(_) => unreachable!() } }
    r[*ord.last().unwrap() as usize]
}
fn best(mut f: impl FnMut(), n: usize) -> f64 { let mut b = f64::MAX; for _ in 0..9 { let t = Instant::now(); for _ in 0..n { f() } b = b.min(t.elapsed().as_secs_f64() * 1e9 / n as f64) } b }
fn prim(g: &mut G, p: V3, i: &tape::Ins, q: &tape::Prim) -> Id {
    let p = g.shift(p, q.t); let p = if i.rot { g.turn(p, &q.m) } else { p }; let s = q.s;
    match i.kind { tape::Kind::Box => g.boxy(p, [s[0], s[1], s[2]], s[3]), tape::Kind::Sphere => g.sphere(p, s[3]), tape::Kind::Cyl => g.cyl(p, s[0], s[1], s[3]),
        tape::Kind::Capsule => { let (a, b) = (g.c(-s[1]), g.c(s[1])); let c = g.max(p[1], a); let c = g.min(c, b); let y = g.sub(p[1], c); let l = g.len(&[p[0], y, p[2]]); g.off(l, -s[3]) }
        tape::Kind::Torus => { let l = g.len(&[p[0], p[2]]); let q = g.off(l, -s[0]); let l = g.len(&[q, p[1]]); g.off(l, -s[3]) } tape::Kind::Merge => unreachable!() }
}
fn main() {
    let x: [[f32; 8]; 3] = std::array::from_fn(|k| std::array::from_fn(|i| 0.13 * i as f32 - 0.2 * k as f32 + 0.31));
    println!("== 1. raw math, compiled, against my hand-written shapes (AVX2, 8 points at a time)");
    for n in [1usize, 3, 10, 40] {
        let mut g = G::default(); let p = g.p(); let mut r = None; let mut prims = vec![];
        for i in 0..n { let f = i as f32; let (t, s) = ([f * 0.3, f * 0.1, 1.0 - f * 0.2], [0.2 + f * 0.01, 0.1, 0.15, 0.01]); prims.push(tape::Prim { t, m: [0.; 9], s }); let q = g.shift(p, t); let b = g.boxy(q, [s[0], s[1], s[2]], s[3]); r = Some(match r { None => b, Some(a) => g.min(a, b) }) }
        let r = r.unwrap(); let t = Instant::now(); let mut c = jit::compile(&g, &[r]); for _ in 0..50 { c = jit::compile(&g, &[r]) } let ct = t.elapsed().as_secs_f64() * 1e6 / 51.0;
        let tp: Vec<tape::Ins> = (0..n).map(|i| tape::Ins { kind: tape::Kind::Box, join: if i == 0 { tape::Join::Push } else { tape::Join::Min }, rot: false, prim: i as u16, k: 0.0 }).collect();
        let ord = g.order(&[r]); let (mut o, mut rg) = ([0f32; 8], vec![]);
        let v = |k: usize| tape::F::from_array(x[k]);
        unsafe { c.run(x.as_ptr() as _, o.as_mut_ptr()) } let e = tape::eval(&tp, &prims, v(0), v(1), v(2)); for i in 0..8 { assert!((o[i] - e[i]).abs() < 1e-4, "{o:?} {e:?}") }
        let j = best(|| unsafe { c.run(black_box(x.as_ptr() as _), black_box(o.as_mut_ptr())) }, 20000 / n); let h = best(|| { black_box(tape::eval(black_box(&tp), &prims, v(0), v(1), v(2))); }, 20000 / n); let q = best(|| { black_box(interp(&g, &ord, black_box(&x), &mut rg)); }, 20000 / n);
        println!("{n:3} boxes, {:4} math ops: compiled math {j:6.1} ns, hand-written shapes {h:6.1} ns, math interpreted {q:7.1} ns; compile {ct:.0} us, {} spills", ord.len(), c.spills);
    }
    println!("== 2. the garage flattened to one formula; the compiler gets no shape information");
    let sc = scene::Scene::build(scene::Level::Medium, 0.3);
    let mut g = G::default(); let p = g.p(); let mut st: Vec<Id> = vec![];
    for i in &sc.tape { use tape::{Join, Kind}; let b = if i.kind == Kind::Merge { st.pop().unwrap() } else { prim(&mut g, p, i, &sc.prims[i.prim as usize]) };
        match i.join { Join::Push => st.push(b), Join::Min => { let a = st.pop().unwrap(); st.push(g.min(a, b)) } Join::Sub => { let a = st.pop().unwrap(); let z = g.c(0.0); let n = g.sub(z, b); st.push(g.max(a, n)) } Join::SMin => { let a = st.pop().unwrap(); st.push(g.smin(a, b, i.k)) } Join::PushNeg => unreachable!() } }
    let root = st[0]; let t = Instant::now(); let terms = g.union_terms(root); let tn = Instant::now();
    let loc: Vec<_> = terms.iter().map(|&t| facts::natural(&g, t)).collect(); let tb = Instant::now();
    let bx: Vec<_> = loc.iter().map(|(h, r, _)| facts::bounds(h, *r, 12.0, 0.002)).collect(); let tc = Instant::now();
    let mut progs: std::collections::HashMap<Vec<Op>, jit::Code> = Default::default(); let mut which = vec![];
    for (h, r, _) in &loc { // same structure, different numbers: one program, separate constants
        let ord = h.order(&[*r]); let mut pos = vec![0; h.ops.len()]; let key: Vec<Op> = ord.iter().enumerate().map(|(n, &i)| { pos[i as usize] = n as Id; let q = h.ops[i as usize]; if let Op::C(b) = q { if b == 0 { q } else { Op::C(1) } } else { q.map(|a| pos[a as usize]) } }).collect(); which.push(key.clone()); progs.entry(key).or_insert_with(|| jit::compile(h, &[*r])); }
    let te = Instant::now(); let us = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1e3;
    println!("{} math ops -> {} union terms, {} with their own axes found, {} distinct programs", g.order(&[root]).len(), terms.len(), loc.iter().filter(|l| l.2.is_some()).count(), progs.len());
    println!("time: split {:.2} ms, find axes {:.1} ms, find boxes {:.1} ms, compile {:.1} ms (one core)", us(t, tn), us(tn, tb), us(tb, tc), us(tc, te));
    // hand-written half sizes, for the single shapes
    let (mut k, mut singles, mut good, mut worst) = (0, 0, 0, 0f32); let tp = &sc.tape; let mut i = 0;
    while i < tp.len() { let mut j = i + 1; if i > 0 && tp[i].join == tape::Join::Push { while tp[j - 1].kind != tape::Kind::Merge { j += 1 } }
        if j == i + 1 { let q = &sc.prims[tp[i].prim as usize]; let s = q.s; let mut h = match tp[i].kind { tape::Kind::Box => [s[0] + s[3], s[1] + s[3], s[2] + s[3]], tape::Kind::Sphere => [s[3]; 3], tape::Kind::Cyl => [s[0] + s[3], s[1] + s[3], s[0] + s[3]], tape::Kind::Capsule => [s[3], s[1] + s[3], s[3]], _ => [s[0] + s[3], s[3], s[0] + s[3]] };
            let mut f: [f32; 3] = bx[k].map(|b| (b.1 - b.0) * 0.5); h.sort_by(f32::total_cmp); f.sort_by(f32::total_cmp); let e = (0..3).map(|a| f[a] - h[a]).fold(0.0, f32::max); singles += 1; if e < 0.005 { good += 1 } worst = worst.max(e); }
        k += 1; i = j }
    println!("boxes found: {good} of {singles} single shapes within 5 mm of my hand-written box, worst is {:.0} mm too big", worst * 1000.0);
    for (l, b) in loc.iter().zip(&bx).filter(|(l, _)| l.0.order(&[l.1]).len() > 60) { println!("  a blended or carved part ({} ops): box {:.2} x {:.2} x {:.2} m", l.0.order(&[l.1]).len(), b[0].1 - b[0].0, b[1].1 - b[1].0, b[2].1 - b[2].0) }
    println!("== 3. formulas that are not shapes from any list");
    type F = fn(&mut G, V3) -> Id;
    let list: [(&str, F); 9] = [
        ("rounded box", |g, p| g.boxy(p, [0.5, 0.3, 0.4], 0.05)),
        ("rippled sphere", |g, p| { let s = g.sphere(p, 1.0); let a = g.k(p[0], 8.0); let a = g.sin(a); let a = g.k(a, 0.1); g.add(s, a) }),
        ("twisted box", |g, p| { let a = g.k(p[1], 2.0); let (s, c) = (g.sin(a), g.cos(a)); let (u, v, w, z) = (g.mul(p[0], c), g.mul(p[2], s), g.mul(p[0], s), g.mul(p[2], c)); let (x, y) = (g.sub(u, v), g.add(w, z)); g.boxy([x, p[1], y], [0.3, 0.8, 0.3], 0.02) }),
        ("three blended blobs", |g, p| { let a = g.sphere(p, 0.5); let q = g.shift(p, [0.6, 0.2, 0.0]); let b = g.sphere(q, 0.4); let q = g.shift(p, [0.1, 0.7, 0.2]); let c = g.sphere(q, 0.35); let d = g.smin(a, b, 0.3); g.smin(d, c, 0.3) }),
        ("gyroid lattice in a ball", |g, p| { let q: V3 = p.map(|v| g.k(v, 6.0)); let t: V3 = std::array::from_fn(|i| { let (a, b) = (g.sin(q[i]), g.cos(q[(i + 1) % 3])); g.mul(a, b) }); let s = g.add(t[0], t[1]); let s = g.add(s, t[2]); let s = g.abs(s); let s = g.off(s, -0.3); let s = g.k(s, 0.1); let b = g.sphere(p, 1.0); g.max(s, b) }),
        ("endless columns", |g, p| { let (x, z) = (g.repeat(p[0], 2.0), g.repeat(p[2], 2.0)); let l = g.len(&[x, z]); g.off(l, -0.3) }),
        ("rolling hills, 5 octaves", |g, p| { let mut h = p[1]; let (mut f, mut a) = (0.7, 0.5); for i in 0..5 { let k = i as f32; let (u, v) = (g.k(p[0], f * (k * 1.3).cos()), g.k(p[2], f * (k * 1.3).sin())); let w = g.add(u, v); let w = g.off(w, k); let s = g.sin(w); let s = g.k(s, a); h = g.sub(h, s); f *= 1.9; a *= 0.5 } h }),
        ("Menger sponge, 4 levels", |g, p| { let mut d = g.boxy(p, [1.0; 3], 0.0); let mut s = 1.0; for _ in 0..4 { let a: V3 = p.map(|v| { let q = g.k(v, s); let q = g.off(q, 1.0); let r = g.repeat(q, 2.0); let r = g.abs(r); let r = g.k(r, -3.0); let r = g.off(r, 1.0); g.abs(r) }); s *= 3.0; let (x, y, z) = (g.max(a[0], a[1]), g.max(a[1], a[2]), g.max(a[2], a[0])); let m = g.min(x, y); let m = g.min(m, z); let m = g.off(m, -1.0); let m = g.k(m, 1.0 / s); d = g.max(d, m) } d }),
        ("quartic, no distance at all", |g, p| { let q: V3 = p.map(|v| { let a = g.mul(v, v); let b = g.mul(a, a); let c = g.k(a, 5.0); g.sub(b, c) }); let s = g.add(q[0], q[1]); let s = g.add(s, q[2]); g.off(s, 11.8) }),
    ];
    for plain in [true, false] { println!("-- sine {}", if plain { "as bare arithmetic" } else { "with two facts attached: its range and its steepness" }); for (name, f) in list { let mut g = G { plain, ..Default::default() }; let p = g.p(); let r = f(&mut g, p); let (eg, er) = g.expand(&[r]); let ord = eg.order(&er); let t = Instant::now(); let (h, hr, _) = facts::natural(&g, r); let b = facts::bounds(&h, hr, 12.0, 0.01); let tb = t.elapsed().as_secs_f64() * 1e3;
        let free = b.iter().filter(|v| v.1 - v.0 > 23.9).count(); let dom = b.map(|v| (v.0.max(-3.0) - 0.3, v.1.min(3.0) + 0.3)); let sl = facts::slope(&h, hr, dom);
        let c = jit::compile(&g, &[r]); let (mut o, mut rg) = ([0f32; 8], vec![]);
        // steepest slope actually seen
        let mut seen = 0f32; let hc = jit::compile(&h, &[hr]); let mut sd = 1u32; let mut rnd = || { sd ^= sd << 13; sd ^= sd >> 17; sd ^= sd << 5; sd as f32 / u32::MAX as f32 };
        for _ in 0..40000 { let q: [f32; 3] = dom.map(|d| d.0 + (d.1 - d.0) * rnd()); let e = 1e-2; let mut xx = [[0f32; 8]; 3]; for k in 0..3 { for i in 0..8 { xx[k][i] = q[k] + if i == 2 * k { e } else if i == 2 * k + 1 { -e } else { 0.0 } } } unsafe { hc.run(xx.as_ptr() as _, o.as_mut_ptr()) } let n = (0..3).map(|k| ((o[2 * k] - o[2 * k + 1]) / (2.0 * e)).powi(2)).sum::<f32>().sqrt(); seen = seen.max(n) }
        let j = best(|| unsafe { c.run(black_box(x.as_ptr() as _), black_box(o.as_mut_ptr())) }, 5000); let q = best(|| { black_box(interp(&eg, &ord, black_box(&x), &mut rg)); }, 2000);
        println!("{name:28} {:3} ops: compiled {j:5.1} ns, interpreted {q:6.1} ns; box {}; slope proven {sl:.2}, seen {seen:.2}; analysis {tb:.1} ms", ord.len(), if free == 3 { "none (endless)".into() } else if free > 0 { format!("endless on {free} axes") } else { format!("{:.2} x {:.2} x {:.2}", b[0].1 - b[0].0, b[1].1 - b[1].0, b[2].1 - b[2].0) }) }
}
}
