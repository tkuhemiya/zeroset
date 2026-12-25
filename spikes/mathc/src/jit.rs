//! Formula to AVX2 machine code. One pass, straight-line, registers freed by next use.
use crate::graph::{Op::*, *};
use iced_x86::code_asm::{registers::*, *};
pub struct Code { ptr: *mut u8, cap: usize, pub bytes: usize, pub consts: Vec<[f32; 8]>, pub spills: usize }
unsafe impl Sync for Code {} unsafe impl Send for Code {}
impl Drop for Code { fn drop(&mut self) { unsafe { libc::munmap(self.ptr as _, self.cap); } } }
const Y: [AsmRegisterYmm; 16] = [ymm0, ymm1, ymm2, ymm3, ymm4, ymm5, ymm6, ymm7, ymm8, ymm9, ymm10, ymm11, ymm12, ymm13, ymm14, ymm15];

impl Code {
    /// `x` holds 8 lanes per input, `out` 8 lanes per result.
    #[inline(always)]
    pub unsafe fn run(&self, x: *const f32, out: *mut f32) { self.run_with(x, out, self.consts.as_ptr()) }
    #[inline(always)]
    pub unsafe fn run_with(&self, x: *const f32, out: *mut f32, k: *const [f32; 8]) { let f: extern "sysv64" fn(*const f32, *mut f32, *const [f32; 8]) = std::mem::transmute(self.ptr); f(x, out, k) }
}
pub fn compile(g: &G, roots: &[Id]) -> Code {
    let (g, roots) = g.expand(roots); let (g, roots) = (&g, &roots[..]);
    let ord = g.order(roots);
    let mut uses: Vec<Vec<usize>> = vec![vec![]; g.ops.len()];
    let count = |id: Id| ord.iter().filter(|&&i| g.ops[i as usize].args().contains(&Some(id))).count();
    // a*b+c in one instruction, when the product is used only there
    let mut fused = vec![None; g.ops.len()]; let mut gone = vec![false; g.ops.len()];
    for &i in &ord { let (a, b, neg) = match g.ops[i as usize] { Add(a, b) => (a, b, false), Sub(a, b) => (b, a, true), _ => continue };
        for (m, c) in [(a, b), (b, a)] { if neg && m != a { continue } if let Mul(p, q) = g.ops[m as usize] { if !gone[m as usize] && fused[m as usize].is_none() && !roots.contains(&m) && count(m) == 1 { fused[i as usize] = Some((p, q, c, neg)); gone[m as usize] = true; break } } } }
    let ord: Vec<Id> = ord.into_iter().filter(|&i| !gone[i as usize]).collect();
    let args = |i: Id| -> Vec<Id> { if let Some((p, q, c, _)) = fused[i as usize] { vec![p, q, c] } else { g.ops[i as usize].args().into_iter().flatten().collect() } };
    for (n, &i) in ord.iter().enumerate() { for a in args(i) { uses[a as usize].push(n) } }
    for &r in roots { uses[r as usize].push(usize::MAX) }
    let mut a = CodeAssembler::new(64).unwrap();
    let (mut consts, mut kpos) = (vec![], std::collections::HashMap::new());
    let mut reg: [Option<Id>; 16] = [None; 16]; let mut at: Vec<Option<usize>> = vec![None; g.ops.len()]; let mut slot: Vec<Option<i32>> = vec![None; g.ops.len()]; let mut slots = 0;
    let frame = a.create_label(); let _ = frame;
    a.push(rbp).unwrap(); a.mov(rbp, rsp).unwrap(); a.sub(rsp, 32 * 512).unwrap(); a.and(rsp, -32i32).unwrap();
    let mut abs = |v: f32, consts: &mut Vec<[f32; 8]>| -> i32 { *kpos.entry(v.to_bits()).or_insert_with(|| { consts.push([v; 8]); (consts.len() as i32 - 1) * 32 }) };
    for (n, &i) in ord.iter().enumerate() {
        let next = |id: Id| uses[id as usize].iter().copied().find(|&u| u >= n).unwrap_or(0);
        macro_rules! home { ($id:expr) => {{ let id: Id = $id; match g.ops[id as usize] { C(b) => ymmword_ptr(rdx + abs(f32::from_bits(b), &mut consts)), Var(k) if slot[id as usize].is_none() => ymmword_ptr(rdi + 32 * k as i32), _ => ymmword_ptr(rsp + 32 * slot[id as usize].unwrap()) } }} }
        macro_rules! take { ($keep:expr) => {{ let keep: &[usize] = $keep; let r = match (0..16).find(|&r| reg[r].is_none() && !keep.contains(&r)) { Some(r) => r, None => {
            let r = (0..16).filter(|r| !keep.contains(r)).max_by_key(|&r| next(reg[r].unwrap())).unwrap(); let id = reg[r].unwrap(); let q = g.ops[id as usize];
            if slot[id as usize].is_none() && !matches!(q, C(_) | Var(_)) { slot[id as usize] = Some(slots); slots += 1; assert!(slots < 510); a.vmovaps(ymmword_ptr(rsp + 32 * slot[id as usize].unwrap()), Y[r]).unwrap(); }
            at[id as usize] = None; r } }; reg[r] = None; r }} }
        macro_rules! load { ($id:expr, $keep:expr) => {{ let id: Id = $id; match at[id as usize] { Some(r) => r, None => { let r = take!($keep); let m = home!(id); a.vmovups(Y[r], m).unwrap(); reg[r] = Some(id); at[id as usize] = Some(r); r } } }} }
        if matches!(g.ops[i as usize], C(_) | Var(_)) { continue }
        let ar = args(i);
        // which operands may stay in memory: the last one of a commutative or right-hand position
        let mut held = vec![]; let r0 = load!(ar[0], &held); held.push(r0);
        let mut rs = vec![r0];
        let last_mem = ar.len() == 2 && at[ar[1] as usize].is_none() && ar[1] != ar[0];
        for (k, &x) in ar.iter().enumerate().skip(1) { if last_mem && k == 1 { continue } let r = load!(x, &held); held.push(r); rs.push(r) }
        let mem = if last_mem { Some(home!(ar[1])) } else { None };
        for &x in &ar { if uses[x as usize].iter().all(|&u| u <= n) { if let Some(r) = at[x as usize].take() { reg[r] = None } } }
        if let Some((_, _, c, neg)) = fused[i as usize] {
            // the sum's register is overwritten unless it is still needed
            let live = uses[c as usize].iter().any(|&u| u > n);
            let d = if live { let d = take!(&held); a.vmovaps(Y[d], Y[rs[2]]).unwrap(); d } else { rs[2] };
            if rs[2] == d && (rs[0] == d || rs[1] == d) && !live && (ar[0] == c || ar[1] == c) { /* c is also a factor: fma reads before writing */ }
            if neg { a.vfnmadd231ps(Y[d], Y[rs[0]], Y[rs[1]]).unwrap() } else { a.vfmadd231ps(Y[d], Y[rs[0]], Y[rs[1]]).unwrap() }
            reg[d] = Some(i); at[i as usize] = Some(d);
        } else {
            let d = take!(&held.iter().copied().filter(|&r| reg[r].is_some()).collect::<Vec<_>>()); let (d_, x) = (Y[d], Y[r0]);
            macro_rules! bin { ($f:ident) => { match mem { Some(m) => a.$f(d_, x, m).unwrap(), None => a.$f(d_, x, Y[rs[1]]).unwrap() } } }
            match g.ops[i as usize] { Add(..) => bin!(vaddps), Sub(..) => bin!(vsubps), Mul(..) => bin!(vmulps), Div(..) => bin!(vdivps), Min(..) => bin!(vminps), Max(..) => bin!(vmaxps),
                Abs(_) => { let m = abs(f32::from_bits(0x7fff_ffff), &mut consts); a.vandps(d_, x, ymmword_ptr(rdx + m)).unwrap() } Sqrt(_) => a.vsqrtps(d_, x).unwrap(), Round(_) => a.vroundps(d_, x, 8).unwrap(), _ => unreachable!() }
            reg[d] = Some(i); at[i as usize] = Some(d);
        }
        for (k, &r) in roots.iter().enumerate() { if r == i { a.vmovups(ymmword_ptr(rsi + 32 * k as i32), Y[at[i as usize].unwrap()]).unwrap() } }
    }
    for (k, &r) in roots.iter().enumerate() { if matches!(g.ops[r as usize], C(_) | Var(_)) { let m = match g.ops[r as usize] { C(b) => ymmword_ptr(rdx + abs(f32::from_bits(b), &mut consts)), Var(v) => ymmword_ptr(rdi + 32 * v as i32), _ => unreachable!() }; a.vmovups(ymm0, m).unwrap(); a.vmovups(ymmword_ptr(rsi + 32 * k as i32), ymm0).unwrap() } }
    a.vzeroupper().unwrap(); a.mov(rsp, rbp).unwrap(); a.pop(rbp).unwrap(); a.ret().unwrap();
    let b = a.assemble(0).unwrap();
    unsafe { let cap = b.len().next_multiple_of(4096); let p = libc::mmap(std::ptr::null_mut(), cap, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) as *mut u8;
        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); assert_eq!(libc::mprotect(p as _, cap, libc::PROT_READ | libc::PROT_EXEC), 0);
        Code { ptr: p, cap, bytes: b.len(), consts, spills: slots as usize } }
}
