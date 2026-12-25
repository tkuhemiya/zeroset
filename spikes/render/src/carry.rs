//! Carry shading over from the previous frame when only the camera moved.
//! Each pixel finds its surface as usual, then looks that point up in the last frame. The old colour is kept
//! only if all four pixels around it show the same shape, lie on the same surface and agree on the colour.
use crate::{grid::P, tape::*, Cam};
use std::arch::x86_64::*;
use std::simd::{cmp::*, num::*, *};

type V8 = Simd<f32, 8>;
/// Never equal to a shape id: this pixel must not lend its colour.
pub const NO: u32 = u32::MAX - 7;
/// One frame of history. A texel is eight half floats: colour before fog, normal, unused, 1/depth.
pub struct Hist { pub tex: Vec<[u16; 8]>, pub obj: Vec<u32>, pub mat: Vec<u32>, pub cam: Option<Cam> }
impl Hist { pub fn new(n: usize) -> Hist { Hist { tex: vec![[0; 8]; n], obj: vec![NO; n], mat: vec![0; n], cam: None } } }

/// Colour, normal and material for a packet, or None if any lane that hit something cannot be trusted.
#[inline(always)]
pub unsafe fn look(h: &Hist, st: usize, p: &[F; 3], oid: U, tol: f32) -> Option<([F; 3], [F; 3], U)> {
    let c = h.cam.as_ref()?;
    let v: [F; 3] = std::array::from_fn(|k| p[k] - s(c.o[k]));
    let dot = |a: &[f32; 3]| v[0] * s(a[0]) + v[1] * s(a[1]) + v[2] * s(a[2]);
    let hit = oid.simd_ne(U::splat(u32::MAX));
    let iz = s(1.0) / dot(&c.f);
    let x = dot(&c.r) * iz * s(1.0 / c.px) + s(c.w as f32 * 0.5 - 0.5);
    let y = s(c.h as f32 * 0.5 - 0.5) - dot(&c.u) * iz * s(1.0 / c.px);
    let ok = iz.simd_gt(s(0.0)) & x.simd_ge(s(0.0)) & y.simd_ge(s(0.0)) & x.simd_lt(s(c.w as f32 - 1.001)) & y.simd_lt(s(c.h as f32 - 1.001));
    if (ok.cast::<i32>() | !hit.cast::<i32>()) != M::splat(true) { return None }
    let (x, y) = { let m: M = hit.cast(); (m.select(x, s(0.0)), m.select(y, s(0.0))) };
    let (xi, yi) = (x.to_int_unchecked::<i32>(), y.to_int_unchecked::<i32>());
    let (fx, fy) = (x - xi.cast(), y - yi.cast());
    let (mut col, mut nor, mut mat) = ([[0f32; N]; 3], [[0f32; N]; 3], [u32::MAX; N]);
    for i in 0..N {
        let o = oid[i];
        if o == u32::MAX { continue }
        let q = yi[i] as usize * st + xi[i] as usize;
        let ids = [q, q + 1, q + st, q + st + 1];
        let mut same = true;
        for z in ids { same &= *h.obj.get_unchecked(z) == o }
        if !same { return None }
        let g = |z: usize| V8::from(_mm256_cvtph_ps(_mm_loadu_si128(h.tex.as_ptr().add(z) as *const __m128i)));
        let (a, b, c, d) = (g(ids[0]), g(ids[1]), g(ids[2]), g(ids[3]));
        let (u, w) = (V8::splat(fx[i]), V8::splat(fy[i]));
        let top = a + (b - a) * u;
        let m = top + ((c + (d - c) * u) - top) * w;
        // shadow edges, bands and patterns show up as disagreement between the four and are shaded afresh
        let sp = (a.simd_max(b).simd_max(c.simd_max(d)) - a.simd_min(b).simd_min(c.simd_min(d))).to_array();
        let m = m.to_array();
        let e = iz[i];
        if sp[0].max(sp[1]).max(sp[2]) > tol || (m[7] - e).abs() > 0.004 * e || m[3] * m[3] + m[4] * m[4] + m[5] * m[5] < 0.998 { return None }
        for k in 0..3 { col[k][i] = m[k]; nor[k][i] = m[3 + k] }
        mat[i] = *h.mat.get_unchecked(if fx[i] < 0.5 { if fy[i] < 0.5 { ids[0] } else { ids[2] } } else if fy[i] < 0.5 { ids[1] } else { ids[3] });
    }
    Some((col.map(F::from_array), nor.map(F::from_array), U::from_array(mat)))
}

/// Record a packet for the next frame. `lend` is false for lanes whose colour depends on more than the still scene.
#[inline(always)]
pub unsafe fn store(tex: &P<[u16; 8]>, obj: &P<u32>, mat: &P<u32>, at: usize, st: usize, pw: usize, col: &[F; 3], n: &[F; 3], iz: F, oid: U, id: U, lend: M) {
    for i in 0..N {
        let z = at + i / pw * st + i % pw;
        let v = V8::from_array([col[0][i], col[1][i], col[2][i], n[0][i], n[1][i], n[2][i], 0.0, iz[i]]);
        _mm_storeu_si128(tex.at(z) as *mut __m128i, _mm256_cvtps_ph::<0>(v.into()));
        obj.set(z, if lend.test(i) { oid[i] } else { NO });
        mat.set(z, id[i]);
    }
}

/// The compact variant: only "is the light blocked here", with what is needed to trust it, in 32 bits per pixel.
/// 16 bits of 1/depth, 14 bits of shape, 2 bits of light (0 dark, 1 lit, 2 unknown).
pub const IZ: f32 = 16000.0; // 1/depth is clamped at 4 (25 cm)
#[inline(always)]
pub fn pack(iz: F, oid: U, light: F, lend: M) -> U {
    let z = (iz.simd_max(s(0.0)).simd_min(s(4.0)) * s(IZ) + s(0.5)).cast::<u32>();
    let full: Mask<i32, N> = light.simd_ge(s(0.999)); let none: M = light.simd_le(s(0.0));
    let l = (lend & full).select(U::splat(1), (lend & none).select(U::splat(0), U::splat(2)));
    z << U::splat(16) | (oid & U::splat(0x3fff)) << U::splat(2) | l
}
/// Light for a packet if every lane in `need` can be trusted.
#[inline(always)]
pub unsafe fn look_light(h: &[u32], c: &Cam, st: usize, p: &[F; 3], oid: U, need: M) -> Option<F> {
    let v: [F; 3] = std::array::from_fn(|k| p[k] - s(c.o[k]));
    let dot = |a: &[f32; 3]| v[0] * s(a[0]) + v[1] * s(a[1]) + v[2] * s(a[2]);
    let iz = s(1.0) / dot(&c.f);
    let x = dot(&c.r) * iz * s(1.0 / c.px) + s(c.w as f32 * 0.5 - 0.5);
    let y = s(c.h as f32 * 0.5 - 0.5) - dot(&c.u) * iz * s(1.0 / c.px);
    let ok = iz.simd_gt(s(0.0)) & iz.simd_lt(s(3.99)) & x.simd_ge(s(0.0)) & y.simd_ge(s(0.0)) & x.simd_lt(s(c.w as f32 - 1.001)) & y.simd_lt(s(c.h as f32 - 1.001));
    if (need & !ok).any() { return None }
    let (x, y) = (need.select(x, s(0.0)), need.select(y, s(0.0)));
    let (xi, yi) = (x.to_int_unchecked::<i32>(), y.to_int_unchecked::<i32>());
    let (fx, fy) = (x - xi.cast(), y - yi.cast());
    let q = (yi * Simd::splat(st as i32) + xi).cast::<usize>();
    let g = |o: usize| U::gather_select_unchecked(h, need.cast(), q + Simd::splat(o), U::splat(0));
    let t = [g(0), g(1), g(st), g(st + 1)];
    let low = U::splat(0xffff);
    let same = (t[0] & low).simd_eq(t[1] & low) & (t[0] & low).simd_eq(t[2] & low) & (t[0] & low).simd_eq(t[3] & low);
    let light = t[0] & U::splat(3);
    let id = (t[0] & low) >> U::splat(2);
    let z = t.map(|v| (v >> U::splat(16)).cast::<f32>());
    let top = z[0] + (z[1] - z[0]) * fx; let bot = z[2] + (z[3] - z[2]) * fx;
    let near = vabs(top + (bot - top) * fy - iz * s(IZ)).simd_lt(iz * s(IZ * 0.004) + s(1.5));
    let good = same & light.simd_ne(U::splat(2)) & id.simd_eq(oid & U::splat(0x3fff));
    let good: M = good.cast::<i32>() & near;
    if (need & !good).any() { return None }
    Some(light.cast::<f32>())
}
