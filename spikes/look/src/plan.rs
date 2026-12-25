//! Splits a picture's formula into programs: one between each round of rays, plus one for each
//! (ray, part of the union it can land on). Nothing here is declared by the scene.
use crate::store::{HashMap, HashSet};
use crate::{graph::{Op::*, *}, jit::{compile, Code}, lang::{Lang, Trace}, store::Hash};
use std::{cell::RefCell, sync::{atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed}, Arc, Mutex, OnceLock}, time::Instant};
/// `gate`: a cheap test, and the answer when it passes for every ray. `guide`: proven never to reach zero, so it only limits steps.
/// `base`: parts too big for a box, computed together so shared math is done once.
/// Region program for parts that jump at the same walls, run once for each choice of sides.
/// `gate`: where the shared region program leaves the lowest value of the cheap outline around these parts.
/// After the parts' own results, `code` reports which walls the region crosses.
pub struct Split { pub code: Code, pub walls: usize, pub parts: Vec<usize>, pub gate: Option<usize> }
/// A value of the shared program whose slope along the ray `bent` also gives, and the most that slope can fall per unit.
pub struct Bend { pub slot: usize, pub slope: usize, pub most: f32 }
pub struct Shape { pub bent: Option<Code>, pub bends: Vec<Bend>, pub splits: Vec<Split>, pub terms: Vec<Term>, pub base: Option<Code>, pub wide: Option<Code>, pub groups: Vec<Group> }
/// Parts behind the same cheap test, computed together and only when the test fails.
pub struct Group { pub cheap: usize, pub mask: usize, pub code: Code, pub slots: Vec<usize>, pub bent: Option<Code>, pub slopes: Vec<usize>, pub cell: Option<Cell> }
/// Values that stay the same all over a grid cell. `code` finds them, `rest` takes them as inputs from slot 6 on,
/// `keys` says which cell a point is in.
pub struct Cell { pub keys: Code, pub nkeys: usize, pub code: Code, pub rest: Code }
/// `base`: where the shared program leaves this part's value. `gate`: a cheap value and the test for when it will do.
/// `guide`: proven never to reach zero, so it only limits steps.
pub struct Term { pub walled: Option<Code>, pub region: Option<usize>, pub wide: Option<Code>, pub base: Option<usize>, pub bend: Option<usize>, pub core: Option<usize>, pub group: Option<usize>, pub gate: Option<Code>, pub guide: bool, pub lo: [f32; 3], pub hi: [f32; 3], pub code: Code, pub inv: f32, pub steep: f32, pub axes: [f32; 3], pub proven: bool }
pub struct Ray { pub j: usize, pub level: usize, pub shape: usize, pub args: [usize; 8], pub hits: usize, pub active: Vec<(usize, bool)>, unions: Vec<u128>, pub outs: Vec<(Id, usize)>, surf: Vec<OnceLock<Code>>, pub has_soft: bool, pub stuff: Option<Arc<crate::stuff::Stuff>>, pub also: Vec<usize>, /** For an average, which of its values are read. */ pub gives: Vec<usize>, /** One try is enough, for this is inside another average. How many averages it is inside. */ pub once: Option<usize>, pub many: Option<Box<Plan>> }
impl Ray { /** Does it look for a surface? */ pub fn seeks(&self) -> bool { self.stuff.is_none() && self.many.is_none() } }
pub struct Plan { pub g: Arc<G>, pub used: Vec<Id>, input: Vec<bool>, depth: Vec<usize>, lits: Vec<Option<Vec<(Id, bool)>>>, pub slot: HashMap<Id, usize>, pub slots: usize, front: HashMap<Id, usize>, pub rays: Vec<Ray>, outs: Vec<Vec<Id>>, pub masks: Vec<Vec<(Id, usize)>>, variants: Vec<Mutex<HashMap<u64, Arc<Code>>>>, pub roots: Vec<usize>, pub stages: usize, pub compile_ns: AtomicU64, pub programs: AtomicUsize }

/// Which parts of the union each formula is made of, one bit for each, or 0 if it's anything else than a union.
fn unions(g: &G, t: &HashMap<Id, usize>) -> Vec<u128> { let mut u = vec![0u128; g.ops.len()]; for i in 0..u.len() { u[i] = if let Some(&k) = t.get(&(i as Id)) { 1 << k } else if let Min(a, b) = g.ops[i] { let (a, b) = (u[a as usize], u[b as usize]); if a != 0 && b != 0 { a | b } else { 0 } } else if let Some((_, _, m)) = g.gate(i as Id) { u[m as usize] } else { 0 } } u }
fn literal(g: &G, c: Id, yes: bool, out: &mut Vec<(Id, bool)>) { match (g.ops[c as usize], yes) { (Not(a), _) => literal(g, a, !yes, out), (And(a, b), true) | (Or(a, b), false) => { literal(g, a, yes, out); literal(g, b, yes, out) } _ => if !out.contains(&(c, yes)) { out.push((c, yes)) } } }

impl Plan {
    /// Where each ray lands, which part of the union is it on?
    pub fn lands(l: &mut Lang) -> Vec<(HashMap<Id, usize>, usize)> {
        let mut terms: Vec<HashMap<Id, usize>> = vec![]; let mut counts = vec![];
        for j in 0..l.traces.len() { let (shape, from, dir, t) = { let t = &l.traces[j]; if !t.seeks() { counts.push(0); terms.push(HashMap::default()); continue } (t.shape, t.from, t.dir, t.t) }; let at: [Id; 3] = std::array::from_fn(|k| { let m = l.g.mul(dir[k], t); l.g.add(from[k], m) }); let parts = l.g.groups(l.shapes[shape].root, crate::snap::PARTS); let (flat, of): (Vec<Id>, Vec<usize>) = parts.iter().enumerate().flat_map(|(k, p)| p.1.iter().flat_map(move |p| [(p.0, k), (p.1, k)])).unzip(); let ids = l.g.at(&flat, at); let mut m = HashMap::default(); for (i, k) in ids.into_iter().zip(of) { m.entry(i).or_insert(k); } counts.push(parts.len()); terms.push(m) } terms.into_iter().zip(counts).collect()
    }
    /// This plan's rays, and after them those inside its averages.
    pub fn flat(&self) -> Vec<(&Plan, &Ray)> { let mut v: Vec<(&Plan, &Ray)> = self.rays.iter().map(|r| (self, r)).collect(); for r in &self.rays { if let Some(m) = &r.many { v.extend(m.flat()) } } v }
    pub fn new(traces: &[Trace], g: &Arc<G>, lands: &[(HashMap<Id, usize>, usize)], roots: &[Id]) -> Plan { Self::with(traces, g, lands, roots, &[], &[]) }
    /// `given`: values that are known when this starts, in slots from 0 on. Without any, the pixel's position is.
    fn with(traces: &[Trace], g: &Arc<G>, lands: &[(HashMap<Id, usize>, usize)], roots: &[Id], given: &[Option<Id>], once: &[usize]) -> Plan {
        let g = g.clone(); let n = g.ops.len();
        let mut input = vec![false; n]; for i in given.iter().flatten() { input[*i as usize] = true }
        let mut depth = vec![0usize; n]; let level = |depth: &Vec<usize>, j: usize| traces[j].needs().iter().map(|&i| depth[i as usize]).max().unwrap_or(0);
        for i in 0..n { depth[i] = match g.ops[i] { _ if input[i] => 0, Hit(j, _) => level(&depth, j as usize) + 1, o => o.args().into_iter().flatten().map(|a| depth[a as usize]).max().unwrap_or(0) } }
        // choices settled by knowing the part that was hit
        let made: Vec<Vec<u128>> = lands.iter().map(|l| unions(&g, &l.0)).collect();
        let settles = |i: Id| -> Option<usize> { let (a, b) = match g.ops[i as usize] { Lt(a, b) | Min(a, b) => (a, b), _ => return None }; (0..lands.len()).find(|&j| made[j][a as usize] != 0 && made[j][b as usize] != 0) };
        let mut front = HashMap::default();
        for i in 0..n as Id { let j = match g.ops[i as usize] { Sel(c, ..) => settles(c), Min(..) => settles(i), _ => None }; if let Some(j) = j { if depth[i as usize] == level(&depth, j) + 1 { front.insert(i, j); } } }
        // under which conditions is each value needed at all?
        let mut lits: Vec<Option<Vec<(Id, bool)>>> = vec![None; n]; for &r in roots { lits[r as usize] = Some(vec![]) }
        fn meet(l: &mut Option<Vec<(Id, bool)>>, s: &[(Id, bool)]) { match l { None => *l = Some(s.to_vec()), Some(v) => v.retain(|x| s.contains(x)) } }
        let mut wants: Vec<Vec<usize>> = vec![vec![]; traces.len()];
        for i in (0..n).rev() { if input[i] { continue } if let Hit(j, k) = g.ops[i] { if k > 0 { continue } let mut all = None; for k in 0..traces[j as usize].gives() as usize { if let Some(s) = lits[i + k].clone() { meet(&mut all, &s); wants[j as usize].push(k) } } if let Some(s) = all { lits[i] = Some(s.clone()); let t = &traces[j as usize]; for a in t.needs() { meet(&mut lits[a as usize], &s) } } continue }
            let Some(s) = lits[i].clone() else { continue };
            if let Sel(c, a, b) = g.ops[i] { meet(&mut lits[c as usize], &s); for (x, y) in [(a, true), (b, false)] { let mut q = s.clone(); if settles(c).is_none() { literal(&g, c, y, &mut q) } meet(&mut lits[x as usize], &q) } } else { for a in g.ops[i].args().into_iter().flatten() { meet(&mut lits[a as usize], &s) } } }
        let mut p = Plan { used: (0..n as Id).filter(|&i| lits[i as usize].is_some()).collect(), depth, lits, slot: HashMap::default(), slots: if given.is_empty() { 2 } else { given.len() }, input, front, rays: vec![], outs: vec![], masks: vec![], variants: vec![], roots: vec![], stages: 0, compile_ns: 0.into(), programs: 0.into(), g };
        if given.is_empty() { for i in 0..n as Id { if let Var(v @ 0..=1) = p.g.ops[i as usize] { p.slot.insert(i, v as usize); } } } for (k, i) in given.iter().enumerate() { if let Some(i) = i { p.slot.insert(*i, k); } }
        let mut seen = HashSet::default(); let mut todo: Vec<Id> = roots.to_vec(); let mut used: Vec<usize> = vec![]; let mut surf: Vec<Vec<(Id, usize)>> = vec![vec![]; traces.len()];
        p.outs = vec![vec![]; 1 + p.depth.iter().max().unwrap()];
        while let Some(i) = todo.pop() { if p.slot.contains_key(&i) { continue }
            if let Hit(j, _) = p.g.ops[i as usize] { let j = j as usize; let t = &traces[j]; for k in 0..t.gives() { p.slot.insert(t.t + k, p.slots); p.slots += 1 } used.push(j); todo.extend(t.needs());
                for (c, _) in p.lits[t.t as usize].clone().unwrap() { if p.depth[c as usize] <= level(&p.depth, j) { todo.push(c) } } continue }
            p.slot.insert(i, p.slots); let mode = p.front.get(&i).copied(); if let Some(j) = mode { surf[j].push((i, p.slots)) } else { p.outs[p.depth[i as usize]].push(i) } p.slots += 1;
            let s = p.depth[i as usize]; let mut st = vec![i]; while let Some(x) = st.pop() { if !seen.insert((mode, x)) { continue } for a in p.g.ops[x as usize].args().into_iter().flatten() { match p.g.ops[a as usize] { C(_) | Var(_) => {} _ if p.input[a as usize] => {} Hit(..) => todo.push(a), _ if p.depth[a as usize] < s || p.front.get(&a).map_or(false, |f| Some(*f) != mode) => todo.push(a), _ => st.push(a) } } } }
        used.sort(); used.dedup(); p.stages = 1 + used.iter().map(|&j| level(&p.depth, j) + 1).max().unwrap_or(0);
        let mut more: Vec<Id> = vec![]; for j in used { let t = &traces[j]; let lv = level(&p.depth, j); let sl = |i: Id| p.slot[&i];
            let active = p.lits[t.t as usize].as_ref().unwrap().iter().filter(|(c, _)| p.depth[*c as usize] <= lv).map(|&(c, y)| (sl(c), y)).collect();
            let nt = lands[j].1; p.rays.push(Ray { j, level: lv, shape: t.shape, args: if t.many.is_some() { [0; 8] } else { [sl(t.from[0]), sl(t.from[1]), sl(t.from[2]), sl(t.dir[0]), sl(t.dir[1]), sl(t.dir[2]), sl(t.far), sl(t.soft)] }, hits: sl(t.t), active, unions: made[j].clone(), outs: surf[j].clone(), surf: (0..nt).map(|_| OnceLock::new()).collect(), has_soft: p.g.val(t.soft) != Some(0.0), also: if let Some(m) = &t.many { m.inputs.iter().map(|&i| sl(i)).collect() } else { t.stuff.iter().flat_map(|s| s.also.iter().map(|&i| sl(i))).collect() }, stuff: t.stuff.clone(), gives: wants[j].clone(), once: t.many.as_ref().filter(|_| once.contains(&j)).map(|m| ((m.u - crate::many::U) / 4) as usize), many: t.many.as_ref().map(|m| { let given: Vec<Option<Id>> = (0..4).map(|k| p.g.ops.iter().position(|o| *o == Var(m.u + k)).map(|i| i as Id)).chain(m.inputs.iter().map(|&i| Some(i))).collect(); let roots: Vec<Id> = wants[j].iter().map(|&k| m.roots[k]).collect(); let s = Plan::with(traces, &p.g, lands, &roots, &given, &m.once); more.extend(&s.used); Box::new(s) }) }) }
        p.used.extend(more);
        // yes/no values worth specialising on: which rays hit, and what decides whether a ray is needed
        let mut m: Vec<Id> = p.rays.iter().filter(|r| r.seeks()).map(|r| traces[r.j].t + 1).collect(); for r in &p.rays { for (c, _) in p.lits[traces[r.j].t as usize].clone().unwrap() { if p.slot.contains_key(&c) && !m.contains(&c) { m.push(c) } } }
        for s in 0..p.stages { p.masks.push(m.iter().filter(|&&c| p.depth[c as usize] < s || (p.depth[c as usize] == s && matches!(p.g.ops[c as usize], Hit(..)))).map(|&c| (c, p.slot[&c])).take(20).collect()); p.variants.push(Mutex::new(HashMap::default())) }
        p.roots = roots.iter().map(|r| p.slot[r]).collect(); p
    }
    fn build(&self, outs: &[Id], stage: usize, known: &HashMap<Id, bool>, land: Option<(&Ray, usize)>) -> Code {
        let t0 = Instant::now(); let (g, roots) = self.trim(outs, stage, known, land); let c = compile(&g, &roots);
        self.compile_ns.fetch_add(t0.elapsed().as_nanos() as u64, Relaxed); self.programs.fetch_add(1, Relaxed); c
    }
    /// A name for everything about this plan except what depends on the part a ray lands on.
    pub fn name(&self, threads: usize) -> u128 {
        let v: Vec<OnceLock<u128>> = (0..self.stages).map(|_| OnceLock::new()).collect(); crate::each_tile(threads.min(self.stages), self.stages, |next| while let Some(s) = next() { let _ = v[s].set(self.program_name(&self.outs[s], s, None)); });
        let mut h = Hash::new(8); for x in &v { let x = x.get().unwrap(); h.add(*x as u64); h.add((x >> 64) as u64) } for v in [self.slots, self.stages, self.rays.len()].into_iter().chain(self.roots.iter().copied()) { h.add(v as u64) }
        for r in &self.rays { for v in [r.level, r.shape, r.hits, r.has_soft as usize, r.once.map_or(0, |o| o + 1)].into_iter().chain(r.args).chain(r.active.iter().map(|a| a.0 * 2 + a.1 as usize)).chain(r.outs.iter().map(|o| o.1)).chain(r.also.iter().copied()) { h.add(v as u64) } if let Some(s) = &r.stuff { h.add(s.name as u64); h.add((s.name >> 64) as u64) } if let Some(m) = &r.many { let n = m.name(1); h.add(n as u64); h.add((n >> 64) as u64) } } h.get()
    }
    /// A name for what is worked out where ray `r` lands on part `k`.
    pub fn surface_name(&self, r: &Ray, k: usize) -> u128 { if r.outs.is_empty() { return 1 } self.program_name(&r.outs.iter().map(|o| o.0).collect::<Vec<_>>(), r.level + 1, Some((r, k))) }
    fn program_name(&self, outs: &[Id], stage: usize, land: Option<(&Ray, usize)>) -> u128 { let (g, roots) = self.trim(outs, stage, &HashMap::default(), land); let ids: Vec<Id> = roots.iter().map(|r| r.0).collect(); g.name(&g.deep(&ids, false), &roots, 9, None) }
    fn trim(&self, outs: &[Id], stage: usize, known: &HashMap<Id, bool>, land: Option<(&Ray, usize)>) -> (G, Vec<(Id, usize)>) {
        struct B<'a> { p: &'a Plan, stage: usize, known: &'a HashMap<Id, bool>, land: Option<(&'a Ray, usize)>, o: RefCell<G>, m: RefCell<HashMap<Id, Id>> }
        impl B<'_> {
            fn go(&self, i: Id, top: bool) -> Id {
                if let (Some(&r), false) = (self.m.borrow().get(&i), top) { return r }
                let q = self.p.g.ops[i as usize];
                let r = 'v: {
                    if let Some(&b) = self.known.get(&i) { break 'v self.o.borrow_mut().yes(b) } if let C(_) = q { break 'v self.o.borrow_mut().raw(q) }
                    if let Some(&s) = self.p.slot.get(&i) { let mine = self.land.map(|l| l.0.j); if self.p.input[i as usize] || self.p.depth[i as usize] < self.stage || matches!(q, Hit(..) | Var(_)) || self.p.front.get(&i).map_or(false, |f| Some(*f) != mine) { break 'v self.o.borrow_mut().raw(Var(s as u16)) } }
                    if let (Some((r, k)), Lt(a, b) | Min(a, b)) = (self.land, q) { let (x, y) = (r.unions[a as usize], r.unions[b as usize]); if x != 0 && y != 0 { let (x, y) = (x >> k & 1 == 1, y >> k & 1 == 1); if x != y { break 'v if let Min(..) = q { self.go(if x { a } else { b }, false) } else { self.o.borrow_mut().yes(x) } } } }
                    match q { Known(_, a) => self.go(a, false), Sel(c, a, b) => { let c = self.go(c, false); let bits = self.o.borrow().bits(c); match bits { Some(0) => self.go(b, false), Some(_) => self.go(a, false), None => { let a = self.go(a, false); let b = self.go(b, false); self.o.borrow_mut().op(Sel(c, a, b)) } } }
                        q => { let q = q.map(|a| self.go(a, false)); self.o.borrow_mut().op(q) } }
                };
                self.m.borrow_mut().insert(i, r); r
            }
        }
        let b = B { p: self, stage, known, land, o: RefCell::new(G::default()), m: Default::default() };
        let roots: Vec<(Id, usize)> = outs.iter().map(|&i| (b.go(i, true), self.slot[&i])).collect(); (b.o.into_inner(), roots)
    }
    /// Program for a stage when some yes/no values are the same for all eight pixels. Two bits each: 0 mixed, 1 all no, 2 all yes.
    pub fn stage(&self, s: usize, key: u64) -> Arc<Code> {
        let mut v = self.variants[s].lock().unwrap(); if let Some(c) = v.get(&key) { return c.clone() }
        let known: HashMap<Id, bool> = self.masks[s].iter().enumerate().filter_map(|(k, m)| match key >> (2 * k) & 3 { 0 => None, x => Some((m.0, x == 2)) }).collect();
        let outs: Vec<Id> = self.outs[s].iter().copied().filter(|&i| !self.lits[i as usize].iter().flatten().any(|(c, y)| known.get(c) == Some(&!y))).collect();
        let c = Arc::new(self.build(&outs, s, &known, None)); v.insert(key, c.clone()); c
    }
    /// Program for the surface where a ray landed on part `k`.
    pub fn surface<'a>(&'a self, r: &'a Ray, k: usize) -> &'a Code { r.surf[k].get_or_init(|| self.build(&r.outs.iter().map(|o| o.0).collect::<Vec<_>>(), r.level + 1, &HashMap::default(), Some((r, k)))) }
}
/// Compile every part of a shape's union, and find the box it fits in and how steep it can get.
pub fn terms(l: &mut Lang, shape: usize, dom: f32, threads: usize) -> Shape {
    let parts: Vec<Id> = l.g.groups(l.shapes[shape].root, crate::snap::PARTS).into_iter().map(|p| p.0).collect(); let g = &l.g; let out: Vec<OnceLock<Term>> = parts.iter().map(|_| OnceLock::new()).collect();
    let vars = |from: &G, ids: &[Id]| { let mut o = G::default(); let r = o.copy(from, ids, false, |o, i| if let Var(k) = from.ops[i as usize] { Some(o.raw(Var(k - P))) } else { None }); (o, r) };
    crate::each_tile(threads, parts.len(), |next| while let Some(n) = next() { let mut o = G::default(); let r = o.copy(g, &[parts[n]], true, |_, _| None)[0]; let g = o; let (mut steep, mut axes) = crate::facts::steep(&g, r, dom); let proven = steep.is_finite() && steep < 50.0;
        let b = crate::facts::bounds(&g, r, dom, 0.03); let edge = |v: f32| if v.abs() > dom * 0.99 { v.signum() * 1e9 } else { v }; let guide = b.is_none(); let b = b.unwrap_or([(-dom, dom); 3]);
        let whole = r; let (o, r) = vars(&g, &[r]); let r = r[0]; let (code, gate) = match (o.gate(r), o.ops[r as usize]) { (Some((c, a, _)), Sel(_, _, full)) => (compile(&o, &[(full, 0)]), Some(compile(&o, &[(a, 0), (c, 1)]))), _ => (compile(&o, &[(r, 0)]), None) };
        // the region version never needs the cheap test
        let full = if let (Some(_), Sel(_, _, f)) = (g.gate(whole), g.ops[whole as usize]) { f } else { whole }; let small = b.iter().all(|v| v.1 - v.0 < dom * 1.9);
        let wide = small.then(|| { let (w, q) = crate::region::over(&g, &[full], dom, &[]); compile(&w, &std::array::from_fn::<_, 5, _>(|k| (q[0][k], k))) });
        if !proven { steep = sampled(&code, dom) * 1.2 } for a in &mut axes { *a = a.min(steep) } let _ = out[n].set(Term { walled: None, region: None, wide, base: None, bend: None, core: None, group: None, gate, guide, lo: b.map(|v| edge(v.0)), hi: b.map(|v| edge(v.1)), code, inv: 1.0 / steep.max(1e-3), steep, axes, proven }); });
    let mut terms: Vec<Term> = out.into_iter().map(|t| t.into_inner().unwrap()).collect();
    let (o, ids) = vars(g, &parts); let mut roots: Vec<(Id, usize)> = vec![]; let mut found: Vec<(Id, Id, Vec<(Id, usize)>)> = vec![]; let mut n = 0;
    for (t, i) in terms.iter_mut().zip(ids) { if t.hi[0] - t.lo[0] < 1e8 && t.hi[2] - t.lo[2] < 1e8 && !t.guide { continue } t.base = Some(n); if let (Some((c, a, _)), Sel(_, _, full)) = (o.gate(i), o.ops[i as usize]) { let k = found.iter().position(|f| (f.0, f.1) == (c, a)).unwrap_or_else(|| { found.push((c, a, vec![])); found.len() - 1 }); found[k].2.push((full, n)); t.group = Some(k) } else { roots.push((i, n)) } n += 1 }
    let mut groups = vec![]; for (c, a, m) in found { roots.extend([(a, n), (c, n + 1)]); groups.push(Group { cheap: n, mask: n + 1, code: compile(&o, &m), slots: m.iter().map(|m| m.1).collect(), bent: None, slopes: vec![], cell: None }); n += 2 }
    if n > 32 { too_wide(n) } let base = (n > 0).then(|| compile(&o, &roots));
    // values that can only curve so much: their slope tells how far they surely stay above zero
    let mut bends: Vec<Bend> = vec![]; let bent = { let mut h = g.clone(); let mut list: Vec<(Id, usize)> = parts.iter().zip(&terms).filter_map(|(&i, t)| (t.base.is_some() && t.group.is_none()).then(|| (i, t.base.unwrap()))).collect();
        let tested: Vec<(Id, usize)> = parts.iter().zip(&terms).filter_map(|(&i, t)| t.group.map(|k| (g.gate(i).unwrap().1, groups[k].cheap))).collect(); for t in tested { if !list.contains(&t) { list.push(t) } }
        let mut all: Vec<(Id, usize)> = vec![]; for (i, slot) in list { let most = crate::facts::bend(g, i, dom); if most > 100.0 { continue } let d = h.slopes(i); let mut s = h.c(0.0); for k in 0..3 { let v = h.raw(Var(P + 3 + k)); let m = h.mul(d[k as usize], v); s = h.add(s, m) } all.push((s, 33 + 2 * bends.len())); bends.push(Bend { slot, slope: 33 + 2 * bends.len(), most }) }
        assert!(bends.len() <= 16); (!all.is_empty()).then(|| { let ids: Vec<Id> = parts.iter().copied().chain(all.iter().map(|a| a.0)).collect(); let (o, ids) = vars(&h, &ids); let mut r: Vec<(Id, usize)> = vec![]; for (t, &i) in terms.iter().zip(&ids) { match (t.base, t.group) { (Some(n), None) => r.push((i, n)), (Some(_), Some(k)) => { let (c, a, _) = o.gate(i).unwrap(); for q in [(a, groups[k].cheap), (c, groups[k].mask)] { if !r.contains(&q) { r.push(q) } } } _ => {} } } for (a, &i) in all.iter().zip(&ids[parts.len()..]) { r.push((i, a.1)) } compile(&o, &r) }) };
    // the same for parts behind a cheap test, from their formula without the test
    for k in 0..groups.len() { let mut h = g.clone(); let mut all: Vec<(Id, usize)> = vec![]; let mut ids: Vec<Id> = vec![];
        for (&i, t) in parts.iter().zip(&mut terms).filter(|(_, t)| t.group == Some(k)) { ids.push(i); let core = g.gate(i).unwrap().2; let most = crate::facts::bend(g, core, dom); if most > 100.0 || bends.len() >= 16 { continue } let d = h.slopes(core); let mut s = h.c(0.0); for k in 0..3 { let v = h.raw(Var(P + 3 + k)); let m = h.mul(d[k as usize], v); s = h.add(s, m) }
            let b = bends.len(); all.extend([(core, 32 + 2 * b), (s, 33 + 2 * b)]); groups[k].slopes.push(33 + 2 * b); t.core = Some(b); bends.push(Bend { slot: 32 + 2 * b, slope: 33 + 2 * b, most }) }
        if !all.is_empty() { let n = ids.len(); let mut keys = vec![]; for &i in &ids { for w in crate::region::walls(g, g.gate(i).unwrap().2) { if !keys.contains(&w) { keys.push(w) } } } ids.extend(all.iter().map(|a| a.0)); let end = ids.len(); ids.extend(&keys); let (o, mut ids) = vars(&h, &ids); let keys = ids.split_off(end); let mut r: Vec<(Id, usize)> = ids[..n].iter().zip(&groups[k].slots).map(|(&i, &s)| if let Sel(_, _, full) = o.ops[i as usize] { (full, s) } else { unreachable!() }).collect(); r.extend(ids[n..].iter().zip(&all).map(|(&i, a)| (i, a.1))); groups[k].bent = Some(compile(&o, &r));
            let ids: Vec<Id> = r.iter().map(|r| r.0).collect(); let fixed = crate::facts::cells(&o, &ids, &keys);
            if !keys.is_empty() && keys.len() <= 4 && fixed.len() <= 58 { let list = |v: &[Id]| v.iter().enumerate().map(|(k, &i)| (i, k)).collect::<Vec<_>>(); let mut q = G::default(); let m = q.copy(&o, &ids, false, |q, i| fixed.iter().position(|f| *f == i).map(|k| q.raw(Var(6 + k as u16)))); let r: Vec<(Id, usize)> = m.into_iter().zip(&r).map(|(i, r)| (i, r.1)).collect();
                let c = Cell { keys: compile(&o, &list(&keys)), nkeys: keys.len(), code: compile(&o, &list(&fixed)), rest: compile(&q, &r) }; if std::env::var("SHOW").is_ok() { println!("cell: {} ops for {} values, {} ops left of {}", c.code.ops, fixed.len(), c.rest.ops, groups[k].bent.as_ref().unwrap().ops) } groups[k].cell = Some(c) } } }
    for t in &mut terms { let s = t.group.map(|k| groups[k].cheap).or(t.base); t.bend = s.and_then(|s| bends.iter().position(|b| b.slot == s)) }
    let mut outlines: Vec<Option<Id>> = vec![]; let mut kinds: Vec<(Vec<Id>, Vec<usize>, Vec<Id>)> = vec![];
    for (n, &i) in parts.iter().enumerate() { let full = if let (Some(_), Sel(_, _, f)) = (g.gate(i), g.ops[i as usize]) { f } else { i }; let w = crate::region::walls(g, full); if terms[n].guide || terms[n].wide.is_some() || w.is_empty() || w.len() > 3 { continue }
        let mut h = g.clone(); let d = crate::region::wall_distance(&mut h, &w); let (o, r) = vars(&h, &[full, d]); terms[n].walled = Some(compile(&o, &[(r[0], 0), (r[1], 1)])); if let Some(k) = kinds.iter_mut().find(|k| k.0 == w && k.1.len() < 8) { k.1.push(n); k.2.push(full) } else { kinds.push((w, vec![n], vec![full])); outlines.push(g.gate(i).map(|x| x.1)) } }
    let mut splits: Vec<Split> = kinds.into_iter().map(|(walls, parts, roots)| { let (w, q) = crate::region::over(g, &roots, dom, &walls); let mut r: Vec<(Id, usize)> = q.iter().enumerate().flat_map(|(n, q)| (0..5).map(move |k| (q[k], n * 5 + k))).collect();
        let mut w = w; let inputs: Vec<Id> = walls.clone(); let (g2, c) = crate::region::over(g, &inputs, dom, &[]); let c = w.copy(&g2, &c.iter().flat_map(|c| [c[0], c[1]]).collect::<Vec<_>>(), false, |_, _| None); for n in 0..walls.len() { let m = w.op(Lt(c[2 * n], c[2 * n + 1])); r.push((m, parts.len() * 5 + n)) } Split { code: compile(&w, &r), walls: walls.len(), parts, gate: None } }).collect();
    // one region program for every part without a full box; guides aren't needed there
    let mut big = vec![]; for (n, (t, &i)) in terms.iter_mut().zip(&parts).enumerate() { if splits.iter().any(|s| s.parts.contains(&n)) { continue } if t.wide.is_none() && !t.guide { t.region = Some(big.len()); big.push(if let (Some(_), Sel(_, _, f)) = (g.gate(i), g.ops[i as usize]) { f } else { i }) } }
    for (s, o) in splits.iter_mut().zip(outlines) { if let Some(o) = o { s.gate = Some(big.len()); big.push(o) } }
    if big.len() > 24 { too_wide(big.len()) } let wide = (!big.is_empty()).then(|| { let (w, q) = crate::region::over(g, &big, dom, &[]); let r: Vec<(Id, usize)> = q.iter().enumerate().flat_map(|(n, q)| (0..5).map(move |k| (q[k], n * 5 + k))).collect(); compile(&w, &r) });
    Shape { bent, bends, splits, terms, base, wide, groups }
}
/// The compiler can follow only so many parts that it finds no end to.
fn too_wide(n: usize) -> ! { eprintln!("{n} parts of the world have no box around them that the compiler can prove, and that is too many. Ground and water have none, which is fine. For the others, wrap each one, or a group, in `within(shape)` or `within_d(shape)` with a simple `block` or `egg` that surrounds it, or make several of them one part with `any`"); std::process::exit(1) }
/// Steepest slope seen at random points.
pub fn sampled(c: &Code, dom: f32) -> f32 {
    let (mut worst, mut s, mut o) = (0f32, 1u32, [0f32; 8]); let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s as f32 / u32::MAX as f32 * 2.0 - 1.0 };
    for n in 0..20000 { let r = dom * [1.0, 0.3, 0.1, 0.03][n % 4]; let q = [rnd() * r, rnd() * r * 0.3, rnd() * r]; let mut x = [[0f32; 8]; 3]; for k in 0..3 { for i in 0..8 { x[k][i] = q[k] + if i == 2 * k { 4e-3 } else if i == 2 * k + 1 { -4e-3 } else { 0.0 } } } unsafe { c.run(x.as_ptr() as _, o.as_mut_ptr(), std::ptr::null()) } let v = (0..3).map(|k| ((o[2 * k] - o[2 * k + 1]) / 8e-3).powi(2)).sum::<f32>().sqrt(); if v.is_finite() { worst = worst.max(v) } }
    worst
}
