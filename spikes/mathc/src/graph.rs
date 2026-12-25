//! Scenes as plain arithmetic. No shapes: a box is just the formula someone wrote.
use std::collections::HashMap;
pub type Id = u32;
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Op { Var(u8), C(u32), Add(Id, Id), Sub(Id, Id), Mul(Id, Id), Div(Id, Id), Min(Id, Id), Max(Id, Id), Abs(Id), Sqrt(Id), Round(Id), Sin(Id) }
use Op::*;
#[derive(Default, Clone)]
pub struct G { pub plain: bool, pub ops: Vec<Op>, pub seen: HashMap<Op, Id> }
pub type V3 = [Id; 3];

impl Op {
    pub fn args(self) -> [Option<Id>; 2] { match self { Var(_) | C(_) => [None; 2], Abs(a) | Sqrt(a) | Round(a) | Sin(a) => [Some(a), None], Add(a, b) | Sub(a, b) | Mul(a, b) | Div(a, b) | Min(a, b) | Max(a, b) => [Some(a), Some(b)] } }
    pub fn map(self, f: impl Fn(Id) -> Id) -> Op { match self { Var(_) | C(_) => self, Abs(a) => Abs(f(a)), Sqrt(a) => Sqrt(f(a)), Round(a) => Round(f(a)), Sin(a) => Sin(f(a)), Add(a, b) => Add(f(a), f(b)), Sub(a, b) => Sub(f(a), f(b)), Mul(a, b) => Mul(f(a), f(b)), Div(a, b) => Div(f(a), f(b)), Min(a, b) => Min(f(a), f(b)), Max(a, b) => Max(f(a), f(b)) } }
}
impl G {
    pub fn val(&self, i: Id) -> Option<f32> { if let C(b) = self.ops[i as usize] { Some(f32::from_bits(b)) } else { None } }
    pub fn c(&mut self, v: f32) -> Id { self.raw(C((v + 0.0).to_bits())) }
    fn raw(&mut self, o: Op) -> Id { if let Some(&i) = self.seen.get(&o) { return i } let i = self.ops.len() as Id; self.ops.push(o); self.seen.insert(o, i); i }
    /// Add an operation, folding constants and dropping no-ops. Equal formulas share one node.
    pub fn op(&mut self, o: Op) -> Id {
        let a = o.args(); let v = a.map(|x| x.and_then(|x| self.val(x)));
        if a[0].is_some() && v[0].is_some() && (a[1].is_none() || v[1].is_some()) { let r = apply(o, v[0].unwrap(), v[1].unwrap_or(0.0)); return self.c(r) }
        match (o, v) {
            (Add(_, b), [Some(0.0), _]) => return b, (Add(a, _) | Sub(a, _), [_, Some(0.0)]) => return a,
            (Mul(_, b), [Some(1.0), _]) => return b, (Mul(a, _) | Div(a, _), [_, Some(1.0)]) => return a,
            (Mul(..), [Some(0.0), _] | [_, Some(0.0)]) => return self.c(0.0),
            (Div(a, _), [_, Some(c)]) => { let k = self.c(1.0 / c); return self.op(Mul(a, k)) }
            // constants to the right, so they can be read straight from memory
            (Add(a, b), [Some(_), None]) => return self.raw(Add(b, a)), (Mul(a, b), [Some(_), None]) => return self.raw(Mul(b, a)),
            (Min(a, b), [Some(_), None]) => return self.raw(Min(b, a)), (Max(a, b), [Some(_), None]) => return self.raw(Max(b, a)),
            _ => {}
        }
        self.raw(o)
    }
    pub fn var(&mut self, i: u8) -> Id { self.raw(Var(i)) }
    pub fn p(&mut self) -> V3 { [self.var(0), self.var(1), self.var(2)] }
    pub fn add(&mut self, a: Id, b: Id) -> Id { self.op(Add(a, b)) }
    pub fn sub(&mut self, a: Id, b: Id) -> Id { self.op(Sub(a, b)) }
    pub fn mul(&mut self, a: Id, b: Id) -> Id { self.op(Mul(a, b)) }
    pub fn min(&mut self, a: Id, b: Id) -> Id { self.op(Min(a, b)) }
    pub fn max(&mut self, a: Id, b: Id) -> Id { self.op(Max(a, b)) }
    pub fn abs(&mut self, a: Id) -> Id { self.op(Abs(a)) }
    pub fn k(&mut self, a: Id, v: f32) -> Id { let c = self.c(v); self.mul(a, c) }
    pub fn off(&mut self, a: Id, v: f32) -> Id { let c = self.c(v); self.add(a, c) }
    // ---- everything below is what a library written in the language would hold ----
    pub fn len(&mut self, v: &[Id]) -> Id { let mut s = self.mul(v[0], v[0]); for &x in &v[1..] { let q = self.mul(x, x); s = self.add(s, q) } self.op(Sqrt(s)) }
    pub fn shift(&mut self, p: V3, t: [f32; 3]) -> V3 { std::array::from_fn(|k| self.off(p[k], -t[k])) }
    pub fn turn(&mut self, p: V3, m: &[f32; 9]) -> V3 { std::array::from_fn(|k| { let (a, b, c) = (self.k(p[0], m[k * 3]), self.k(p[1], m[k * 3 + 1]), self.k(p[2], m[k * 3 + 2])); let s = self.add(a, b); self.add(s, c) }) }
    pub fn boxy(&mut self, p: V3, h: [f32; 3], r: f32) -> Id {
        let z = self.c(0.0);
        let q: V3 = std::array::from_fn(|k| { let a = self.abs(p[k]); self.off(a, -h[k]) });
        let o: V3 = q.map(|v| self.max(v, z));
        let (l, m) = (self.len(&o), self.max(q[1], q[2])); let m = self.max(q[0], m); let i = self.min(m, z);
        let s = self.add(l, i); self.off(s, -r)
    }
    pub fn sphere(&mut self, p: V3, r: f32) -> Id { let l = self.len(&p); self.off(l, -r) }
    pub fn cyl(&mut self, p: V3, r: f32, h: f32, e: f32) -> Id {
        let z = self.c(0.0); let l = self.len(&[p[0], p[2]]); let dx = self.off(l, -r); let a = self.abs(p[1]); let dy = self.off(a, -h);
        let (mx, my, m) = (self.max(dx, z), self.max(dy, z), self.max(dx, dy)); let i = self.min(m, z); let l = self.len(&[mx, my]); let s = self.add(i, l); self.off(s, -e)
    }
    pub fn smin(&mut self, a: Id, b: Id, k: f32) -> Id { let z = self.c(0.0); let d = self.sub(a, b); let d = self.abs(d); let kk = self.c(k); let h = self.sub(kk, d); let h = self.max(h, z); let hh = self.mul(h, h); let q = self.k(hh, 0.25 / k); let m = self.min(a, b); self.sub(m, q) }
    /// A function carrying facts: its body is plain arithmetic, but analysis may use what is known about it.
    pub fn sin(&mut self, x: Id) -> Id { if self.plain { self.sin_body(x) } else { self.op(Sin(x)) } }
    /// Sine from arithmetic alone, to about one part in a thousand.
    fn sin_body(&mut self, x: Id) -> Id { let t = self.k(x, 0.159_154_94); let r = self.op(Round(t)); let f = self.sub(t, r); let a = self.abs(f); let a = self.k(a, -16.0); let a = self.off(a, 8.0); let y = self.mul(f, a); let ay = self.abs(y); let yy = self.mul(y, ay); let d = self.sub(yy, y); let d = self.k(d, 0.225); self.add(d, y) }
    pub fn cos(&mut self, x: Id) -> Id { let x = self.off(x, std::f32::consts::FRAC_PI_2); self.sin(x) }
    pub fn repeat(&mut self, x: Id, every: f32) -> Id { let t = self.k(x, 1.0 / every); let r = self.op(Round(t)); let r = self.k(r, every); self.sub(x, r) }

    /// Replace every fact-carrying function by its body, ready for code generation.
    pub fn expand(&self, roots: &[Id]) -> (G, Vec<Id>) {
        let (mut o, mut m) = (G::default(), vec![0; self.ops.len()]);
        for i in self.order(roots) { let q = self.ops[i as usize]; m[i as usize] = match q { Var(k) => o.var(k), C(b) => o.c(f32::from_bits(b)), Sin(a) => o.sin_body(m[a as usize]), q => o.op(q.map(|a| m[a as usize])) } }
        let r = roots.iter().map(|&r| m[r as usize]).collect(); (o, r)
    }
    /// Nodes `root` needs, in order.
    pub fn order(&self, roots: &[Id]) -> Vec<Id> {
        let mut need = vec![false; self.ops.len()];
        for &r in roots { need[r as usize] = true }
        for i in (0..self.ops.len()).rev() { if need[i] { for a in self.ops[i].args().into_iter().flatten() { need[a as usize] = true } } }
        (0..self.ops.len() as Id).filter(|&i| need[i as usize]).collect()
    }
    /// Terms of a union: the operands of nested mins at the top of the formula.
    pub fn union_terms(&self, r: Id) -> Vec<Id> { let (mut st, mut out) = (vec![r], vec![]); while let Some(i) = st.pop() { if let Min(a, b) = self.ops[i as usize] { st.push(b); st.push(a) } else { out.push(i) } } out }
}
pub fn apply(o: Op, a: f32, b: f32) -> f32 { match o { Add(..) => a + b, Sub(..) => a - b, Mul(..) => a * b, Div(..) => a / b, Min(..) => a.min(b), Max(..) => a.max(b), Abs(_) => a.abs(), Sqrt(_) => a.max(0.0).sqrt(), Round(_) => a.round_ties_even(), Sin(_) => a.sin(), _ => a } }
