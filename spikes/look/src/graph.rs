//! Arithmetic graph. This is all the engine knows about: no shapes, no lights, no materials.
pub type Id = u32;
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Op {
    Var(u16), C(u32),
    /// Result `.1` of following ray `.0`: 0 distance, 1 hit mask, 2 closest approach.
    Hit(u8, u8),
    Add(Id, Id), Sub(Id, Id), Mul(Id, Id), Div(Id, Id), Min(Id, Id), Max(Id, Id), Lt(Id, Id), And(Id, Id), Or(Id, Id),
    Abs(Id), Sqrt(Id), Round(Id), Floor(Id), Not(Id), Sel(Id, Id, Id),
    /// Channel `.0` of a stored picture at index `.1`.
    Read(u16, Id),
    /// Same value as `.1`, plus facts number `.0`.
    Known(u16, Id),
}
use crate::store::HashMap;
use Op::*;
#[derive(Clone, PartialEq, Debug)]
pub struct Fact { pub inputs: Vec<Id>, pub low: f32, pub high: f32, pub steep: f32, pub bend: f32, pub average: bool }
#[derive(Default, Clone)]
pub struct G { pub ops: Vec<Op>, seen: HashMap<Op, Id>, pub facts: Vec<Fact> }
pub const YES: u32 = u32::MAX;
/// Numbers the machine code itself relies on.
pub const SPECIAL: [u32; 3] = [0, 0x7fff_ffff, YES];
/// Stand-ins for the point a shape is evaluated at.
pub const P: u16 = 60000;

impl Op {
    pub fn args(self) -> [Option<Id>; 3] {
        match self {
            Var(_) | C(_) | Hit(..) => [None; 3],
            Abs(a) | Sqrt(a) | Round(a) | Floor(a) | Not(a) | Read(_, a) | Known(_, a) => [Some(a), None, None],
            Add(a, b) | Sub(a, b) | Mul(a, b) | Div(a, b) | Min(a, b) | Max(a, b) | Lt(a, b) | And(a, b) | Or(a, b) => [Some(a), Some(b), None],
            Sel(a, b, c) => [Some(a), Some(b), Some(c)],
        }
    }
    pub fn map(self, mut f: impl FnMut(Id) -> Id) -> Op {
        match self {
            Var(_) | C(_) | Hit(..) => self,
            Abs(a) => Abs(f(a)), Sqrt(a) => Sqrt(f(a)), Round(a) => Round(f(a)), Floor(a) => Floor(f(a)), Not(a) => Not(f(a)), Read(k, a) => Read(k, f(a)), Known(k, a) => Known(k, f(a)),
            Add(a, b) => { let a = f(a); Add(a, f(b)) } Sub(a, b) => { let a = f(a); Sub(a, f(b)) } Mul(a, b) => { let a = f(a); Mul(a, f(b)) } Div(a, b) => { let a = f(a); Div(a, f(b)) }
            Min(a, b) => { let a = f(a); Min(a, f(b)) } Max(a, b) => { let a = f(a); Max(a, f(b)) } Lt(a, b) => { let a = f(a); Lt(a, f(b)) } And(a, b) => { let a = f(a); And(a, f(b)) } Or(a, b) => { let a = f(a); Or(a, f(b)) }
            Sel(a, b, c) => { let a = f(a); let b = f(b); Sel(a, b, f(c)) }
        }
    }
}
fn bit(b: bool) -> u32 { if b { YES } else { 0 } }
fn fold(o: Op, a: u32, b: u32) -> Option<u32> {
    let (x, y) = (f32::from_bits(a), f32::from_bits(b));
    Some(match o {
        And(..) => a & b, Or(..) => a | b, Not(_) => !a, Lt(..) => bit(x < y),
        Add(..) => (x + y).to_bits(), Sub(..) => (x - y).to_bits(), Mul(..) => (x * y).to_bits(), Div(..) => (x / y).to_bits(), Min(..) => x.min(y).to_bits(), Max(..) => x.max(y).to_bits(),
        Abs(_) => x.abs().to_bits(), Sqrt(_) => x.max(0.0).sqrt().to_bits(), Round(_) => x.round_ties_even().to_bits(), Floor(_) => x.floor().to_bits(), Known(..) => a, _ => return None,
    })
}
impl G {
    pub fn bits(&self, i: Id) -> Option<u32> { if let C(b) = self.ops[i as usize] { Some(b) } else { None } }
    pub fn val(&self, i: Id) -> Option<f32> { self.bits(i).map(f32::from_bits) }
    pub fn c(&mut self, v: f32) -> Id { self.raw(C(v.to_bits())) }
    pub fn yes(&mut self, b: bool) -> Id { self.raw(C(bit(b))) }
    pub fn raw(&mut self, o: Op) -> Id { if let Some(&i) = self.seen.get(&o) { return i } let i = self.ops.len() as Id; self.ops.push(o); self.seen.insert(o, i); i }
    /// Add an operation, simplifying as we go. Equal formulas share one node.
    pub fn op(&mut self, o: Op) -> Id {
        let a = o.args(); let v = a.map(|x| x.and_then(|x| self.bits(x)));
        if v[0].is_some() && a[2].is_none() && (a[1].is_none() || v[1].is_some()) { if let Some(r) = fold(o, v[0].unwrap(), v[1].unwrap_or(0)) { let r = if r == 0x8000_0000 { 0 } else { r }; return self.raw(C(r)) } }
        const ONE: u32 = 0x3f80_0000;
        match (o, v) {
            (Add(_, b), [Some(0), ..]) => return b, (Add(a, _) | Sub(a, _), [_, Some(0), _]) => return a, (Sub(a, b), _) if a == b => return self.c(0.0),
            (Mul(_, b), [Some(ONE), ..]) => return b, (Mul(a, _) | Div(a, _), [_, Some(ONE), _]) => return a,
            (Mul(..), [Some(0), ..] | [_, Some(0), _]) => return self.c(0.0), (Div(..), [Some(0), ..]) => return self.c(0.0),
            (Min(a, b) | Max(a, b) | And(a, b) | Or(a, b), _) if a == b => return a,
            (And(_, b), [Some(YES), ..]) | (Or(_, b), [Some(0), ..]) => return b, (And(a, _), [_, Some(YES), _]) | (Or(a, _), [_, Some(0), _]) => return a,
            (And(..), [Some(0), ..] | [_, Some(0), _]) => return self.yes(false), (Or(..), [Some(YES), ..] | [_, Some(YES), _]) => return self.yes(true),
            (Not(a), _) => if let Not(b) = self.ops[a as usize] { return b },
            (Sel(_, b, _), [Some(YES), ..]) => return b, (Sel(_, _, c), [Some(0), ..]) => return c, (Sel(_, b, c), _) if b == c => return b,
            (Sel(m, b, c), _) => match self.ops[m as usize] { Lt(x, y) if (x, y) == (b, c) => return self.op(Min(b, c)), Lt(x, y) if (y, x) == (b, c) => return self.op(Max(b, c)), Not(m) => return self.op(Sel(m, c, b)), _ => {} },
            (Div(a, _), [_, Some(c), _]) => { let k = self.c(1.0 / f32::from_bits(c)); return self.op(Mul(a, k)) }
            // constants to the right, so they can be read straight from memory
            (Add(a, b), [Some(_), None, _]) => return self.op(Add(b, a)), (Mul(a, b), [Some(_), None, _]) => return self.op(Mul(b, a)),
            (Min(a, b), [Some(_), None, _]) => return self.op(Min(b, a)), (Max(a, b), [Some(_), None, _]) => return self.op(Max(b, a)),
            (Mul(a, _), [_, Some(c), _]) => if let Mul(x, k) = self.ops[a as usize] { if let Some(k) = self.val(k) { let k = self.c(k * f32::from_bits(c)); return self.op(Mul(x, k)) } },
            _ => {}
        }
        self.raw(o)
    }
    pub fn add(&mut self, a: Id, b: Id) -> Id { self.op(Add(a, b)) }
    pub fn sub(&mut self, a: Id, b: Id) -> Id { self.op(Sub(a, b)) }
    pub fn mul(&mut self, a: Id, b: Id) -> Id { self.op(Mul(a, b)) }
    /// Nodes `roots` need, in order. `facts` also keeps the inputs that facts talk about.
    pub fn order(&self, roots: &[Id], facts: bool) -> Vec<Id> {
        let mut need = vec![false; self.ops.len()]; for &r in roots { need[r as usize] = true }
        for i in (0..self.ops.len()).rev() { if need[i] { for a in self.ops[i].args().into_iter().flatten() { need[a as usize] = true } if let (true, Known(k, _)) = (facts, self.ops[i]) { for &a in &self.facts[k as usize].inputs { need[a as usize] = true } } } }
        (0..self.ops.len() as Id).filter(|&i| need[i as usize]).collect()
    }
    /// Nodes `roots` need, each after its inputs, in an order that depends only on the formulas.
    pub fn deep(&self, roots: &[Id], facts: bool) -> Vec<Id> {
        let mut ord = vec![]; let mut state = vec![0u8; self.ops.len()]; let mut st = vec![];
        for &r in roots { st.push(r); while let Some(&i) = st.last() { let s = &mut state[i as usize]; if *s == 2 { st.pop(); continue } if *s == 1 { *s = 2; ord.push(i); st.pop(); continue } *s = 1; let o = self.ops[i as usize]; if let (true, Known(k, _)) = (facts, o) { for &a in &self.facts[k as usize].inputs { if state[a as usize] == 0 { st.push(a) } } } for a in o.args().into_iter().flatten().rev() { if state[a as usize] == 0 { st.push(a) } } } }
        ord
    }
    /// A name for some formulas that is the same in every run. With `loose`, plain numbers are left out of the name and
    /// listed there instead, so formulas that differ only in their numbers share it.
    pub fn name(&self, ord: &[Id], roots: &[(Id, usize)], kind: u64, mut loose: Option<&mut Vec<u32>>) -> u128 {
        let mut h = crate::store::Hash::new(kind); let mut at = vec![0u32; self.ops.len()]; let mut seen: HashMap<u32, u64> = HashMap::default();
        for (n, &i) in ord.iter().enumerate() { at[i as usize] = n as u32; let o = self.ops[i as usize];
            let tag = match o { Var(v) => 1 << 8 | v as u64, C(b) => match &mut loose { Some(l) if !SPECIAL.contains(&b) => 2 << 32 | *seen.entry(b).or_insert_with(|| { l.push(b); l.len() as u64 - 1 }), _ => 3 << 32 | b as u64 }, Hit(a, b) => 4 << 32 | (a as u64) << 8 | b as u64, Add(..) => 5, Sub(..) => 6, Mul(..) => 7, Div(..) => 8, Min(..) => 9, Max(..) => 10, Lt(..) => 11, And(..) => 12, Or(..) => 13, Abs(_) => 14, Sqrt(_) => 15, Round(_) => 16, Floor(_) => 17, Not(_) => 18, Sel(..) => 19, Read(c, _) => 20 << 32 | c as u64,
                Known(k, _) => { let f = &self.facts[k as usize]; for v in [f.low, f.high, f.steep, f.bend] { h.add(v.to_bits() as u64) } h.add(f.average as u64); for &q in &f.inputs { h.add(at[q as usize] as u64) } 21 } };
            h.add(tag); let a = o.args(); if let [Some(x), y, z] = a { h.add((at[x as usize] as u64) << 32 | y.map_or(u32::MAX, |y| at[y as usize]) as u64); if let Some(z) = z { h.add(at[z as usize] as u64) } } }
        for &(r, o) in roots { h.add((at[r as usize] as u64) << 32 | o as u64) } h.get()
    }
    /// A name for formulas with everything known about them.
    pub fn full_name(&self, roots: &[Id], kind: u64) -> u128 { let ord = self.deep(roots, true); let r: Vec<(Id, usize)> = roots.iter().enumerate().map(|(k, &r)| (r, k)).collect(); self.name(&ord, &r, kind, None) }
    /// Copy formulas from `from`, replacing nodes where `f` says so. `keep` carries facts across.
    pub fn copy(&mut self, from: &G, roots: &[Id], keep: bool, mut f: impl FnMut(&mut G, Id) -> Option<Id>) -> Vec<Id> {
        let mut m = vec![0; from.ops.len()];
        for i in from.order(roots, keep) { m[i as usize] = match f(self, i) { Some(x) => x, None => match from.ops[i as usize] {
            Known(k, a) if keep => { let mut t = from.facts[k as usize].clone(); for x in &mut t.inputs { *x = m[*x as usize] } let a = m[a as usize]; self.know(t, a) } Known(_, a) => m[a as usize],
            q @ (Var(_) | C(_) | Hit(..)) => self.raw(q), q => self.op(q.map(|a| m[a as usize])) } } }
        roots.iter().map(|&r| m[r as usize]).collect()
    }
    pub fn know(&mut self, t: Fact, body: Id) -> Id { let k = self.facts.iter().position(|x| *x == t).unwrap_or_else(|| { self.facts.push(t); self.facts.len() - 1 }); self.op(Known(k as u16, body)) }
    /// The same formulas with P replaced by `at`.
    pub fn at(&mut self, roots: &[Id], at: [Id; 3]) -> Vec<Id> {
        let mut m = vec![0; self.ops.len()];
        for i in self.order(roots, true) { let q = self.ops[i as usize]; m[i as usize] = match q { Var(k) if k >= P => at[(k - P) as usize], Var(_) | C(_) | Hit(..) => i,
            Known(k, a) => { let mut t = self.facts[k as usize].clone(); for x in &mut t.inputs { *x = m[*x as usize] } let a = m[a as usize]; self.know(t, a) }
            q => { let n = q.map(|a| m[a as usize]); if n == q { i } else { self.op(n) } } } }
        roots.iter().map(|&r| m[r as usize]).collect()
    }
    /// Slopes of `root` along P's three axes, by the rules of calculus.
    pub fn slopes(&mut self, root: Id) -> [Id; 3] {
        let ord = self.order(&[root], false); let z = self.c(0.0); let one = self.c(1.0);
        let mut d = vec![[z; 3]; self.ops.len()];
        for i in ord { let o = self.ops[i as usize]; let mut r = [z; 3];
            for k in 0..3 { let x = |a: Id| d[a as usize][k]; r[k] = match o {
                Var(v) => if v == P + k as u16 { one } else { z }, C(_) | Hit(..) | Round(_) | Floor(_) | Lt(..) | And(..) | Or(..) | Not(_) | Read(..) => z, Known(_, a) => x(a),
                Add(a, b) => { let (p, q) = (x(a), x(b)); self.add(p, q) } Sub(a, b) => { let (p, q) = (x(a), x(b)); self.sub(p, q) }
                Mul(a, b) => { let (p, q) = (x(a), x(b)); let (p, q) = (self.mul(p, b), self.mul(q, a)); self.add(p, q) }
                Div(a, b) => { let (p, q) = (x(a), x(b)); let q = self.mul(i, q); let n = self.sub(p, q); self.op(Div(n, b)) }
                Min(a, b) => { let (p, q) = (x(a), x(b)); let m = self.op(Lt(a, b)); self.op(Sel(m, p, q)) } Max(a, b) => { let (p, q) = (x(a), x(b)); let m = self.op(Lt(a, b)); self.op(Sel(m, q, p)) }
                Abs(a) => { let p = x(a); let n = self.sub(z, p); let m = self.op(Lt(a, z)); self.op(Sel(m, n, p)) }
                Sqrt(_) if x(o.args()[0].unwrap()) == z => z,
                Sqrt(a) => { let p = x(a); let e = self.c(1e-6); let e = self.op(Max(i, e)); let h = self.c(0.5); let p = self.mul(p, h); self.op(Div(p, e)) }
                Sel(m, a, b) => { let (p, q) = (x(a), x(b)); self.op(Sel(m, p, q)) }
            } }
            d[i as usize] = r }
        d[root as usize]
    }
    /// Parts of a union: the operands of nested mins at the top of the formula. Looks through
    /// `if far from o then o else max(o, union)`, giving each part its own copy of that test.
    /// Each part comes with its core, the formula before any such test.
    pub fn parts(&mut self, r: Id) -> Vec<(Id, Id)> {
        let mut out: Vec<(Id, Id)> = vec![];
        match self.ops[r as usize] {
            Min(a, b) => for i in [a, b] { for p in self.parts(i) { if !out.contains(&p) { out.push(p) } } },
            Sel(..) => if let Some((c, o, m)) = self.gate(r) { let inner = self.parts(m); if inner.len() == 1 { out.push((r, r)) } else { for (q, core) in inner { let x = self.op(Max(o, q)); out.push((self.op(Sel(c, o, x)), core)) } } } else { out.push((r, r)) },
            _ => out.push((r, r)),
        }
        out
    }
    /// The parts of a union, at most `most` of them if that can be done. Each is one formula and all the parts in it.
    /// Calling one function many times gives formulas that differ only in their numbers: when there are too many
    /// parts, neighbours like that are handled together.
    pub fn groups(&mut self, r: Id, most: usize) -> Vec<(Id, Vec<(Id, Id)>)> {
        let all = self.parts(r); if all.len() <= most { return all.into_iter().map(|p| (p.0, vec![p])).collect() }
        let mut kinds: Vec<Vec<(Id, Id)>> = vec![]; let mut found: HashMap<(u128, Option<(Id, Id)>), usize> = HashMap::default();
        for p in all { let gate = self.gate(p.0).map(|g| (g.0, g.1)); let body = if gate.is_some() { p.1 } else { p.0 }; let name = self.name(&self.deep(&[body], true), &[(body, 0)], 12, Some(&mut vec![])); let k = *found.entry((name, gate)).or_insert_with(|| { kinds.push(vec![]); kinds.len() - 1 }); kinds[k].push(p) }
        let mut size = 1; while size < 1 << 20 && kinds.iter().map(|k| k.len().div_ceil(size)).sum::<usize>() > most { size *= 2 }
        kinds.iter().flat_map(|k| k.chunks(size)).map(|m| { let gate = self.gate(m[0].0); let pick = |p: &(Id, Id)| if gate.is_some() { p.1 } else { p.0 }; if m.len() == 1 { return (m[0].0, m.to_vec()) }
            let mut b = pick(&m[0]); for p in &m[1..] { b = self.op(Min(b, pick(p))) } if let Some((c, o, _)) = gate { let x = self.op(Max(o, b)); b = self.op(Sel(c, o, x)) } (b, m.to_vec()) }).collect()
    }
    /// `if c then o else max(o, m)`
    pub fn gate(&self, i: Id) -> Option<(Id, Id, Id)> { if let Sel(c, o, x) = self.ops[i as usize] { if let Max(p, m) = self.ops[x as usize] { if p == o { return Some((c, o, m)) } } } None }
}
