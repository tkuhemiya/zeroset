//! PNG in strips of 16 rows, each packed by itself: in parallel, and only again when its pixels changed.
use flate2::{Compress, Compression, FlushCompress};
pub const ROWS: usize = 16;
/// Most a strip can take, with 16 bytes in front for its size and its sums.
pub fn room(w: usize) -> usize { let n = (w * 3 + 1) * ROWS; (n + n / 100 + 256).next_multiple_of(64) }
fn adler(b: &[u8]) -> (u32, u32) { let (mut x, mut y) = (0u32, 0u32); for c in b.chunks(4096) { for &v in c { x += v as u32; y += x } x %= 65521; y %= 65521 } (x, y) }
/// `rgb`: the strip's rows. Leaves size, sum over the strip's own bytes, and a whole IDAT chunk.
pub fn pack(rgb: &[u8], w: usize, out: &mut [u8]) {
    let n = w * 3; let mut f = Vec::with_capacity(rgb.len() + ROWS); for (y, row) in rgb.chunks(n).enumerate() { if y == 0 { f.push(1); f.extend_from_slice(&row[..3]); f.extend(row[3..].iter().zip(row).map(|(a, b)| a.wrapping_sub(*b))) } else { let up = &rgb[(y - 1) * n..y * n]; f.push(2); f.extend(row.iter().zip(up).map(|(a, b)| a.wrapping_sub(*b))) } }
    let mut c = Compress::new(Compression::new(1), false); let mut z = vec![0u8; out.len() - 32]; c.compress(&f, &mut z, FlushCompress::Sync).unwrap(); assert_eq!(c.total_in() as usize, f.len()); let len = c.total_out() as usize;
    let (a, b) = adler(&f); let mut chunk = Vec::with_capacity(len + 12); piece(&mut chunk, b"IDAT", &z[..len]); for (k, v) in [chunk.len() as u32, f.len() as u32, a, b].into_iter().enumerate() { out[4 * k..4 * k + 4].copy_from_slice(&v.to_le_bytes()) } out[16..16 + chunk.len()].copy_from_slice(&chunk);
}
fn piece(o: &mut Vec<u8>, kind: &[u8; 4], d: &[u8]) { o.extend((d.len() as u32).to_be_bytes()); o.extend(kind); o.extend(d); let mut c = flate2::Crc::new(); c.update(kind); c.update(d); o.extend(c.sum().to_be_bytes()) }
pub fn file(w: usize, h: usize, strips: &[&[u8]]) -> Vec<u8> {
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec(); let mut d = vec![]; d.extend((w as u32).to_be_bytes()); d.extend((h as u32).to_be_bytes()); d.extend([8, 2, 0, 0, 0]); piece(&mut o, b"IHDR", &d); piece(&mut o, b"IDAT", &[0x78, 0x01]); let (mut a, mut b) = (1u64, 0u64);
    for s in strips { let v = |k: usize| u32::from_le_bytes(s[4 * k..4 * k + 4].try_into().unwrap()) as u64; o.extend(&s[16..16 + v(0) as usize]); b = (b + v(3) + v(1) % 65521 * a) % 65521; a = (a + v(2)) % 65521 }
    piece(&mut o, b"IDAT", &[&[3u8, 0][..], &((b << 16 | a) as u32).to_be_bytes()].concat()); piece(&mut o, b"IEND", &[]); o
}
