//! What the last run drew, kept in a mapped file and changed in place, with a note for every 8x8 block of where its rays
//! went and what they landed on. That tells which blocks a change can reach.
use crate::store::HashMap;
use crate::{graph::{Op::*, *}, plan::*, run::Worker, store::Hash};
use std::{os::fd::AsRawFd, sync::atomic::{AtomicU64, Ordering::SeqCst}};
/// One kind of ray over one block: a box around where rays start, one around where they end, widened by their softness.
/// Every ray lies in the hull of the two. `parts`: what they landed on.
#[derive(Clone, Copy)] #[repr(C)]
pub struct Note { a: [f32; 6], b: [f32; 6], pub parts: u128 }
pub const NONE: Note = Note { a: [f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN], b: [f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN], parts: 0 };
impl Note {
    pub fn add(&mut self, o: &Note) { for k in 0..3 { self.a[k] = self.a[k].min(o.a[k]); self.b[k] = self.b[k].min(o.b[k]); self.a[k + 3] = self.a[k + 3].max(o.a[k + 3]); self.b[k + 3] = self.b[k + 3].max(o.b[k + 3]) } self.parts |= o.parts }
    /// Can any of these rays have come near this box?
    pub fn touches(&self, lo: &[f32; 3], hi: &[f32; 3]) -> bool {
        if self.a[0] > self.a[3] { return false } let (mut s0, mut s1) = (0f32, 1f32);
        let mut cut = |c: f32, d: f32| if d > 0.0 { s1 = s1.min(-c / d) } else if d < 0.0 { s0 = s0.max(-c / d) } else if c > 0.0 { s1 = -1.0 };
        for k in 0..3 { cut(self.a[k] - hi[k], self.b[k] - self.a[k]); cut(lo[k] - self.a[k + 3], self.a[k + 3] - self.b[k + 3]) } s0 <= s1 + 1e-5
    }
}
/// Where the rays of group `q` went, one note per kind of ray.
pub fn note(p: &Plan, w: &Worker, q: usize, out: &mut Vec<Note>) {
    out.clear(); let at = |s: usize| -> &[f32] { &w.st[(q * p.slots + s) * 8..][..8] };
    for (ri, r) in p.rays.iter().enumerate() { if !r.seeks() { out.push(NONE); continue } let mut n = NONE; for i in 0..8 { if !r.active.iter().all(|&(c, y)| (at(c)[i].to_bits() != 0) == y) { continue } let end = at(r.hits)[i].min(at(r.args[6])[i]); if !(end >= 0.0) { continue } let wide = 0.002 + end * (0.001 + at(r.args[7])[i]);
            for k in 0..3 { let a = at(r.args[k])[i]; let b = a + at(r.args[k + 3])[i] * end; n.a[k] = n.a[k].min(a - 0.002); n.a[k + 3] = n.a[k + 3].max(a + 0.002); n.b[k] = n.b[k].min(b - wide); n.b[k + 3] = n.b[k + 3].max(b + wide) } if at(r.hits + 1)[i].to_bits() != 0 { n.parts |= 1 << w.ids[ri][q][i] } } out.push(n) }
    // what the averages noted on their own rays
    for (r, i) in p.rays.iter().zip(&w.inner) { if let (Some(m), Some(i)) = (&r.many, i) { let _ = m; out.extend_from_slice(&i.gone[q]) } }
}
/// A part as it was: its formula's name and its box.
#[derive(Clone, Copy)] #[repr(C)]
pub struct Part { pub name: u128, pub lo: [f32; 3], pub hi: [f32; 3], pub pad: [u32; 2] }
/// Sizes and places inside the file for one picture.
#[derive(Clone)]
pub struct Room { pub w: usize, pub h: usize, pub bw: usize, pub bh: usize, sig: usize, parts: usize, surf: usize, notes: usize, listed: usize, img: usize, raw: usize, plane: usize, pub nr: usize, pub nc: usize, own: usize, answers: [Answers; 2] }
/// What rays found, for the middle of each pixel and for the extra samples: `have` has a bit for each kind of ray and
/// block. `lanes`: the most rays of one kind in a block, or 0 if nothing is kept.
#[derive(Clone, Copy)]
struct Answers { have: usize, found: usize, near: usize, lanes: usize }
/// The most room for ray answers in one picture. Only what is used takes up disk.
const MOST: usize = 4 << 30;
/// The most parts one world can join.
pub const PARTS: usize = 128;
/// A mapped file, or plain memory.
pub struct Snap { _file: Option<std::fs::File>, ptr: *mut u8, len: usize, pub rooms: Vec<Room>, pub strips: usize, pub ok: bool, pub kept: bool }
unsafe impl Sync for Snap {} unsafe impl Send for Snap {}
impl Drop for Snap { fn drop(&mut self) { unsafe { libc::munmap(self.ptr as _, self.len); } } }
impl Snap {
    /// `sizes`: width, height, values, values kept unsmoothed, kinds of ray, samples, kinds of ray outside averages.
    pub fn open(path: Option<String>, sizes: &[(usize, usize, usize, usize, usize, usize, usize)], strips: usize) -> Snap {
        let mut at = 4096; let mut take = |n: usize| { let a = at; at = (at + n).next_multiple_of(4096); a }; let mut h = Hash::new(7); h.add(crate::store::engine() as u64); h.add(strips as u64);
        let rooms = sizes.iter().map(|&(w, hh, nc, nraw, nr, sm, own)| { for v in [w, hh, nc, nraw, nr, sm, own] { h.add(v as u64) } let (bw, bh) = (w.div_ceil(8), hh.div_ceil(8)); let plane = w * hh; Room { w, h: hh, bw, bh, sig: take(16), parts: take(PARTS * nr.max(1) * size_of::<Part>()), surf: take(PARTS * nr.max(1) * 16), notes: take(bw * bh * nr * size_of::<Note>()), listed: take(bw * bh * 8), img: take(plane * 4 * nc), raw: take(plane * 4 * nraw), plane, nr, nc, own, answers: [64, if sm > 1 && sm <= 8 { 64 * sm } else { 0 }].map(|lanes| { let all = bw * bh * own; let lanes = if all * (8 + lanes * 9) > MOST { 0 } else { lanes }; let some = lanes.min(1); Answers { have: take(bw * bh * 8 * some), found: take(all * (8 + lanes * 5) * some), near: take(all * lanes * 4), lanes } }) } }).collect(); let strips = take(strips); let len = at; let id = h.get() as u64;
        // someone else drawing the same picture? Then draw it without saving
        let file = path.and_then(|p| { let f = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&p).expect("can't open the saved picture"); (unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(f) });
        let kept = file.is_some(); let (ptr, ok) = unsafe { match &file { None => (libc::mmap(std::ptr::null_mut(), len, 3, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0), false),
            Some(f) => { let same = f.metadata().unwrap().len() == len as u64; if !same { f.set_len(0).unwrap(); f.set_len(len as u64).unwrap() }
                let m = libc::mmap(std::ptr::null_mut(), len, 3, libc::MAP_SHARED, f.as_raw_fd(), 0); (m, same && (*(m as *const AtomicU64)).load(SeqCst) == id) } } }; assert!(ptr as isize != -1, "no room for the picture");
        let s = Snap { _file: file, ptr: ptr as *mut u8, len, rooms, strips, ok, kept }; unsafe { *(s.ptr.add(8) as *mut u64) = id } s.mark(0); s
    }
    /// Remember exactly what was asked for, so the same question can be answered without any work.
    pub fn asked(&self, key: u128, w: usize, h: usize, strip: usize) { let v: &mut [u64] = self.arr(16, 6); v.copy_from_slice(&[key as u64, (key >> 64) as u64, self.strips as u64, w as u64, h as u64, strip as u64]) }
    fn mark(&self, v: u64) { unsafe { (*(self.ptr as *const AtomicU64)).store(v, SeqCst) } }
    /// Only from here on may the next run trust what is in the file.
    pub fn finish(&self) { if self.kept { self.mark(unsafe { *(self.ptr.add(8) as *const u64) }) } }
    #[allow(clippy::mut_from_ref)] fn arr<T>(&self, at: usize, n: usize) -> &mut [T] { debug_assert!(at + n * size_of::<T>() <= self.len); unsafe { std::slice::from_raw_parts_mut(self.ptr.add(at) as *mut T, n) } }
    #[allow(clippy::mut_from_ref)] pub fn sig(&self, k: usize) -> &mut u128 { &mut self.arr(self.rooms[k].sig, 1)[0] }
    #[allow(clippy::mut_from_ref)] pub fn parts(&self, k: usize, ray: usize) -> &mut [Part] { self.arr(self.rooms[k].parts + ray * PARTS * size_of::<Part>(), PARTS) }
    #[allow(clippy::mut_from_ref)] pub fn surf(&self, k: usize, ray: usize) -> &mut [u128] { self.arr(self.rooms[k].surf + ray * PARTS * 16, PARTS) }
    /// Callers only touch blocks of the tile they are working on.
    #[allow(clippy::mut_from_ref)] pub fn notes(&self, k: usize, block: usize) -> &mut [Note] { let r = &self.rooms[k]; self.arr(r.notes + block * r.nr * size_of::<Note>(), r.nr) }
    #[allow(clippy::mut_from_ref)] pub fn listed(&self, k: usize) -> &mut [u64] { let r = &self.rooms[k]; self.arr(r.listed, r.bw * r.bh) }
    pub fn img(&self, k: usize, c: usize) -> *mut f32 { let r = &self.rooms[k]; unsafe { self.ptr.add(r.img + c * r.plane * 4) as *mut f32 } }
    pub fn raw(&self, k: usize, c: usize) -> *mut f32 { let r = &self.rooms[k]; unsafe { self.ptr.add(r.raw + c * r.plane * 4) as *mut f32 } }
    /// Which kinds of ray have answers kept for a block.
    #[allow(clippy::mut_from_ref)] pub fn have(&self, k: usize, more: bool, block: usize) -> Option<&mut u64> { let a = &self.rooms[k].answers[more as usize]; (a.lanes > 0 && self.kept).then(|| &mut self.arr(a.have + block * 8, 1)[0]) }
    /// A name for what went in, then which part each ray met (255 for none), how far it went, and how close it came.
    #[allow(clippy::mut_from_ref, clippy::type_complexity)] pub fn answer(&self, k: usize, more: bool, ray: usize, block: usize) -> (&mut u64, &mut [u8], &mut [f32], &mut [f32]) { let r = &self.rooms[k]; let a = &r.answers[more as usize]; let i = ray * r.bw * r.bh + block; let at = a.found + i * (8 + a.lanes * 5); (&mut self.arr(at, 1)[0], self.arr(at + 8 + a.lanes * 4, a.lanes), self.arr(at + 8, a.lanes), self.arr(a.near + i * a.lanes * 4, a.lanes)) }
    /// Parts were renumbered: `to` says how.
    pub fn renumber(&self, k: usize, ray: usize, block: usize, to: &[usize]) { if ray >= self.rooms[k].own { return } for more in [false, true] { if let Some(h) = self.have(k, more, block) { if *h >> ray & 1 == 1 { for i in self.answer(k, more, ray, block).1 { if *i < 255 { *i = to[*i as usize] as u8 } } } } } }
    #[allow(clippy::mut_from_ref)] pub fn bytes(&self, at: usize, n: usize) -> &mut [u8] { self.arr(self.strips + at, n) }
}
/// The finished picture, if nothing at all changed since the last run.
pub fn again(path: &str, key: u128) -> Option<Vec<u8>> {
    use std::os::unix::fs::FileExt; let f = std::fs::File::open(path).ok()?; let mut b = [0u8; 64]; f.read_exact_at(&mut b, 0).ok()?; let v: Vec<u64> = b.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect(); if v[0] == 0 || v[0] != v[1] || v[2] != key as u64 || v[3] != (key >> 64) as u64 { return None }
    let (w, h, strip) = (v[5] as usize, v[6] as usize, v[7] as usize); let mut d = vec![0u8; h.div_ceil(crate::png_out::ROWS) * strip]; f.read_exact_at(&mut d, v[4]).ok()?; Some(crate::png_out::file(w, h, &d.chunks(strip).collect::<Vec<_>>()))
}
/// Which places of earlier pictures a block can read.
pub struct Reads { g: G, ord: Vec<Id>, list: Vec<(usize, Option<(Id, Id)>)> }
impl Reads {
    /// `owner`: which picture a value belongs to, and that picture's width.
    pub fn new(p: &Plan, owner: &dyn Fn(usize) -> (usize, usize)) -> Reads {
        let mut g = G::default(); let mut list = vec![]; let mut seen = HashMap::default();
        for &i in p.used.iter() { let Read(c, at) = p.g.ops[i as usize] else { continue }; let (pic, w) = owner(c as usize); if seen.insert((pic, at), ()).is_some() { continue }
            let xy = if let Add(a, b) = p.g.ops[at as usize] { let row = |i: Id| if let Mul(y, k) = p.g.ops[i as usize] { if p.g.val(k) == Some(w as f32) { Some(y) } else if p.g.val(y) == Some(w as f32) { Some(k) } else { None } } else { None }; row(a).map(|y| (b, y)).or(row(b).map(|y| (a, y))) } else { None };
            // only positions that come straight from the pixel can be bounded
            let xy = xy.filter(|&(x, y)| p.g.deep(&[x, y], false).iter().all(|&i| !matches!(p.g.ops[i as usize], Hit(..) | Read(..) | Var(2..)))).map(|(x, y)| { let v = g.copy(&p.g, &[x, y], false, |g, i| if let Var(k) = p.g.ops[i as usize] { Some(g.raw(Var(P + k))) } else { None }); (v[0], v[1]) }); list.push((pic, xy)) }
        let roots: Vec<Id> = list.iter().filter_map(|l| l.1).flat_map(|l| [l.0, l.1]).collect(); let ord = g.deep(&roots, false); Reads { g, ord, list }
    }
    pub fn any(&self) -> bool { !self.list.is_empty() }
    /// Does this stretch of the picture read a changed block? `tmp` is scratch space.
    pub fn changed(&self, x: (f32, f32), y: (f32, f32), done: &[Changed], tmp: &mut Vec<(f32, f32)>) -> bool {
        tmp.clear(); crate::facts::range(&self.g, &self.ord, [x, y, (0.0, 0.0)], &HashMap::default(), tmp);
        self.list.iter().any(|&(pic, xy)| { let c = &done[pic]; if !c.any { return false } let Some((x, y)) = xy else { return true }; let b = |v: f32, n: usize| (v.max(0.0) as usize / 8).min(n - 1); let wider = |v: (f32, f32)| (v.0 - 1.0, v.1 + 1.0); let (x, y) = (wider(tmp[x as usize]), wider(tmp[y as usize])); if x.0.is_nan() || x.1.is_nan() || y.0.is_nan() || y.1.is_nan() { return true }
            (b(y.0, c.bh)..=b(y.1, c.bh)).any(|j| c.blocks[j * c.bw + b(x.0, c.bw)..=j * c.bw + b(x.1, c.bw)].iter().any(|v| *v)) })
    }
}
/// Blocks of a finished picture whose values are not what they were in the last run.
pub struct Changed { pub any: bool, pub bw: usize, pub bh: usize, pub blocks: Vec<bool> }
