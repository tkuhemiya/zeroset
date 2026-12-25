//! Results kept on disk between runs, each named by a hash of everything it was made from.
//! Nothing is ever changed in place: a different formula has a different name.
use std::{hash::{BuildHasherDefault, Hasher}, io::Write, os::fd::AsRawFd, os::unix::fs::MetadataExt, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, Arc, Mutex, RwLock}};
/// 128-bit running hash.
#[derive(Clone, Copy)]
pub struct Hash(u64, u64);
fn fold(a: u64, b: u64) -> u64 { let r = a as u128 * b as u128; r as u64 ^ (r >> 64) as u64 }
impl Hash {
    pub fn new(kind: u64) -> Hash { let mut h = Hash(0x9e37_79b9_7f4a_7c15, 0xc2b2_ae3d_27d4_eb4f); h.add(kind); h }
    #[inline(always)]
    pub fn add(&mut self, v: u64) { self.0 = fold(self.0 ^ v, 0xa076_1d64_78bd_642f) ^ self.1.rotate_left(23); self.1 = fold(self.1 ^ v.rotate_left(32), 0xe703_7ed1_a0b4_28db).wrapping_add(self.0) }
    pub fn bytes(&mut self, b: &[u8]) { self.add(b.len() as u64); for c in b.chunks(8) { let mut v = [0u8; 8]; v[..c.len()].copy_from_slice(c); self.add(u64::from_le_bytes(v)) } }
    pub fn get(mut self) -> u128 { self.add(1); self.add(2); (self.0 as u128) << 64 | self.1 as u128 }
}
/// Tables with a quick hash: inputs here are never hostile.
#[derive(Default, Clone, Copy)]
pub struct Quick(u64);
impl Hasher for Quick { fn finish(&self) -> u64 { self.0 ^ self.0 >> 32 } fn write(&mut self, b: &[u8]) { for c in b.chunks(8) { let mut v = [0u8; 8]; v[..c.len()].copy_from_slice(c); self.write_u64(u64::from_le_bytes(v)) } }
    fn write_u64(&mut self, v: u64) { self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15) } fn write_u32(&mut self, v: u32) { self.write_u64(v as u64) } fn write_u16(&mut self, v: u16) { self.write_u64(v as u64) } fn write_u8(&mut self, v: u8) { self.write_u64(v as u64) } fn write_usize(&mut self, v: usize) { self.write_u64(v as u64) } }
pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<Quick>>;
pub type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<Quick>>;
/// Which engine this is. Saved results from any other build are never used.
pub fn engine() -> u128 { let mut h = Hash::new(1); if let Ok(m) = std::fs::metadata("/proc/self/exe") { for v in [m.len(), m.mtime() as u64, m.mtime_nsec() as u64] { h.add(v) } } h.get() }

/// One file of records: name, length, check, then the bytes. It only ever grows.
pub struct Store { map: HashMap<u128, (usize, usize)>, ptr: *const u8, new: Mutex<(Vec<u8>, HashMap<u128, ()>)>, path: String, pub hits: AtomicUsize, pub misses: AtomicUsize }
unsafe impl Sync for Store {} unsafe impl Send for Store {}
const HEAD: usize = 32;
impl Store {
    /// The file is mapped as runnable, because it holds machine code.
    fn open(path: String) -> Store {
        let mut s = Store { map: HashMap::default(), ptr: std::ptr::null(), new: Default::default(), path, hits: 0.into(), misses: 0.into() };
        let Ok(f) = std::fs::File::open(&s.path) else { return s }; let len = f.metadata().map_or(0, |m| m.len() as usize); if len == 0 { return s }
        let p = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_EXEC, libc::MAP_PRIVATE | libc::MAP_POPULATE, f.as_raw_fd(), 0) }; if p as isize == -1 { return s }
        s.ptr = p as *const u8; let b = unsafe { std::slice::from_raw_parts(s.ptr, len) }; let mut at = 0;
        while at + HEAD <= len { let name = u128::from_le_bytes(b[at..at + 16].try_into().unwrap()); let n = u64::from_le_bytes(b[at + 16..at + 24].try_into().unwrap()) as usize; let sum = u64::from_le_bytes(b[at + 24..at + 32].try_into().unwrap()); let end = at + HEAD + n; if end > len || check(name, &b[at + HEAD..end]) != sum { break } s.map.insert(name, (at + HEAD, n)); at = end.next_multiple_of(32) }
        s
    }
    pub fn get(&self, name: u128) -> Option<&'static [u8]> { let r = self.map.get(&name).map(|&(a, n)| unsafe { std::slice::from_raw_parts(self.ptr.add(a), n) }); if r.is_some() { &self.hits } else { &self.misses }.fetch_add(1, Relaxed); r }
    pub fn put(&self, name: u128, b: &[u8]) { let mut n = self.new.lock().unwrap(); if self.map.contains_key(&name) || n.1.insert(name, ()).is_some() { return } let v = &mut n.0; v.extend(name.to_le_bytes()); v.extend((b.len() as u64).to_le_bytes()); v.extend(check(name, b).to_le_bytes()); v.extend(b); let l = v.len().next_multiple_of(32); v.resize(l, 0) }
    /// Add what this run found out.
    pub fn save(&self) { let n = self.new.lock().unwrap(); if n.0.is_empty() { return } if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(&self.path) { let _ = f.write_all(&n.0); } }
}
fn check(name: u128, b: &[u8]) -> u64 { let mut h = Hash::new(name as u64); h.bytes(b); h.get() as u64 }
static NOW: RwLock<Option<Arc<Store>>> = RwLock::new(None);
/// Use the store in `dir`, or none.
pub fn start(dir: Option<&str>) { *NOW.write().unwrap() = dir.map(|d| Arc::new(Store::open(format!("{d}/math-{:016x}.bin", engine() as u64)))) }
pub fn now() -> Option<Arc<Store>> { NOW.read().unwrap().clone() }
/// Numbers worked out once per name.
pub fn numbers(name: u128, f: impl FnOnce() -> Vec<f32>) -> Vec<f32> {
    let Some(s) = now() else { return f() }; if let Some(b) = s.get(name) { return b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect() }
    let v = f(); s.put(name, &v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()); v
}
