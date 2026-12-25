//! The language: numbers, vectors, records and functions. Running a scene program doesn't draw
//! anything. It produces the arithmetic that will.
use std::sync::Arc as Rc_;
use crate::store::HashMap;
use crate::graph::{Op::*, *};
use std::{collections::BTreeMap, rc::Rc};
#[derive(Clone, Debug, PartialEq)]
enum T { Num(f32), Id(String), Text(String), Sym(&'static str) }
#[derive(Clone, Debug)]
struct Tok { t: T, line: usize, first: bool, top: bool }
#[derive(Debug)]
pub enum E { Num(f32), Var(String, usize), Lam(Rc<Vec<(String, Option<E>)>>, Rc<E>), Call(Box<E>, Vec<(Option<String>, E)>, usize), Field(Box<E>, String, usize), List(Vec<E>), Rec(Vec<(Option<String>, E)>), If(Box<E>, Box<E>, Box<E>), Let(String, Box<E>, Box<E>), Bin(&'static str, Box<E>, Box<E>, usize), Un(&'static str, Box<E>, usize) }
#[derive(Clone)]
pub enum V { N(Id), F(Rc<Clos>), B(&'static str), L(Rc<Vec<V>>), R(Rc<BTreeMap<String, V>>), Pick(Id, Rc<V>, Rc<V>), Fact(Rc<V>, Rc<BTreeMap<String, V>>), Pic(usize) }
pub struct Clos { p: Rc<Vec<(String, Option<E>)>>, body: Rc<E>, env: Env }
type Env = Option<Rc<Frame>>;
pub struct Frame { name: String, v: V, up: Env }
type R<X> = Result<X, String>;

const SYMS: [&str; 27] = [";", "|>", "=>", "...", "<=", ">=", "(", ")", "[", "]", "{", "}", ",", ":", "+", "-", "*", "/", "^", "<", ">", "=", ".", "if", "then", "else", "let"];
fn lex(s: &str) -> R<Vec<Tok>> {
    let mut out = vec![];
    for (ln, l) in s.lines().enumerate() { let b = l.as_bytes(); let mut i = 0; let mut first = true;
        while i < b.len() { if b[i] == b'#' { break } if b[i].is_ascii_whitespace() { i += 1; continue }
            let st = i; let t = if b[i].is_ascii_digit() { while i < b.len() && (b[i].is_ascii_digit() || (b[i] == b'.' && b.get(i + 1).map_or(false, |c| c.is_ascii_digit()))) { i += 1 } T::Num(l[st..i].parse().unwrap()) }
                else if b[i].is_ascii_alphabetic() { while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1 } let w = &l[st..i]; match SYMS.iter().find(|s| **s == w) { Some(s) => T::Sym(s), None => T::Id(w.into()) } }
                else if b[i] == b'"' { let n = l[st + 1..].find('"').ok_or(format!("line {}: this text has no closing quote", ln + 1))?; i = st + n + 2; T::Text(l[st + 1..st + 1 + n].into()) }
                else { let y = SYMS.iter().find(|y| l[i..].starts_with(**y)).ok_or(format!("line {}: unexpected `{}`", ln + 1, &l[i..]))?; i += y.len(); T::Sym(y) };
            let top = st == 0 && !matches!(t, T::Sym(")" | "]" | "}")); out.push(Tok { t, line: ln + 1, first, top }); first = false } }
    Ok(out)
}
struct Pr { t: Vec<Tok>, i: usize }
impl Pr {
    fn is(&self, s: &str) -> bool { self.t.get(self.i).map_or(false, |k| !k.top && matches!(k.t, T::Sym(x) if x == s)) }
    fn eat(&mut self, s: &str) -> bool { let r = self.is(s); if r { self.i += 1 } r }
    fn line(&self) -> usize { self.t.get(self.i).or(self.t.last()).map_or(0, |k| k.line) }
    fn want(&mut self, s: &str) -> R<()> { if self.eat(s) { Ok(()) } else { Err(format!("line {}: expected `{s}`", self.line())) } }
    fn id(&mut self) -> R<String> { if let Some(Tok { t: T::Id(s), .. }) = self.t.get(self.i) { self.i += 1; Ok(s.clone()) } else { Err(format!("line {}: expected a name", self.line())) } }
    fn named(&self) -> bool { matches!(self.t.get(self.i).map(|k| &k.t), Some(T::Id(_))) && matches!(self.t.get(self.i + 1).map(|k| &k.t), Some(T::Sym(":"))) }
    fn lam_ahead(&self) -> bool { let sym = |i: usize, s: &str| matches!(self.t.get(i).map(|k| &k.t), Some(T::Sym(x)) if *x == s);
        if matches!(self.t.get(self.i).map(|k| &k.t), Some(T::Id(_))) { return sym(self.i + 1, "=>") } if !self.is("(") { return false }
        let (mut d, mut i) = (0, self.i); while i < self.t.len() { if sym(i, "(") { d += 1 } if sym(i, ")") { d -= 1; if d == 0 { return sym(i + 1, "=>") } } i += 1 } false }
    fn expr(&mut self) -> R<E> {
        if self.eat("let") { let n = self.id()?; self.want("=")?; let v = self.expr()?; self.eat(";"); return Ok(E::Let(n, Box::new(v), Box::new(self.expr()?))) }
        if self.eat("if") { let c = self.expr()?; self.want("then")?; let a = self.expr()?; self.want("else")?; return Ok(E::If(Box::new(c), Box::new(a), Box::new(self.expr()?))) }
        if self.lam_ahead() { let mut ps = vec![]; if self.eat("(") { while !self.eat(")") { let n = self.id()?; let d = if self.eat("=") { Some(self.expr()?) } else { None }; ps.push((n, d)); if !self.is(")") { self.want(",")? } } } else { ps.push((self.id()?, None)) } self.want("=>")?; return Ok(E::Lam(Rc::new(ps), Rc::new(self.expr()?))) }
        self.bin(0)
    }
    fn bin(&mut self, lv: usize) -> R<E> {
        const L: [&[&str]; 6] = [&["|>"], &["or"], &["and"], &["<", ">", "<=", ">="], &["+", "-"], &["*", "/"]];
        if lv == L.len() { return self.un() } let mut a = self.bin(lv + 1)?;
        'o: loop { let ln = self.line(); for op in L[lv] { let word = matches!(self.t.get(self.i), Some(Tok { t: T::Id(w), top: false, .. }) if w == op); if word { self.i += 1 } if word || self.eat(op) { let b = self.bin(lv + 1)?; a = if *op == "|>" { E::Call(Box::new(b), vec![(None, a)], ln) } else { E::Bin(op, Box::new(a), Box::new(b), ln) }; continue 'o } } return Ok(a) }
    }
    fn un(&mut self) -> R<E> { let ln = self.line(); if self.eat("-") { return Ok(E::Un("-", Box::new(self.un()?), ln)) } if matches!(self.t.get(self.i), Some(Tok { t: T::Id(w), .. }) if w == "not") { self.i += 1; return Ok(E::Un("not", Box::new(self.un()?), ln)) }
        let a = self.post()?; if self.eat("^") { return Ok(E::Bin("^", Box::new(a), Box::new(self.un()?), ln)) } Ok(a) }
    fn post(&mut self) -> R<E> { let mut a = self.atom()?; loop { let ln = self.line(); let new = self.t.get(self.i).map_or(true, |k| k.first);
        if !new && self.eat("(") { let mut v = vec![]; while !self.eat(")") { let n = if self.named() { let n = self.id()?; self.want(":")?; Some(n) } else { None }; v.push((n, self.expr()?)); if !self.is(")") { self.want(",")? } } a = E::Call(Box::new(a), v, ln) }
        else if self.eat(".") { a = E::Field(Box::new(a), self.id()?, ln) } else { return Ok(a) } } }
    fn atom(&mut self) -> R<E> { let ln = self.line();
        if self.eat("(") { let e = self.expr()?; self.want(")")?; return Ok(e) }
        if self.eat("[") { let mut v = vec![]; while !self.eat("]") { v.push(if self.eat("...") { E::Un("...", Box::new(self.expr()?), ln) } else { self.expr()? }); if !self.is("]") { self.want(",")? } } return Ok(E::List(v)) }
        if self.eat("{") { let mut v = vec![]; while !self.eat("}") { if self.eat("...") { v.push((None, self.expr()?)) } else { let n = self.id()?; let e = if self.eat(":") { self.expr()? } else { E::Var(n.clone(), ln) }; v.push((Some(n), e)) } if !self.is("}") { self.want(",")? } } return Ok(E::Rec(v)) }
        match self.t.get(self.i).map(|k| (k.t.clone(), k.top)) { Some((T::Num(x), _)) => { self.i += 1; Ok(E::Num(x)) } Some((T::Text(s), _)) => { self.i += 1; Ok(E::List(s.chars().map(|c| E::Num(c as u32 as f32)).collect())) } Some((T::Id(s), false)) => { self.i += 1; Ok(E::Var(s, ln)) } _ => Err(format!("line {ln}: expected a value")) } }
}
/// A scene's own name for a shape, met while working out a world: its distance in terms of P, whether it is painted, and what it is inside.
pub struct Named { pub name: String, pub up: Option<usize>, pub d: Id, pub painted: bool }
pub struct Trace { pub name: String, pub shape: usize, pub from: [Id; 3], pub dir: [Id; 3], pub far: Id, pub soft: Id, pub t: Id, pub stuff: Option<Rc_<crate::stuff::Stuff>>, pub many: Option<Rc_<crate::many::Body>> }
impl Trace {
    /// Everything that has to be known before this ray can be followed.
    pub fn needs(&self) -> Vec<Id> { if let Some(m) = &self.many { return m.inputs.clone() } self.from.iter().chain(&self.dir).chain([&self.far, &self.soft]).copied().chain(self.stuff.iter().flat_map(|s| s.also.iter().copied())).collect() }
    /// How many values come back, in a row from `t` on.
    pub fn gives(&self) -> Id { if let Some(m) = &self.many { m.roots.len() as Id } else if self.stuff.is_some() { 4 } else { 3 } }
    /// Does it look for a surface?
    pub fn seeks(&self) -> bool { self.stuff.is_none() && self.many.is_none() }
}
/// A shape some ray looks for, written in terms of P.
pub struct Shape { pub root: Id }
pub struct Stored { pub shrink: usize, pub smooth: usize, pub base: usize, pub roots: Vec<Id>, pub keys: Vec<(String, usize)> }
/// How many calls can be inside each other.
const DEEP: usize = 2000;
pub struct Lang { pub g: G, pub traces: Vec<Trace>, pub shapes: Vec<Shape>, pub pics: Vec<Stored>, pub size: (usize, usize), global: HashMap<String, Rc<E>>, memo: HashMap<String, V>, scene: Vec<String>, chans: usize, /** For each shape, what the scene calls the things in it. */ pub ask: bool, /** Names given with `let` in the scene, and what they stand for. */ pub values: Vec<(String, Vec<Id>)>, pub own_lets: Vec<String>, pub named: Vec<Vec<Named>>, known: HashMap<usize, String>, inside: Vec<usize>, noting: bool, lets: Vec<String>, deep: usize, inside_average: u16, /** How far from the middle things can be. */ pub world: f32 }
const PRIMS: [&str; 18] = ["average", "gather", "abs", "sqrt", "floor", "round", "min", "max", "sum", "count", "fold", "slope", "trace", "store", "known", "raw", "list", "print"];

impl Lang {
    pub fn new(size: (usize, usize), time: f32) -> Lang { let mut l = Lang { g: G::default(), traces: vec![], shapes: vec![], pics: vec![], size, global: HashMap::default(), memo: HashMap::default(), scene: vec![], chans: 0, ask: false, values: vec![], own_lets: vec![], named: vec![], known: HashMap::default(), inside: vec![], noting: false, lets: vec![], deep: 0, inside_average: 0, world: 200.0 }; for (n, v) in [("width", size.0 as f32), ("height", size.1 as f32), ("time", time)] { let c = l.g.c(v); l.memo.insert(n.into(), V::N(c)); } let y = l.g.yes(true); l.memo.insert("true".into(), V::N(y)); let y = l.g.yes(false); l.memo.insert("false".into(), V::N(y)); for p in PRIMS { l.memo.insert(p.into(), V::B(p)); } l }
    pub fn load(&mut self, file: &str, src: &str) -> R<()> { let tag = |e: String| format!("{file}, {e}"); let mut p = Pr { t: lex(src).map_err(tag)?, i: 0 }; if file == "lib.zs" { for k in &mut p.t { k.line += 1_000_000 } }
        let mut wrong = vec![]; while p.i < p.t.len() { let from = p.i; if let Err(e) = self.define(&mut p, file != "lib.zs") { wrong.push(tag(e)); p.i = p.i.max(from + 1); while p.i < p.t.len() && !p.t[p.i].top { p.i += 1 } } }
        if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n")) } }
    fn define(&mut self, p: &mut Pr, scene: bool) -> R<()> { let k = p.t[p.i].clone(); if !k.top { return Err(format!("line {}: a definition must start at the left edge", k.line)) } let n = p.id()?; p.want("=")?; let e = p.expr()?; if let Some(q) = p.t.get(p.i) { if !q.top { return Err(format!("line {}: didn't expect this here", q.line)) } }
        if self.memo.contains_key(&n) { return Err(format!("line {}: `{n}` already means something, pick another name", k.line)) } if scene { if self.scene.contains(&n) { return Err(format!("line {}: `{n}` is defined twice", k.line)) } self.scene.push(n.clone()) } self.global.insert(n, Rc::new(e)); Ok(()) }
    /// Names that mean nothing, in every definition of the scene, used or not.
    fn unknown(&self, e: &E, own: &mut Vec<String>, out: &mut Vec<String>) { let had = own.len(); match e {
        E::Num(_) => {} E::Var(n, ln) => if !own.contains(n) && !self.memo.contains_key(n) && !self.global.contains_key(n) { let m = format!("line {ln}: nothing is called `{n}`"); if !out.contains(&m) { out.push(m) } }
        E::Lam(p, b) => { for (n, d) in p.iter() { if let Some(d) = d { self.unknown(d, own, out) } own.push(n.clone()) } self.unknown(b, own, out) } E::Let(n, v, b) => { self.unknown(v, own, out); own.push(n.clone()); self.unknown(b, own, out) }
        E::Call(f, a, _) => { self.unknown(f, own, out); for x in a { self.unknown(&x.1, own, out) } } E::Field(a, ..) | E::Un(_, a, _) => self.unknown(a, own, out), E::List(v) => for x in v { self.unknown(x, own, out) }, E::Rec(v) => for x in v { self.unknown(&x.1, own, out) },
        E::If(a, b, c) => for x in [a, b, c] { self.unknown(x, own, out) }, E::Bin(_, a, b, _) => for x in [a, b] { self.unknown(x, own, out) } } own.truncate(had) }
    fn global(&mut self, n: &str, ln: usize) -> R<V> { if let Some(v) = self.memo.get(n) { return Ok(v.clone()) } let e = self.global.get(n).cloned().ok_or(format!("line {ln}: nothing is called `{n}`"))?; let v = self.ev(&e, &None)?; if self.ask && self.scene.iter().any(|s| s == n) { if let Some(k) = same(&v) { self.known.entry(k).or_insert(n.into()); } } self.memo.insert(n.into(), v.clone()); Ok(v) }
    fn num(&self, v: &V, ln: usize) -> R<Id> { if let V::N(i) = v { Ok(*i) } else { Err(format!("line {ln}: expected a number, got {}", kind(v))) } }
    fn vec3(&self, v: &V, ln: usize) -> R<[Id; 3]> { if let V::L(l) = v { if l.len() == 3 { return Ok([self.num(&l[0], ln)?, self.num(&l[1], ln)?, self.num(&l[2], ln)?]) } } Err(format!("line {ln}: expected three numbers, got {}", kind(v))) }
    fn list(v: Vec<Id>) -> V { V::L(Rc::new(v.into_iter().map(V::N).collect())) }
    /// Apply an operation number by number, stretching a single number across a vector.
    fn zip(&mut self, a: &V, b: &V, ln: usize, f: &mut dyn FnMut(&mut G, Id, Id) -> Id) -> R<V> { Ok(match (a, b) { (V::N(x), V::N(y)) => V::N(f(&mut self.g, *x, *y)),
        (V::L(x), V::L(y)) if x.len() == y.len() => V::L(Rc::new(x.iter().zip(y.iter()).map(|(p, q)| self.zip(p, q, ln, f)).collect::<R<_>>()?)), (V::L(x), V::N(_)) => V::L(Rc::new(x.iter().map(|p| self.zip(p, b, ln, f)).collect::<R<_>>()?)), (V::N(_), V::L(y)) => V::L(Rc::new(y.iter().map(|q| self.zip(a, q, ln, f)).collect::<R<_>>()?)),
        _ => return Err(format!("line {ln}: can't combine {} with {}", kind(a), kind(b))) }) }
    fn each(&mut self, a: &V, ln: usize, f: fn(Id) -> Op) -> R<V> { let b = V::N(0); self.zip(a, &b, ln, &mut |g, x, _| g.op(f(x))) }
    /// `if` on a condition that varies per pixel: works on numbers, vectors, records and functions.
    fn pick(&mut self, c: Id, a: &V, b: &V, ln: usize) -> R<V> { Ok(match (a, b) { (V::N(x), V::N(y)) => V::N(self.g.op(Sel(c, *x, *y))), (V::L(x), V::L(y)) if x.len() == y.len() => V::L(Rc::new(x.iter().zip(y.iter()).map(|(p, q)| self.pick(c, p, q, ln)).collect::<R<_>>()?)),
        (V::R(x), V::R(y)) => { let mut m = BTreeMap::new(); for (k, p) in x.iter() { let q = y.get(k).ok_or(format!("line {ln}: only one side of this choice has `{k}`"))?; m.insert(k.clone(), self.pick(c, p, q, ln)?); } if let Some(k) = y.keys().find(|k| !x.contains_key(*k)) { return Err(format!("line {ln}: only one side of this choice has `{k}`")) } V::R(Rc::new(m)) }
        (V::F(..) | V::B(..) | V::Pick(..) | V::Fact(..), V::F(..) | V::B(..) | V::Pick(..) | V::Fact(..)) => V::Pick(c, Rc::new(a.clone()), Rc::new(b.clone())), _ => return Err(format!("line {ln}: both sides must be the same kind of thing, got {} and {}", kind(a), kind(b))) }) }
    fn ev(&mut self, e: &E, env: &Env) -> R<V> { Ok(match e {
        E::Num(x) => V::N(self.g.c(*x)),
        E::Var(n, ln) => { let mut f = env; while let Some(r) = f { if r.name == *n { return Ok(r.v.clone()) } f = &r.up } return self.global(n, *ln) }
        E::Lam(p, b) => V::F(Rc::new(Clos { p: p.clone(), body: b.clone(), env: env.clone() })),
        E::Let(n, v, b) => { self.lets.push(n.clone()); let v = self.ev(v, env); self.lets.pop(); let v = v?; if self.ask && !self.noting && self.own_lets.contains(n) { let mut f = vec![]; Self::flat(&v, "", &mut f); let ids: Vec<Id> = f.iter().map(|x| x.1).collect(); if (1..=4).contains(&ids.len()) && !self.values.iter().any(|x| x.0 == *n && x.1 == ids) { self.values.push((n.clone(), ids)) } } let up = Some(Rc::new(Frame { name: n.clone(), v, up: env.clone() })); return self.ev(b, &up) }
        E::If(c, a, b) => { let c = self.ev(c, env)?; let c = self.num(&c, 0)?; match self.g.bits(c) { Some(0) => return self.ev(b, env), Some(_) => return self.ev(a, env), None => { let (a, b) = (self.ev(a, env)?, self.ev(b, env)?); return self.pick(c, &a, &b, 0) } } }
        E::List(v) => { let mut l = vec![]; for x in v { if let E::Un("...", x, ln) = x { match self.ev(x, env)? { V::L(m) => l.extend(m.iter().cloned()), x => return Err(format!("line {ln}: `...` in a list needs a list, got {}", kind(&x))) } } else { l.push(self.ev(x, env)?) } } V::L(Rc::new(l)) }
        E::Rec(v) => { let mut m = BTreeMap::new(); for (n, x) in v { let x = self.ev(x, env)?; match (n, x) { (Some(n), x) => { m.insert(n.clone(), x); } (None, V::R(r)) => for (k, x) in r.iter() { m.insert(k.clone(), x.clone()); }, (_, x) => return Err(format!("`...` needs a record, got {}", kind(&x))) } } V::R(Rc::new(m)) }
        E::Un(o, a, ln) => { let a = self.ev(a, env)?; if *o == "not" { self.each(&a, *ln, Not)? } else { let z = V::N(self.g.c(0.0)); self.zip(&z, &a, *ln, &mut |g, x, y| g.op(Sub(x, y)))? } }
        E::Bin("^", a, b, ln) => { let (a, b) = (self.ev(a, env)?, self.ev(b, env)?); let n = self.num(&b, *ln)?; let mut n = self.g.val(n).filter(|n| *n >= 1.0 && n.fract() == 0.0).ok_or(format!("line {ln}: powers must be whole numbers known in advance"))? as u32; let (mut r, mut q) = (None, a); loop { if n & 1 == 1 { r = Some(match r { None => q.clone(), Some(r) => self.zip(&r, &q, *ln, &mut |g, x, y| g.op(Mul(x, y)))? }) } n >>= 1; if n == 0 { break r.unwrap() } q = self.zip(&q, &q, *ln, &mut |g, x, y| g.op(Mul(x, y)))? } }
        E::Bin(o, a, b, ln) => { let (a, b) = (self.ev(a, env)?, self.ev(b, env)?); let o = *o; self.zip(&a, &b, *ln, &mut |g, x, y| match o { "+" => g.op(Add(x, y)), "-" => g.op(Sub(x, y)), "*" => g.op(Mul(x, y)), "/" => g.op(Div(x, y)), "<" => g.op(Lt(x, y)), ">" => g.op(Lt(y, x)), "and" => g.op(And(x, y)), "or" => g.op(Or(x, y)), "<=" => { let m = g.op(Lt(y, x)); g.op(Not(m)) } _ => { let m = g.op(Lt(x, y)); g.op(Not(m)) } })? }
        E::Field(a, n, ln) => { let a = self.ev(a, env)?; match &a { V::R(m) => m.get(n).cloned().ok_or(format!("line {ln}: this record has no `{n}`; it has {}", m.keys().cloned().collect::<Vec<_>>().join(", ")))?,
            V::L(l) => { let ix = |c: char| "xyzw".find(c).or("rgba".find(c)).and_then(|i| l.get(i).cloned()).ok_or(format!("line {ln}: no `{n}` in a list of {}", l.len())); if n.len() == 1 { ix(n.chars().next().unwrap())? } else { V::L(Rc::new(n.chars().map(ix).collect::<R<_>>()?)) } } _ => return Err(format!("line {ln}: `.{n}` needs a record or vector, got {}{}", kind(&a), if n == "d" { ". Only painted shapes have a `.d`: put plain shapes together with `any([a, b])`, and use `join` after `paint`" } else { "" })) } }
        E::Call(f, args, ln) => { let f = self.ev(f, env)?; let a = args.iter().map(|(n, x)| Ok((n.clone(), self.ev(x, env)?))).collect::<R<Vec<_>>>()?; return self.call(&f, a, *ln).map_err(|e| if *ln < 1_000_000 && e.starts_with("line 1000") && !e.contains("reached from") { format!("{e} (reached from line {ln})") } else { e }) }
    }) }
    fn flat(v: &V, pre: &str, out: &mut Vec<(String, Id)>) { match v { V::N(i) => out.push((pre.into(), *i)), V::L(l) => for (i, x) in l.iter().enumerate() { Self::flat(x, &format!("{pre}/{i}"), out) }, V::R(m) => for (k, x) in m.iter() { Self::flat(x, &format!("{pre}.{k}"), out) }, _ => {} } }
    fn point(&mut self) -> V { Self::list((0..3).map(|k| self.g.raw(Var(P + k))).collect()) }
    /// The distance formula of a shape, in terms of P.
    fn dist(&mut self, f: &V, ln: usize) -> R<Id> { let p = self.point(); let r = self.call(f, vec![(None, p)], ln)?; match &r { V::R(m) => { let d = m.get("d").ok_or(format!("line {ln}: a shape's record needs `d`, its distance"))?; self.num(d, ln) } r => self.num(r, ln) } }
    pub fn call(&mut self, f: &V, a: Vec<(Option<String>, V)>, ln: usize) -> R<V> {
        if self.noting && a.len() == 1 && matches!(&a[0].1, V::L(l) if l.len() == 3) { if let Some(n) = same(f).and_then(|k| self.known.get(&k)).cloned() {
            let at = self.named.len() - 1; let up = self.inside.last().copied(); let me = self.named[at].len(); self.named[at].push(Named { name: n, up, d: 0, painted: false }); self.inside.push(me); let r = self.call_(f, a, ln); self.inside.pop(); let r = r?;
            let (d, painted) = match &r { V::N(d) => (*d, false), V::R(m) => (if let Some(V::N(d)) = m.get("d") { *d } else { 0 }, true), _ => (0, false) }; let x = &mut self.named[at][me]; x.d = d; x.painted = painted; return Ok(r) } }
        self.call_(f, a, ln)
    }
    fn call_(&mut self, f: &V, a: Vec<(Option<String>, V)>, ln: usize) -> R<V> {
        match f {
            V::F(c) => { let mut env = c.env.clone(); if a.len() > c.p.len() { return Err(format!("line {ln}: too many inputs, this takes {}", c.p.len())) } let mut got: Vec<Option<V>> = vec![None; c.p.len()];
                for (k, (n, v)) in a.into_iter().enumerate() { let i = match n { None => k, Some(n) => c.p.iter().position(|p| p.0 == n).ok_or(format!("line {ln}: there is no input called `{n}`"))? }; got[i] = Some(v) }
                for (i, v) in got.into_iter().enumerate() { let v = match (v, &c.p[i].1) { (Some(v), _) => v, (None, Some(d)) => self.ev(d, &env)?, _ => return Err(format!("line {ln}: missing input `{}`", c.p[i].0)) }; env = Some(Rc::new(Frame { name: c.p[i].0.clone(), v, up: env })) }
                self.deep += 1; if self.deep > DEEP { return Err(format!("line {ln}: this keeps calling itself and never stops. Count down with an input that is a plain number, as in `f = n => if n > 0 then f(n - 1) else 0`: a test on a point or a pixel can't end it")) } let r = self.ev(&c.body, &env); self.deep -= 1; r }
            V::Pick(c, x, y) => { let (p, q) = (self.call(x, a.clone(), ln)?, self.call(y, a, ln)?); self.pick(*c, &p, &q, ln) }
            V::Fact(f, m) => { let mut ins = vec![]; for (_, v) in &a { Self::flat(v, "", &mut ins) } let r = self.call(f, a, ln)?; let r = self.num(&r, ln)?; let get = |l: &Lang, k: &str, d: f32| m.get(k).and_then(|v| if let V::N(i) = v { l.g.val(*i) } else { None }).unwrap_or(d);
                let t = Fact { inputs: ins.iter().map(|x| x.1).collect(), low: get(self, "low", f32::NEG_INFINITY), high: get(self, "high", f32::INFINITY), steep: get(self, "steep", f32::INFINITY), bend: get(self, "bend", f32::INFINITY), average: m.contains_key("average") }; Ok(V::N(self.g.know(t, r))) }
            V::Pic(k) => { let p = match a.first() { Some((_, V::L(l))) if l.len() == 2 => [self.num(&l[0], ln)?, self.num(&l[1], ln)?], _ => return Err(format!("line {ln}: read a picture with a position, as in picture([x, y])")) };
                let (s, base) = (self.pics[*k].shrink, self.pics[*k].base); let (w, h) = (self.size.0.div_ceil(s), self.size.1.div_ceil(s)); let g = &mut self.g;
                let mut ix = |v: Id, n: usize| { let k = g.c(1.0 / s as f32); let v = g.mul(v, k); let v = g.op(Floor(v)); let z = g.c(0.0); let v = g.op(Max(v, z)); let m = g.c((n - 1) as f32); g.op(Min(v, m)) }; let (x, y) = (ix(p[0], w), ix(p[1], h)); let k_ = g.c(w as f32); let y = g.mul(y, k_); let i = g.add(y, x);
                let keys = self.pics[*k].keys.clone(); let mut vals = HashMap::default(); for (n, c) in &keys { vals.insert(n.clone(), self.g.op(Read((base + c) as u16, i))); } Ok(rebuild("", &keys, &vals)) }
            V::B(n) => { let v: Vec<V> = a.into_iter().map(|x| x.1).collect(); let need = |k: usize| if v.len() < k { Err(format!("line {ln}: `{n}` needs {k} inputs")) } else { Ok(()) }; need(1)?;
                match *n {
                    "abs" => self.each(&v[0], ln, Abs), "sqrt" => self.each(&v[0], ln, Sqrt), "floor" => self.each(&v[0], ln, Floor), "round" => self.each(&v[0], ln, Round),
                    "min" | "max" => { let lo = *n == "min"; let items = if v.len() == 1 { if let V::L(l) = &v[0] { l.to_vec() } else { v } } else { v }; let mut r = items[0].clone(); for x in &items[1..] { r = self.zip(&r, x, ln, &mut |g, p, q| g.op(if lo { Min(p, q) } else { Max(p, q) }))? } Ok(r) }
                    "sum" => { let V::L(l) = &v[0] else { return Err(format!("line {ln}: `sum` needs a list")) }; let mut r = l[0].clone(); for x in &l[1..] { r = self.zip(&r, x, ln, &mut |g, p, q| g.op(Add(p, q)))? } Ok(r) }
                    // fold(count, start, (so_far, i) => ...) or fold(list, start, (so_far, item) => ...): the only loop, and its length is known in advance
                    "fold" => { need(3)?; if let V::L(l) = &v[0] { let mut r = v[1].clone(); for x in l.iter() { r = self.call(&v[2], vec![(None, r), (None, x.clone())], ln)? } return Ok(r) } let n = self.num(&v[0], ln)?; let n = self.g.val(n).ok_or(format!("line {ln}: a loop's length must be known in advance"))? as usize; if n > 256 { return Err(format!("line {ln}: {n} rounds is over the limit of 256")) } let mut r = v[1].clone(); for i in 0..n { let i = V::N(self.g.c(i as f32)); r = self.call(&v[2], vec![(None, r), (None, i)], ln)? } Ok(r) }
                    // list(count, i => ...): a value for each i, counting from 0
                    "list" => { need(2)?; let n = self.num(&v[0], ln)?; let n = self.g.val(n).ok_or(format!("line {ln}: a list's length must be known in advance"))? as usize; if n > 256 { return Err(format!("line {ln}: {n} items is over the limit of 256")) } Ok(V::L(Rc::new((0..n).map(|i| { let i = V::N(self.g.c(i as f32)); self.call(&v[1], vec![(None, i)], ln) }).collect::<R<_>>()?))) }
                    "known" => { need(2)?; let V::R(m) = &v[1] else { return Err(format!("line {ln}: `known` needs a record of facts")) }; Ok(V::Fact(Rc::new(v[0].clone()), m.clone())) }
                    "slope" => { need(2)?; let d = self.dist(&v[0], ln)?; let at = self.vec3(&v[1], ln)?; let s = self.g.slopes(d); Ok(Self::list(self.g.at(&s, at))) }
                    "trace" => { need(2)?; let d = self.dist(&v[0], ln)?; let shape = match self.shapes.iter().position(|s| s.root == d) { Some(k) => k, None => { if self.g.order(&[d], false).iter().any(|&i| match self.g.ops[i as usize] { Var(k) => k < P, Hit(..) | Read(..) => true, _ => false }) { return Err(format!("line {ln}: a shape can only depend on the point it is asked about, not on the pixel, on what a ray found or on the numbers `average` gives. Move the ray instead: start it from another place")) } self.shapes.push(Shape { root: d }); if self.ask { self.named.push(vec![]); self.noting = true; let r = self.dist(&v[0], ln); self.noting = false; r?; } self.shapes.len() - 1 } };
                        let V::R(m) = &v[1] else { return Err(format!("line {ln}: `trace` needs a ray")) }; let get = |k: &str| m.get(k).ok_or(format!("line {ln}: a ray needs `{k}`")); let (from, dir, far) = (self.vec3(get("from")?, ln)?, self.vec3(get("dir")?, ln)?, self.num(get("far")?, ln)?); let soft = match m.get("soft") { Some(s) => self.num(s, ln)?, None => self.g.c(0.0) };
                        let j = self.traces.iter().position(|t| t.seeks() && (t.shape, t.from, t.dir, t.far, t.soft) == (shape, from, dir, far, soft)).unwrap_or(self.traces.len()); let h: [Id; 3] = std::array::from_fn(|k| self.g.raw(Hit(j as u8, k as u8))); if j == self.traces.len() { let name = self.lets.last().cloned().unwrap_or_default(); self.traces.push(Trace { name, shape, from, dir, far, soft, t: h[0], stuff: None, many: None }) }
                        let at = Self::list((0..3).map(|k| { let m = self.g.mul(dir[k], h[0]); self.g.add(from[k], m) }).collect()); Ok(V::R(Rc::new([("t", V::N(h[0])), ("hit", V::N(h[1])), ("near", V::N(h[2])), ("at", at)].into_iter().map(|(k, v)| (k.to_string(), v)).collect()))) }
                    // average(u => value): the value on average, when the four numbers in `u` can each be anything from 0 to 1
                    "average" => { let u0 = crate::many::U + 4 * self.inside_average; let u = Self::list((0..4).map(|k| self.g.raw(Var(u0 + k))).collect()); self.inside_average += 1; let r = self.call(&v[0], vec![(None, u)], ln)?; self.inside_average -= 1;
                        let mut f = vec![]; Self::flat(&r, "", &mut f); if f.is_empty() { return Err(format!("line {ln}: `average` needs a function that gives numbers, got {}", kind(&r))) } if f.len() > 60 { return Err(format!("line {ln}: `average` can give at most 60 numbers")) }
                        // yes or no counts as 1 or 0: the average is the share of yes
                        let roots: Vec<Id> = f.iter().map(|x| if self.truth(x.1) { let (a, b) = (self.g.c(1.0), self.g.c(0.0)); self.g.op(Sel(x.1, a, b)) } else { x.1 }).collect(); let keys: Vec<(String, usize)> = f.into_iter().enumerate().map(|(i, x)| (x.0, i)).collect(); let mut vals = HashMap::default();
                        // what depends on the four numbers, also by way of a ray
                        let n = self.g.ops.len(); let mut ties = vec![false; n]; for i in 0..n { ties[i] = match self.g.ops[i] { Var(k) => (u0..u0 + 4).contains(&k), Hit(j, _) => self.traces[j as usize].needs().iter().any(|&a| ties[a as usize]), o => o.args().into_iter().flatten().any(|a| ties[a as usize]) } }
                        let (mut inputs, mut inner, mut seen, mut st) = (vec![], vec![], vec![false; n], roots.clone()); while let Some(i) = st.pop() { if std::mem::replace(&mut seen[i as usize], true) || matches!(self.g.ops[i as usize], C(_)) { continue } if !ties[i as usize] { inputs.push(i); continue } match self.g.ops[i as usize] { Hit(j, _) => { let t = &self.traces[j as usize]; st.extend(t.needs()); if !seen[t.t as usize] { st.push(t.t) } inner.push(i) } Var(_) => {} o => { inner.push(i); st.extend(o.args().into_iter().flatten()) } } } inner.sort();
                        if inner.is_empty() && !roots.iter().any(|&i| ties[i as usize]) { for ((n, _), &i) in keys.iter().zip(&roots) { vals.insert(n.clone(), i); } return Ok(rebuild("", &keys, &vals)) }
                        let j = self.traces.iter().position(|t| t.many.as_ref().is_some_and(|m| m.u == u0 && m.roots == roots)).unwrap_or(self.traces.len()); if j > 255 { return Err(format!("line {ln}: that's more than 256 kinds of ray")) } let h: Vec<Id> = (0..roots.len()).map(|k| self.g.raw(Hit(j as u8, k as u8))).collect();
                        if j == self.traces.len() { let zero = self.g.c(0.0); let name = self.lets.last().cloned().unwrap_or_default(); self.traces.push(Trace { name, shape: 0, from: [zero; 3], dir: [zero; 3], far: zero, soft: zero, t: h[0], stuff: None, many: Some(Rc_::new(crate::many::Body { u: u0, once: self.once(&roots, &inner), roots, inputs, inner })) }) }
                        for ((n, _), &i) in keys.iter().zip(&h) { vals.insert(n.clone(), i); } Ok(rebuild("", &keys, &vals)) }
                    // how much there is along a ray. `stuff(p)` gives { thick, light }: the share of light lost per length, and light given per length
                    "gather" => { need(2)?; let p = self.point(); let m = self.call(&v[0], vec![(None, p)], ln)?; let V::R(m) = m else { return Err(format!("line {ln}: `gather` needs a function from a point to {{ thick, light }}, got {}", kind(&m))) }; if let Some(k) = m.keys().find(|k| *k != "thick" && *k != "light") { return Err(format!("line {ln}: stuff gives {{ thick, light }}, not `{k}`")) }
                        let zero = self.g.c(0.0); let thick = m.get("thick").map_or(Ok(zero), |v| self.num(v, ln)).map_err(|e| format!("{e}, for `thick`"))?; let light = match m.get("light") { None => [zero; 3], Some(V::N(i)) => [*i; 3], Some(v) => self.vec3(v, ln)? };
                        let V::R(m) = &v[1] else { return Err(format!("line {ln}: `gather` needs a ray")) }; let get = |k: &str| m.get(k).ok_or(format!("line {ln}: a ray needs `{k}`")); let (from, dir, far) = (self.vec3(get("from")?, ln)?, self.vec3(get("dir")?, ln)?, self.num(get("far")?, ln)?);
                        let made: Vec<bool> = self.traces.iter().map(|t| !self.moves(&t.needs())).collect(); let mut ends = from.to_vec(); ends.extend(dir); ends.push(far); if self.moves(&ends) { return Err(format!("line {ln}: `gather` can't be used inside `gather` yet: use a short `fold` to look towards a lamp")) }
                        let stuff = crate::stuff::Stuff::new(&self.g, [thick, light[0], light[1], light[2]], self.world, |j| made[j as usize]).map_err(|e| format!("line {ln}: {e}"))?;
                        let j = self.traces.iter().position(|t| t.stuff.as_ref().is_some_and(|s| s.name == stuff.name && s.also == stuff.also) && (t.from, t.dir, t.far) == (from, dir, far)).unwrap_or(self.traces.len()); let h: [Id; 4] = std::array::from_fn(|k| self.g.raw(Hit(j as u8, k as u8)));
                        if j == self.traces.len() { let name = self.lets.last().cloned().unwrap_or_default(); self.traces.push(Trace { name, shape: 0, from, dir, far, soft: zero, t: h[0], stuff: Some(Rc_::new(stuff)), many: None }) } Ok(V::R(Rc::new([("light", Self::list(h[..3].to_vec())), ("left", V::N(h[3]))].into_iter().map(|(k, v)| (k.to_string(), v)).collect()))) }
                    "store" => { let opt = |l: &Lang, k: &str| v.get(1).and_then(|o| if let V::R(m) = o { m.get(k).cloned() } else { None }).and_then(|x| if let V::N(i) = x { l.g.val(i) } else { None }).unwrap_or(1.0) as usize; let (shrink, smooth) = (opt(self, "shrink"), opt(self, "smooth"));
                        let xy = Self::list(vec![self.g.raw(Var(0)), self.g.raw(Var(1))]); let r = self.call(&v[0], vec![(None, xy)], ln)?; let mut f = vec![]; Self::flat(&r, "", &mut f); let roots: Vec<Id> = f.iter().map(|x| x.1).collect(); let keys = f.into_iter().enumerate().map(|(i, x)| (x.0, i)).collect();
                        let base = self.chans; self.chans += roots.len(); self.pics.push(Stored { shrink, smooth, base, roots, keys }); Ok(V::Pic(self.pics.len() - 1)) }
                    n => Err(format!("line {ln}: `{n}` isn't available yet")) } }
            v => Err(format!("line {ln}: expected a function, got {}", kind(v))),
        }
    }
    /// Does any of these depend on the point a shape or stuff is asked about?
    fn moves(&self, ids: &[Id]) -> bool { self.g.order(ids, false).iter().any(|&i| matches!(self.g.ops[i as usize], Var(k) if k >= P)) }
    fn names(&self) -> R<()> { let mut lost = vec![]; for n in &self.scene { self.unknown(&self.global[n], &mut vec![], &mut lost) } if lost.is_empty() { Ok(()) } else { Err(lost.join("\n")) } }
    /// Work out one expression that may use every name of the scene.
    pub fn answer(&mut self, src: &str) -> R<V> { self.names()?; let tag = |e: String| if e.starts_with("line 1000") { e } else { format!("in `{src}`: {}", e.split_once(": ").map_or(&*e, |x| x.1)) }; let mut p = Pr { t: lex(&format!(" {}", src.replace('\n', " "))).map_err(tag)?, i: 0 }; let e = p.expr().map_err(tag)?; if p.i < p.t.len() { return Err(format!("in `{src}`: there is something left over after the first value")) }
        let mut lost = vec![]; self.unknown(&e, &mut vec![], &mut lost); if let Some(e) = lost.pop() { return Err(tag(e)) } self.ev(&e, &None).map_err(tag) }
    /// Does this name stand for a function?
    pub fn is_function(&mut self, name: &str) -> bool { self.global.contains_key(name) && matches!(self.global(name, 0), Ok(V::F(_) | V::Fact(..) | V::Pick(..))) }
    /// Every number in a value.
    pub fn numbers(v: &V) -> Vec<Id> { let mut f = vec![]; Self::flat(v, "", &mut f); f.into_iter().map(|x| x.1).collect() }
    /// A value written the way the language writes it. `x`: what each number came out as.
    pub fn write(&self, v: &V, x: &[u32], deep: usize) -> String { match v {
        V::N(i) => { let b = x[*i as usize]; let f = f32::from_bits(b); if b == YES { "true".into() } else if b == 0 && self.truth(*i) { "false".into() } else if !f.is_finite() || f == 0.0 { if f == 0.0 { "0".into() } else { format!("{f}") } } else { let n = (5 - f.abs().log10().floor() as i32).clamp(0, 30) as usize; let s = format!("{f:.n$}"); if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').into() } else { s } } }
        V::L(l) => { let s: Vec<String> = l.iter().map(|v| self.write(v, x, deep + 1)).collect(); if l.iter().all(|v| matches!(v, V::N(_))) || s.iter().map(|s| s.len() + 2).sum::<usize>() < 60 { format!("[{}]", s.join(", ")) } else { let pad = "  ".repeat(deep + 1); format!("[\n{pad}{}\n{}]", s.join(&format!(",\n{pad}")), "  ".repeat(deep)) } }
        V::R(m) => { let s: Vec<String> = m.iter().map(|(k, v)| format!("{k}: {}", self.write(v, x, deep + 1))).collect(); if s.iter().map(|s| s.len() + 2).sum::<usize>() < 100 && !s.iter().any(|s| s.contains('\n')) { format!("{{ {} }}", s.join(", ")) } else { let pad = "  ".repeat(deep + 1); format!("{{\n{pad}{}\n{}}}", s.join(&format!(",\n{pad}")), "  ".repeat(deep)) } }
        V::F(c) => format!("({}) => ...", c.p.iter().map(|p| if p.1.is_some() { format!("{} = ...", p.0) } else { p.0.clone() }).collect::<Vec<_>>().join(", ")), V::Fact(f, _) => self.write(f, x, deep), V::Pick(_, a, _) => self.write(a, x, deep), V::B(n) => n.to_string(), V::Pic(_) => "(pixel) => ...".into() } }
    fn truth(&self, i: Id) -> bool { match self.g.ops[i as usize] { Lt(..) | And(..) | Or(..) | Not(_) => true, Hit(j, 1) => self.traces[j as usize].seeks(), Sel(_, a, b) => self.truth(a) || self.truth(b), _ => false } }
    /// An average of averages is one average, as long as the inner one is only added to things and scaled. Then a single
    /// try of the inner one will do for each try of the outer one. Finds the inner averages of a body this holds for.
    fn once(&self, roots: &[Id], inner: &[Id]) -> Vec<usize> {
        let n = self.g.ops.len(); let mut has = vec![false; n]; for &i in inner { has[i as usize] = match self.g.ops[i as usize] { Hit(j, _) => self.traces[j as usize].many.is_some(), o => o.args().into_iter().flatten().any(|a| has[a as usize]) } }
        // is a value only ever used in ways that keep averages right?
        let mut fine = vec![true; n]; for &i in inner.iter().rev() { let me = fine[i as usize]; let mut use_ = |a: Id, ok: bool| fine[a as usize] &= ok; match self.g.ops[i as usize] { Hit(j, _) => for a in self.traces[j as usize].needs() { use_(a, false) }, Add(a, b) | Sub(a, b) => { use_(a, me); use_(b, me) } Known(_, a) => use_(a, me), Mul(a, b) => { use_(a, me && !has[b as usize]); use_(b, me && !has[a as usize]) } Div(a, b) => { use_(a, me && !has[b as usize]); use_(b, false) } Sel(c, a, b) => { let ok = me && !has[c as usize]; use_(c, false); use_(a, ok); use_(b, ok) } o => for a in o.args().into_iter().flatten() { use_(a, false) } } }
        let _ = roots; let mut out: Vec<usize> = vec![]; for (j, t) in self.traces.iter().enumerate() { if let Some(m) = &t.many { if (m.u - crate::many::U) / 4 < 4 && (0..t.gives()).all(|k| fine[(t.t + k) as usize]) { out.push(j) } } } out
    }
    /// Values of stored pictures that nothing reads needn't be worked out. All of picture `keep` is wanted.
    fn drop_unread(&mut self, keep: usize) {
        let mut read = vec![false; self.chans]; let mut seen = vec![false; self.g.ops.len()]; let zero = self.g.c(0.0); seen.resize(self.g.ops.len(), false);
        for k in (0..self.pics.len()).rev() { let base = self.pics[k].base; let mut st = vec![]; for (c, r) in self.pics[k].roots.iter_mut().enumerate() { if k == keep || read[base + c] { st.push(*r) } else { *r = zero } }
            while let Some(i) = st.pop() { if std::mem::replace(&mut seen[i as usize], true) { continue } match self.g.ops[i as usize] { Hit(j, _) => { let t = &self.traces[j as usize]; st.extend(t.needs()); if let Some(m) = &t.many { st.extend(&m.roots) } } o => { if let Read(c, _) = o { read[c as usize] = true } st.extend(o.args().into_iter().flatten()) } } } } }
    /// Run the program: `picture` is stored as the last picture.
    pub fn run(&mut self, name: &str) -> R<()> { self.names()?; let p = self.global(name, 0)?; self.call(&V::B("store"), vec![(None, p)], 0)?; self.drop_unread(self.pics.len() - 1); let last = self.pics.last().unwrap(); let n = last.roots.len(); if n == 3 { return Ok(()) }
        let has = |k: &str| last.keys.iter().any(|x| x.0.starts_with(k)); Err(if has(".from") && has(".dir") { format!("`{name}` is a camera, not a picture. Say what it should show, as in `my_picture = render({name}, shot)`, with the same `shot` your main picture uses") } else if has(".color") { format!("`{name}` still has {n} values for each pixel, and a picture must be three colours. Finish it with `film()`, or take `.color`") } else { format!("`{name}` gives {n} values for each pixel, and a picture must give three: [red, green, blue]") }) }
}
fn rebuild(pre: &str, keys: &[(String, usize)], vals: &HashMap<String, Id>) -> V {
    if let Some(&i) = vals.get(pre) { return V::N(i) }
    let mut names: Vec<(char, String)> = vec![]; for (k, _) in keys { if let Some(r) = k.strip_prefix(pre) { if let Some(c) = r.chars().next().filter(|c| "./".contains(*c)) { let n: String = r[1..].chars().take_while(|c| !"./".contains(*c)).collect(); if !names.contains(&(c, n.clone())) { names.push((c, n)) } } } }
    if names[0].0 == '/' { V::L(Rc::new(names.iter().map(|(c, n)| rebuild(&format!("{pre}{c}{n}"), keys, vals)).collect())) } else { V::R(Rc::new(names.iter().map(|(c, n)| (n.clone(), rebuild(&format!("{pre}{c}{n}"), keys, vals))).collect())) }
}
/// Which function this is, however many names lead to it.
fn same(v: &V) -> Option<usize> { match v { V::F(c) => Some(Rc::as_ptr(c) as *const u8 as usize), V::Fact(f, _) => Some(Rc::as_ptr(f) as *const u8 as usize), _ => None } }
fn kind(v: &V) -> &'static str { match v { V::N(_) => "a number", V::L(_) => "a list", V::R(_) => "a record", V::Pic(_) => "a stored picture", _ => "a function" } }
