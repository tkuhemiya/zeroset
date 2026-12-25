#![feature(portable_simd)]
mod facts; mod graph; mod jit; mod lang; mod plan; mod region; mod run;
use std::{sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed}, time::Instant};
#[derive(Clone, Copy)] struct Out(*mut f32); unsafe impl Sync for Out {} unsafe impl Send for Out {}
struct Pics(Vec<*const f32>); unsafe impl Sync for Pics {}

fn each_tile(threads: usize, n: usize, f: impl Fn(&mut dyn FnMut() -> Option<usize>) + Sync) { let next = AtomicUsize::new(0); std::thread::scope(|s| for _ in 0..threads { std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, || f(&mut || { let i = next.fetch_add(1, Relaxed); (i < n).then_some(i) })).unwrap(); }) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let opt = |k: &str, d: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned().unwrap_or(d.into());
    let (w, h) = { let s = opt("--size", "1920x1080"); let (x, y) = s.split_once('x').unwrap(); (x.parse::<usize>().unwrap(), y.parse::<usize>().unwrap()) };
    let threads: usize = opt("--threads", "0").parse().unwrap(); let threads = if threads == 0 { std::thread::available_parallelism().unwrap().get() } else { threads }; let runs: usize = opt("--runs", "1").parse().unwrap(); let quiet = a.iter().any(|x| x == "--quiet"); let far: f32 = opt("--world", "200").parse().unwrap();
    let args = (a[0].clone(), opt("--out", "out.png"), opt("--picture", "picture"), opt("--time", "0").parse::<f32>().unwrap());
    std::thread::Builder::new().stack_size(256 << 20).spawn(move || for i in 0..runs { if let Err(e) = draw(&args.0, &args.1, &args.2, args.3, (w, h), threads, quiet || i + 1 < runs, far) { eprintln!("{}", e.replace("line 1000", "library line ")); std::process::exit(1) } }).unwrap().join().unwrap();
}
fn draw(file: &str, out: &str, name: &str, time: f32, size: (usize, usize), threads: usize, quiet: bool, world: f32) -> Result<(), String> {
    let t0 = Instant::now(); let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let mut l = lang::Lang::new(size, time); l.load("lib.zs", include_str!("../scenes/lib.zs"))?; l.load(file, &std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?)?; l.run(name)?; let read = ms(t0);
    let t = Instant::now(); let shapes: Vec<plan::Shape> = (0..l.shapes.len()).map(|i| plan::terms(&mut l, i, world, threads)).collect(); let analyse = ms(t);
    let t = Instant::now(); let plans: Vec<plan::Plan> = (0..l.pics.len()).map(|k| { let r = l.pics[k].roots.clone(); plan::Plan::new(&mut l, &r) }).collect(); let planned = ms(t);
    if std::env::var("CHECK").is_ok() { for s in 0..l.shapes.len() { for (k, p) in l.g.parts(l.shapes[s].root).into_iter().enumerate() { let mut g = graph::G::default(); let r = g.copy(&l.g, &[p.1], true, |_, _| None)[0]; let t = &shapes[s].terms[k]; let near = std::array::from_fn(|a| (t.lo[a].max(-20.0) - 1.0, t.hi[a].min(20.0) + 1.0)); println!("part {k}: outside, too fast, tried: {:?}", region::check(&g, r, near)) } } return Ok(()) }
    if !quiet { println!("formula: {} operations, {} rays, {} pictures", l.g.ops.len(), l.traces.len(), l.pics.len());
        for (i, s) in shapes.iter().enumerate() { for b in &s.bends { println!("slot {} bends at most {:.3}", b.slot, b.most) } for p in &s.splits { println!("parts {:?} split at {} walls", p.parts, p.walls) } println!("shape {i}: {} parts; steepness {}\n  shared program: {} ops, region program: {} ops", s.terms.len(), s.terms.iter().map(|t| { let seen = plan::sampled(&t.code, 20.0); let side = |k: usize| if t.hi[k] - t.lo[k] > 1e8 { "endless".into() } else { format!("{:.1}", t.hi[k] - t.lo[k]) }; format!("\n  {}{:.2}{} (seen {seen:.2}), {} ops, box {} x {} x {}", if t.guide { "guide " } else if t.gate.is_some() { "gated " } else { "" }, t.steep, if t.proven { "" } else { " unproven" }, t.code.ops, side(0), side(1), side(2)) }).collect::<String>(), s.base.as_ref().map_or(0, |b| b.ops), s.wide.as_ref().map_or(0, |b| b.ops)) } }
    let mut store: Vec<Vec<f32>> = vec![]; let mut report = vec![]; let t_draw = Instant::now(); let each: [AtomicU64; 16] = std::array::from_fn(|_| AtomicU64::new(0)); let phase: [AtomicU64; 4] = Default::default(); let work: Vec<[AtomicU64; 2]> = (0..16).map(|_| Default::default()).collect();
    for (k, p) in plans.iter().enumerate() {
        let t = Instant::now(); let pic = &l.pics[k]; let (w, h) = (size.0.div_ceil(pic.shrink), size.1.div_ceil(pic.shrink)); let nc = pic.roots.len();
        let pics = Pics(store.iter().map(|v| v.as_ptr()).collect()); let mut img: Vec<Vec<f32>> = (0..nc).map(|_| vec![0.0; w * h]).collect(); let o: Vec<Out> = img.iter_mut().map(|v| Out(v.as_mut_ptr())).collect(); let sh = pic.shrink as f32;
        let (tx, ty) = (w.div_ceil(32), h.div_ceil(16));  let pics = &pics; let o = &o; let each = &each; let done = |w: &run::Worker| { for i in 0..4 { phase[i].fetch_add(w.time[i], Relaxed); } for i in 0..16 { work[i][0].fetch_add(w.steps[i], Relaxed); work[i][1].fetch_add(w.evals[i], Relaxed); each[i].fetch_add(w.each[i], Relaxed); } };
        each_tile(threads, tx * ty, |next| { let mut wk = run::Worker::new(p); while let Some(i) = next() { let (x0, y0) = (i % tx * 32, i / tx * 16);
            // groups of 4x2 pixels, eight of which make an 8x8 square
            let place = |q: usize, i: usize| { let (b, c) = (q / 8, q % 8); (x0 + b % 4 * 8 + c % 2 * 4 + i % 4, y0 + b / 4 * 8 + c / 2 * 2 + i / 4) };
            for q in 0..64 { for i in 0..8 { let (x, y) = place(q, i); wk.st[(q * p.slots) * 8 + i] = (x as f32 + 0.5) * sh; wk.st[(q * p.slots + 1) * 8 + i] = (y as f32 + 0.5) * sh } }
            run::batch(p, &shapes, &pics.0, &mut wk, 64);
            for q in 0..64 { for i in 0..8 { let (x, y) = place(q, i); if x < w && y < h { for (c, &r) in p.roots.iter().enumerate() { unsafe { *{ o[c] }.0.add(y * w + x) = wk.st[(q * p.slots + r) * 8 + i] } } } } } } done(&wk) });
        let first = ms(t); let t = Instant::now(); let mut redone = 0;
        if pic.smooth > 1 { // pixels that differ from a neighbour get more samples
            let col: Vec<usize> = pic.keys.iter().filter(|k| k.0.contains("color")).map(|k| k.1).collect(); let f = |v: f32| { let v = v.max(0.0); v / (1.0 + v) };
            let lists: Vec<std::sync::Mutex<Vec<u32>>> = (0..tx * ty).map(|_| Default::default()).collect(); let im = &img;
            each_tile(threads, tx * ty, |next| while let Some(i) = next() { let (x0, y0) = (i % tx * 32, i / tx * 16); let mut v = vec![]; for b in 0..8 { for j in 0..64 { let (x, y) = (x0 + b % 4 * 8 + j % 8, y0 + b / 4 * 8 + j / 8); if x >= w || y >= h { continue } let at = y * w + x;
                let far = |q: usize| col.iter().any(|&c| (f(im[c][at]) - f(im[c][q])).abs() > 0.05); if (x > 0 && far(at - 1)) || (x + 1 < w && far(at + 1)) || (y > 0 && far(at - w)) || (y + 1 < h && far(at + w)) { v.push(at as u32) } } } *lists[i].lock().unwrap() = v });
            redone = lists.iter().map(|l| l.lock().unwrap().len()).sum(); let sm = pic.smooth; let o: Vec<Out> = img.iter_mut().map(|v| Out(v.as_mut_ptr())).collect(); let o = &o;
            each_tile(threads, tx * ty, |next| { let mut wk = run::Worker::new(p); while let Some(i) = next() { let v = lists[i].lock().unwrap(); for part in v.chunks(512 / sm) { let n = part.len() * sm; let np = n.div_ceil(8);
                for q in 0..np * 8 { let (px, k) = (part[(q / sm).min(part.len() - 1)] as usize, q % sm); let (jx, jy) = ((k as f32 + 0.5) / sm as f32, ((k as f32 * 0.618_034 + 0.3).fract())); wk.st[(q / 8 * p.slots) * 8 + q % 8] = ((px % w) as f32 + jx) * sh; wk.st[(q / 8 * p.slots + 1) * 8 + q % 8] = ((px / w) as f32 + jy) * sh }
                run::batch(p, &shapes, &pics.0, &mut wk, np);
                for (j, &px) in part.iter().enumerate() { for (c, &r) in p.roots.iter().enumerate() { let g = |k: usize| { let q = j * sm + k; wk.st[(q / 8 * p.slots + r) * 8 + q % 8] }; let v = if col.contains(&c) { let m = (0..sm).map(|k| f(g(k))).sum::<f32>() / sm as f32; m / (1.0 - m).max(1e-4) } else { (0..sm).map(g).sum::<f32>() / sm as f32 }; unsafe { *{ o[c] }.0.add(px as usize) = v } } } } } done(&wk) }); }
        report.push(format!("picture {k}: {w}x{h}, {nc} values, {} stages, {} rays: {first:.1} ms{}", p.stages, p.rays.len(), if pic.smooth > 1 { format!(", smoothing {:.1} ms ({:.1}% of pixels)", ms(t), redone as f64 * 100.0 / (w * h) as f64) } else { String::new() })); store.extend(img); }
    let drawn = ms(t_draw); let last = l.pics.last().unwrap(); if last.roots.len() != 3 { return Err(format!("a picture must give three colours, this gives {} values", last.roots.len())) }
    let t = Instant::now(); let c = &store[last.base..]; let mut rgb = vec![0u8; size.0 * size.1 * 3]; for (i, p) in rgb.chunks_mut(3).enumerate() { for k in 0..3 { p[k] = (c[k][i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8 } }
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| e.to_string())?), size.0 as u32, size.1 as u32); e.set_color(png::ColorType::Rgb); e.set_compression(png::Compression::Fast); e.write_header().unwrap().write_image_data(&rgb).map_err(|e| e.to_string())?;
    if !quiet { for r in report { println!("{r}") } let cc: f64 = plans.iter().map(|p| p.compile_ns.load(Relaxed) as f64 / 1e6).sum(); let np: usize = plans.iter().map(|p| p.programs.load(Relaxed)).sum();
        println!("run program {read:.1} ms, analyse shapes {analyse:.1} ms, plan {planned:.1} ms, draw {drawn:.1} ms (includes compiling {np} programs, {cc:.1} ms of core time), save {:.1} ms", ms(t)); let f = |i: usize| phase[i].load(Relaxed) as f64 / phase.iter().map(|p| p.load(Relaxed)).sum::<u64>() as f64 * 100.0; println!("time: surfaces {:.0}%, other shading {:.0}%, ray groups {:.0}%, rays {:.0}%", f(0), f(1), f(2), f(3)); for (i, w) in work.iter().enumerate().filter(|w| w.1[0].load(Relaxed) > 0) { println!("ray {i}: {:.0}% of time, {:.1} million steps of 8, {:.1} million part evaluations", each[i].load(Relaxed) as f64 / phase.iter().map(|p| p.load(Relaxed)).sum::<u64>() as f64 * 100.0, w[0].load(Relaxed) as f64 / 1e6, w[1].load(Relaxed) as f64 / 1e6) } }
    Ok(())
}
