//! Formula to AVX2 machine code, eight points at a time.
use crate::store::HashMap;
use crate::graph::{Op::*, *};
use iced_x86::code_asm::{registers::*, *};
pub struct Code { ptr: *mut u8, cap: usize, pub bytes: usize, consts: Vec<[f32; 8]>, pub ops: usize }
unsafe impl Sync for Code {} unsafe impl Send for Code {}
impl Drop for Code { fn drop(&mut self) { if self.cap > 0 { unsafe { libc::munmap(self.ptr as _, self.cap); } } } }
const Y: [AsmRegisterYmm; 16] = [ymm0, ymm1, ymm2, ymm3, ymm4, ymm5, ymm6, ymm7, ymm8, ymm9, ymm10, ymm11, ymm12, ymm13, ymm14, ymm15];
impl Code {
    /// Reads inputs from and writes results to blocks of 8 floats. `pics` points at stored picture channels.
    #[inline(always)]
    pub unsafe fn run(&self, x: *const f32, out: *mut f32, pics: *const *const f32) { let f: extern "sysv64" fn(*const f32, *mut f32, *const [f32; 8], *const *const f32) = std::mem::transmute(self.ptr); f(x, out, self.consts.as_ptr(), pics) }
}
/// Each root is a node and the block its value goes to.
pub fn compile(g: &G, roots: &[(Id, usize)]) -> Code {
    let n0 = g.ops.len(); let ids: Vec<Id> = roots.iter().map(|r| r.0).collect();
    // depth-first order keeps values close to where they are used
    let ord = g.deep(&ids, false);
    // machine code reads every plain number from a table, so formulas that differ only in numbers can share it
    let mut plain = vec![]; let store = crate::store::now(); let name = if store.is_some() { g.name(&ord, roots, 100, Some(&mut plain)) } else { 0 };
    if let Some(b) = store.as_ref().and_then(|s| s.get(name)) { let word = |k: usize| u32::from_le_bytes(b[4 * k..4 * k + 4].try_into().unwrap()); let nc = word(0) as usize;
        let consts = (0..nc).map(|k| { let v = word(2 + k); let bits = if word(2 + nc + k) == 0 { v } else { plain[v as usize] }; [f32::from_bits(bits); 8] }).collect(); let code = &b[8 + 8 * nc..]; return Code { ptr: code.as_ptr() as *mut u8, cap: 0, bytes: code.len(), consts, ops: word(1) as usize } }
    let mut count = vec![0u32; n0]; for &i in &ord { for a in g.ops[i as usize].args().into_iter().flatten() { count[a as usize] += 1 } }
    let mut is_root = vec![false; n0]; for &r in &ids { is_root[r as usize] = true }
    // a*b+c in one instruction, when the product is used only there
    let mut fused = vec![None; n0]; let mut gone = vec![false; n0];
    for &i in &ord { let (a, b, neg) = match g.ops[i as usize] { Add(a, b) => (a, b, false), Sub(a, b) => (b, a, true), _ => continue };
        for (m, c) in [(a, b), (b, a)] { if neg && m != a { continue } if let Mul(p, q) = g.ops[m as usize] { if !gone[m as usize] && fused[m as usize].is_none() && !is_root[m as usize] && count[m as usize] == 1 { fused[i as usize] = Some((p, q, c, neg)); gone[m as usize] = true; break } } } }
    let ord: Vec<Id> = ord.into_iter().filter(|&i| !gone[i as usize]).collect();
    let args = |i: Id| -> Vec<Id> { if let Some((p, q, c, _)) = fused[i as usize] { vec![p, q, c] } else { g.ops[i as usize].args().into_iter().flatten().collect() } };
    let mut uses: Vec<Vec<usize>> = vec![vec![]; n0]; for (n, &i) in ord.iter().enumerate() { for a in args(i) { uses[a as usize].push(n) } }
    let mut a = CodeAssembler::new(64).unwrap();
    let (mut consts, mut kpos) = (vec![], HashMap::default());
    let mut reg: [Option<Id>; 16] = [None; 16]; let mut at: Vec<Option<usize>> = vec![None; n0]; let mut slot: Vec<Option<i32>> = vec![None; n0]; let mut free: Vec<i32> = vec![]; let mut slots = 0;
    const FRAME: i32 = 6000;
    a.push(rbp).unwrap(); a.mov(rbp, rsp).unwrap(); a.sub(rsp, 32 * FRAME + 32).unwrap(); a.and(rsp, -32i32).unwrap();
    let mut k = |v: u32, consts: &mut Vec<[f32; 8]>| -> i32 { *kpos.entry(v).or_insert_with(|| { consts.push([f32::from_bits(v); 8]); (consts.len() as i32 - 1) * 32 }) };
    for (n, &i) in ord.iter().enumerate() {
        let next = |id: Id| uses[id as usize].iter().copied().find(|&u| u >= n).unwrap_or(0);
        macro_rules! home { ($id:expr) => {{ let id: Id = $id; match g.ops[id as usize] { C(b) => ymmword_ptr(rdx + k(b, &mut consts)), Var(v) if slot[id as usize].is_none() => ymmword_ptr(rdi + 32 * v as i32), _ => ymmword_ptr(rsp + 32 * slot[id as usize].unwrap()) } }} }
        macro_rules! take { ($keep:expr) => {{ let keep: &[usize] = $keep; let r = match (0..16).find(|&r| reg[r].is_none() && !keep.contains(&r)) { Some(r) => r, None => {
            let r = (0..16).filter(|r| !keep.contains(r) && reg[*r].is_some()).max_by_key(|&r| next(reg[r].unwrap())).unwrap(); let id = reg[r].unwrap();
            if slot[id as usize].is_none() && !matches!(g.ops[id as usize], C(_) | Var(_)) { let s = free.pop().unwrap_or_else(|| { slots += 1; slots - 1 }); assert!(s < FRAME, "formula too large"); slot[id as usize] = Some(s); a.vmovaps(ymmword_ptr(rsp + 32 * s), Y[r]).unwrap(); }
            at[id as usize] = None; r } }; reg[r] = None; r }} }
        macro_rules! load { ($id:expr, $keep:expr) => {{ let id: Id = $id; match at[id as usize] { Some(r) => r, None => { let r = take!($keep); let m = home!(id); a.vmovups(Y[r], m).unwrap(); reg[r] = Some(id); at[id as usize] = Some(r); r } } }} }
        if matches!(g.ops[i as usize], C(_) | Var(_)) { continue }
        let ar = args(i); let mut held = vec![]; let r0 = load!(ar[0], &held); held.push(r0); let mut rs = vec![r0];
        let last_mem = ar.len() == 2 && at[ar[1] as usize].is_none() && ar[1] != ar[0];
        for (j, &x) in ar.iter().enumerate().skip(1) { if last_mem && j == 1 { continue } let r = load!(x, &held); held.push(r); rs.push(r) }
        let mem = if last_mem { Some(home!(ar[1])) } else { None };
        let mut done = vec![]; // slots reusable once this operation has read them
        for &x in &ar { if uses[x as usize].last().map_or(true, |&u| u <= n) { if let Some(r) = at[x as usize].take() { reg[r] = None } if let Some(s) = slot[x as usize].take() { done.push(s) } } }
        if let Some((_, _, c, neg)) = fused[i as usize] {
            let live = reg[rs[2]] == Some(c);
            let d = if live { let d = take!(&held); a.vmovaps(Y[d], Y[rs[2]]).unwrap(); d } else { rs[2] };
            if neg { a.vfnmadd231ps(Y[d], Y[rs[0]], Y[rs[1]]).unwrap() } else { a.vfmadd231ps(Y[d], Y[rs[0]], Y[rs[1]]).unwrap() }
            reg[d] = Some(i); at[i as usize] = Some(d);
        } else if let Read(chan, _) = g.ops[i as usize] {
            let ix = take!(&held); held.push(ix); let mask = take!(&held); held.push(mask); let d = take!(&held);
            a.vcvtps2dq(Y[ix], Y[r0]).unwrap(); a.vpcmpeqd(Y[mask], Y[mask], Y[mask]).unwrap(); a.mov(rax, qword_ptr(rcx + 8 * chan as i32)).unwrap(); a.vgatherdps_3(Y[d], ymmword_ptr(rax + Y[ix] * 4), Y[mask]).unwrap();
            reg[d] = Some(i); at[i as usize] = Some(d);
        } else {
            let d = take!(&held.iter().copied().filter(|&r| reg[r].is_some()).collect::<Vec<_>>()); let (d_, x) = (Y[d], Y[r0]);
            macro_rules! bin { ($f:ident) => { match mem { Some(m) => a.$f(d_, x, m).unwrap(), None => a.$f(d_, x, Y[rs[1]]).unwrap() } } }
            match g.ops[i as usize] { Add(..) => bin!(vaddps), Sub(..) => bin!(vsubps), Mul(..) => bin!(vmulps), Div(..) => bin!(vdivps), Min(..) => bin!(vminps), Max(..) => bin!(vmaxps), And(..) => bin!(vandps), Or(..) => bin!(vorps),
                Lt(..) => match mem { Some(m) => a.vcmpps(d_, x, m, 1).unwrap(), None => a.vcmpps(d_, x, Y[rs[1]], 1).unwrap() },
                Abs(_) => { let m = k(0x7fff_ffff, &mut consts); a.vandps(d_, x, ymmword_ptr(rdx + m)).unwrap() } Not(_) => { let m = k(YES, &mut consts); a.vxorps(d_, x, ymmword_ptr(rdx + m)).unwrap() }
                Sqrt(_) => { let m = k(0, &mut consts); a.vmaxps(d_, x, ymmword_ptr(rdx + m)).unwrap(); a.vsqrtps(d_, d_).unwrap() } Round(_) => a.vroundps(d_, x, 8).unwrap(), Floor(_) => a.vroundps(d_, x, 9).unwrap(),
                Sel(..) => a.vblendvps(d_, Y[rs[2]], Y[rs[1]], x).unwrap(), _ => unreachable!() }
            reg[d] = Some(i); at[i as usize] = Some(d);
        }
        free.append(&mut done);
        let r = at[i as usize].unwrap(); if is_root[i as usize] { for &(q, o) in roots { if q == i { a.vmovups(ymmword_ptr(rsi + 32 * o as i32), Y[r]).unwrap() } } }
        if uses[i as usize].is_empty() { reg[r] = None; at[i as usize] = None }
    }
    for &(r, o) in roots { let m = match g.ops[r as usize] { C(b) => ymmword_ptr(rdx + k(b, &mut consts)), Var(v) => ymmword_ptr(rdi + 32 * v as i32), _ => continue }; a.vmovups(ymm0, m).unwrap(); a.vmovups(ymmword_ptr(rsi + 32 * o as i32), ymm0).unwrap() }
    a.mov(rsp, rbp).unwrap(); a.pop(rbp).unwrap(); a.ret().unwrap();
    let b = a.assemble(0).unwrap();
    if let Some(s) = store { let mut v: Vec<u8> = vec![]; for x in [consts.len() as u32, ord.len() as u32] { v.extend(x.to_le_bytes()) } let find: Vec<(u32, u32)> = consts.iter().map(|c| { let b = c[0].to_bits(); match plain.iter().position(|p| *p == b) { Some(k) => (k as u32, 1), None => (b, 0) } }).collect(); for f in &find { v.extend(f.0.to_le_bytes()) } for f in &find { v.extend(f.1.to_le_bytes()) } v.extend(&b); s.put(name, &v) }
    unsafe { let cap = b.len().next_multiple_of(4096); let p = libc::mmap(std::ptr::null_mut(), cap, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) as *mut u8; assert!(p as isize != -1);
        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); assert_eq!(libc::mprotect(p as _, cap, libc::PROT_READ | libc::PROT_EXEC), 0);
        Code { ptr: p, cap, bytes: b.len(), consts, ops: ord.len() } }
}
