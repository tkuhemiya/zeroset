//! Stand-in garage. Hand-written proxy so the numbers have realistic density; not the real test world.
use crate::tape::*;

#[derive(Clone, Copy)]
pub struct Mat { pub c: [f32; 3], pub refl: f32, pub glow: f32 }
pub struct Scene {
    pub tape: Vec<Ins>, pub stat: Vec<Ins>, pub dynm: Vec<Ins>, pub moving: Vec<bool>, pub both: Vec<Ins>, pub prims: Vec<Prim>, pub mats: Vec<Mat>, pub glows: Vec<([f32; 3], [f32; 3])>,
    pub lo: [f32; 3], pub hi: [f32; 3], depth0: bool, cur: Mat, off: [f32; 3], yaw: f32,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Level { Light, Medium, Heavy }

fn rgb(h: u32) -> [f32; 3] { let f = |s: u32| { let v = ((h >> s) & 255) as f32 / 255.0; v * v }; [f(16), f(8), f(0)] }
fn rot_x(a: f32) -> [f32; 9] { let (s, c) = a.sin_cos(); [1., 0., 0., 0., c, s, 0., -s, c] }
fn rot_y(a: f32) -> [f32; 9] { let (s, c) = a.sin_cos(); [c, 0., -s, 0., 1., 0., s, 0., c] }
fn rot_z(a: f32) -> [f32; 9] { let (s, c) = a.sin_cos(); [c, s, 0., -s, c, 0., 0., 0., 1.] }
fn mul(a: [f32; 9], b: [f32; 9]) -> [f32; 9] {
    let mut o = [0.0; 9];
    for i in 0..3 { for j in 0..3 { for k in 0..3 { o[i * 3 + j] += a[i * 3 + k] * b[k * 3 + j]; } } }
    o
}
const I: [f32; 9] = [1., 0., 0., 0., 1., 0., 0., 0., 1.];

impl Scene {
    fn col(&mut self, h: u32) { self.cur = Mat { c: rgb(h), refl: 0.0, glow: 0.0 } }
    fn add(&mut self, kind: Kind, join: Join, k: f32, at: [f32; 3], m: [f32; 9], sz: [f32; 4]) {
        // object placement: yaw about object origin, then offset
        let (sn, cs) = self.yaw.sin_cos();
        let w = [at[0] * cs + at[2] * sn + self.off[0], at[1] + self.off[1], -at[0] * sn + at[2] * cs + self.off[2]];
        let m = if self.yaw != 0.0 { mul(m, rot_y(self.yaw)) } else { m };
        let join = if self.depth0 && join == Join::Min { self.depth0 = false; Join::Push } else { join };
        self.tape.push(Ins { kind, join, rot: m != I && kind != Kind::Sphere, prim: self.prims.len() as u16, k });
        self.prims.push(Prim { t: w, m, s: sz });
        self.mats.push(self.cur);
    }
    fn merge(&mut self, join: Join) { self.tape.push(Ins { kind: Kind::Merge, join, rot: false, prim: 0, k: 0.0 }) }
    fn bx(&mut self, at: [f32; 3], h: [f32; 3], r: f32) { self.add(Kind::Box, Join::Min, 0., at, I, [h[0] - r, h[1] - r, h[2] - r, r]) }
    fn cyl(&mut self, at: [f32; 3], r: f32, h: f32) { self.add(Kind::Cyl, Join::Min, 0., at, I, [r - 0.004, h - 0.004, 0., 0.004]) }
    fn cylm(&mut self, at: [f32; 3], r: f32, h: f32, m: [f32; 9]) { self.add(Kind::Cyl, Join::Min, 0., at, m, [r - 0.004, h - 0.004, 0., 0.004]) }
    fn sph(&mut self, at: [f32; 3], r: f32) { self.add(Kind::Sphere, Join::Min, 0., at, I, [0., 0., 0., r]) }
    fn cap(&mut self, at: [f32; 3], h: f32, r: f32, m: [f32; 9]) { self.add(Kind::Capsule, Join::Min, 0., at, m, [0., h, 0., r]) }
    fn tor(&mut self, at: [f32; 3], r: f32, w: f32, m: [f32; 9]) { self.add(Kind::Torus, Join::Min, 0., at, m, [r, 0., 0., w]) }

    fn bench(&mut self, t: f32, heavy: bool) {
        self.col(0xb98a5a);
        self.bx([0., 0.9, 0.], [1.1, 0.03, 0.38], 0.01);
        self.col(0x7c5a3a);
        for x in [-1.0, 1.0] { for z in [-0.3, 0.3] { self.bx([x, 0.44, z], [0.04, 0.44, 0.04], 0.005) } }
        self.bx([0., 0.25, 0.], [1.0, 0.02, 0.32], 0.005);
        // vise: solid block with a carved slot
        self.col(0x3f6f9f);
        self.add(Kind::Box, Join::Push, 0., [-0.85, 1.0, 0.2], I, [0.08, 0.06, 0.09, 0.01]);
        self.add(Kind::Box, Join::Sub, 0., [-0.85, 1.05, 0.2], I, [0.1, 0.05, 0.02, 0.0]);
        self.merge(Join::Min);
        self.col(0xb0b4b8);
        self.cylm([-0.85, 0.98, 0.36], 0.012, 0.1, rot_x(1.5708));
        self.cap([-0.85, 0.98, 0.45], 0.07, 0.007, rot_z(0.6));
        // monitor + keyboard
        self.col(0x24262b);
        self.bx([0.45, 1.28, -0.2], [0.3, 0.18, 0.015], 0.008);
        self.bx([0.45, 1.02, -0.2], [0.03, 0.09, 0.02], 0.004);
        self.bx([0.45, 0.94, -0.18], [0.12, 0.008, 0.08], 0.004);
        self.cur = Mat { c: rgb(0x4fd0e0), refl: if heavy { 0.15 } else { 0. }, glow: if heavy { 1.0 } else { 0.5 } };
        self.bx([0.45, 1.28, -0.186], [0.28, 0.16, 0.004], 0.001);
        self.col(0xd8d8d0);
        self.bx([0.45, 0.942, 0.05], [0.2, 0.01, 0.07], 0.004);
        self.col(0x55585f);
        for r in 0..4 { for c in 0..10 { self.bx([0.28 + c as f32 * 0.038, 0.957, 0.0 + r as f32 * 0.033], [0.015, 0.008, 0.013], 0.003) } }
        // circuit board
        self.col(0x1f8a4c);
        self.bx([-0.2, 0.938, 0.12], [0.14, 0.005, 0.1], 0.001);
        self.col(0x202020);
        for i in 0..4 { self.bx([-0.29 + i as f32 * 0.06, 0.95, 0.1], [0.018, 0.008, 0.018], 0.001) }
        self.col(0xc9a23a);
        for i in 0..8 { self.cyl([-0.31 + i as f32 * 0.032, 0.955, 0.18], 0.006, 0.014) }
        self.col(0xd04a3a);
        for i in 0..4 { self.cap([-0.28 + i as f32 * 0.05, 0.95, 0.05], 0.012, 0.005, rot_z(1.5708)) }
        // soldering iron, mug, lamp
        self.col(0xe8a030);
        self.cap([-0.48, 0.95, 0.2], 0.07, 0.014, mul(rot_x(1.5708), rot_y(0.5)));
        self.col(0xd05050);
        self.add(Kind::Cyl, Join::Push, 0., [0.88, 0.99, 0.1], I, [0.04, 0.05, 0., 0.004]);
        self.add(Kind::Cyl, Join::Sub, 0., [0.88, 1.01, 0.1], I, [0.034, 0.05, 0., 0.0]);
        self.merge(Join::Min);
        self.tor([0.935, 0.99, 0.1], 0.026, 0.006, rot_x(1.5708));
        self.col(0xe0c040);
        self.cyl([-0.6, 0.94, -0.2], 0.08, 0.01);
        self.cap([-0.6, 1.12, -0.2], 0.18, 0.01, rot_z(0.15));
        self.cap([-0.52, 1.36, -0.16], 0.14, 0.01, rot_z(-0.9));
        self.cylm([-0.41, 1.43, -0.12], 0.06, 0.04, rot_z(0.5));
        // pegboard with tools
        self.col(0xc8b088);
        self.bx([0., 1.95, -0.42], [1.1, 0.42, 0.01], 0.002);
        for i in 0..9 {
            let x = -0.95 + i as f32 * 0.235;
            self.col(0x9aa0a8);
            self.bx([x, 1.95, -0.39], [0.012, 0.12, 0.008], 0.003);
            if i % 3 == 0 { self.bx([x, 2.08, -0.385], [0.07, 0.022, 0.018], 0.004) }
            if i % 3 == 1 { self.tor([x, 2.09, -0.39], 0.024, 0.009, rot_x(1.5708)) }
            if i % 3 == 2 { self.cap([x, 2.08, -0.39], 0.05, 0.006, I) }
            self.col([0xd04a3a, 0x3f6f9f, 0xe0a030][i % 3]);
            self.cap([x, 1.82, -0.385], 0.05, 0.017, I);
        }
        // small parts drawers
        for r in 0..3 { for c in 0..5 {
            self.col([0x6a8caf, 0xaf6a5a, 0x7aa06a][(r + c) % 3]);
            self.bx([-0.95 + c as f32 * 0.1, 0.32 + r as f32 * 0.09, 0.1], [0.045, 0.04, 0.12], 0.004);
        } }
        // desk fan, spinning
        self.col(0x808890);
        self.cap([0.78, 1.05, -0.25], 0.1, 0.012, I);
        self.tor([0.78, 1.25, -0.22], 0.13, 0.006, rot_x(1.5708));
        self.col(0x70c0d8);
        for i in 0..4 { self.add(Kind::Box, Join::Min, 0., [0.78, 1.25, -0.22], rot_z(t * 9.0 + i as f32 * 0.7854), [0.11, 0.022, 0.003, 0.002]) }
    }

    fn car(&mut self, t: f32, heavy: bool) {
        let refl = if heavy { 0.25 } else { 0.0 };
        self.cur = Mat { c: rgb(0xc8402e), refl, glow: 0. };
        // smooth-blended body, wheel arches cut out
        self.add(Kind::Box, Join::Push, 0., [0., 0.62, 0.], I, [1.85, 0.16, 0.72, 0.1]);
        self.add(Kind::Box, Join::SMin, 0.15, [-0.15, 1.0, 0.], I, [0.85, 0.2, 0.56, 0.1]);
        self.add(Kind::Box, Join::SMin, 0.1, [1.75, 0.6, 0.], I, [0.12, 0.1, 0.66, 0.1]);
        for x in [-1.2, 1.2] { self.add(Kind::Cyl, Join::Sub, 0., [x, 0.38, 0.], rot_x(1.5708), [0.4, 1.2, 0., 0.]) }
        self.merge(Join::Min);
        self.cur = Mat { c: if heavy { [0.03, 0.05, 0.07] } else { rgb(0x506878) }, refl: if heavy { 0.6 } else { 0. }, glow: 0. };
        self.bx([-0.15, 1.05, 0.], [0.72, 0.14, 0.675], 0.03);
        self.add(Kind::Box, Join::Min, 0., [0.78, 1.05, 0.], rot_z(0.5), [0.02, 0.17, 0.5, 0.01]);
        for x in [-1.2, 1.2] { for z in [-0.72, 0.72] {
            self.col(0x1c1c20);
            self.tor([x, 0.34, z], 0.25, 0.09, rot_x(1.5708));
            self.cur = Mat { c: rgb(0xc8ccd0), refl: refl * 2.0, glow: 0. };
            self.cylm([x, 0.34, z], 0.17, 0.05, rot_x(1.5708));
            for i in 0..5 { self.add(Kind::Box, Join::Min, 0., [x, 0.34, z + z.signum() * 0.06], rot_z(i as f32 * 0.6283 + if heavy { t * 2.0 } else { 0. }), [0.16, 0.018, 0.01, 0.004]) }
        } }
        self.cur = Mat { c: rgb(0xd8dce0), refl: refl * 3.0, glow: 0. };
        self.bx([1.98, 0.48, 0.], [0.05, 0.06, 0.78], 0.03);
        self.bx([-1.98, 0.48, 0.], [0.05, 0.06, 0.78], 0.03);
        for z in [-0.55, 0.55] {
            self.cur = Mat { c: rgb(0xfff0c0), refl: 0., glow: if heavy { 1. } else { 0.3 } };
            self.sph([1.93, 0.68, z], 0.09);
            self.cur = Mat { c: rgb(0xd03020), refl: 0., glow: 0.2 };
            self.bx([-1.93, 0.72, z], [0.03, 0.05, 0.12], 0.01);
        }
        // engine bay parts, seen through a raised hood
        self.col(0x707880);
        for i in 0..4 { self.cyl([1.0 + i as f32 * 0.14, 0.93, -0.15], 0.05, 0.05) }
        self.cap([1.2, 0.94, 0.15], 0.25, 0.04, rot_z(1.5708));
        self.cur = Mat { c: rgb(0xc8402e), refl, glow: 0. };
        self.add(Kind::Box, Join::Min, 0., [1.05, 1.42, 0.], rot_z(0.9), [0.55, 0.012, 0.7, 0.01]);
    }

    fn machines(&mut self, t: f32) {
        // table saw
        self.off = [2.7, 0., 1.6]; self.yaw = 0.3;
        self.col(0x4a7a5a);
        self.bx([0., 0.4, 0.], [0.35, 0.4, 0.3], 0.02);
        self.col(0xa8adb2);
        self.bx([0., 0.84, 0.], [0.55, 0.03, 0.42], 0.006);
        self.add(Kind::Cyl, Join::Min, 0., [0., 0.87, 0.], mul(rot_y(0.), rot_x(1.5708)), [0.13, 0.002, 0., 0.001]);
        self.col(0xd04a3a);
        self.bx([0.3, 0.9, 0.], [0.02, 0.04, 0.42], 0.004);
        // drill press
        self.off = [3.3, 0., -0.4]; self.yaw = -1.2;
        self.col(0x3f6f9f);
        self.bx([0., 0.04, 0.], [0.2, 0.04, 0.28], 0.01);
        self.cyl([0., 0.85, -0.12], 0.04, 0.85);
        self.bx([0., 1.55, 0.05], [0.11, 0.14, 0.26], 0.04);
        self.bx([0., 0.95, 0.08], [0.16, 0.015, 0.16], 0.004);
        self.col(0xc0c4c8);
        self.cyl([0., 1.32, 0.15], 0.03, 0.1);
        self.cyl([0., 1.18, 0.15], 0.006, 0.07);
        for i in 0..3 { self.cap([0.14, 1.5, 0.12], 0.11, 0.008, rot_x(i as f32 * 1.047 + t)) }
        // band saw for steel
        self.off = [-3.3, 0., 1.4]; self.yaw = 1.4;
        self.col(0x707a40);
        self.bx([0., 0.35, 0.], [0.45, 0.35, 0.2], 0.02);
        self.add(Kind::Box, Join::Min, 0., [0., 0.98, 0.], rot_z(0.35), [0.5, 0.05, 0.06, 0.02]);
        self.add(Kind::Cyl, Join::Min, 0., [-0.4, 0.9, 0.], rot_x(1.5708), [0.17, 0.05, 0., 0.01]);
        self.add(Kind::Cyl, Join::Min, 0., [0.4, 1.12, 0.], rot_x(1.5708), [0.17, 0.05, 0., 0.01]);
        self.col(0x9a9ea4);
        for i in 0..5 { self.bx([0.1 * i as f32 - 0.2, 0.75, 0.0], [0.02, 0.02, 0.5], 0.002) }
        // welder and gas bottle
        self.off = [-3.4, 0., 0.2]; self.yaw = 0.8;
        self.col(0xe07a20);
        self.bx([0., 0.35, 0.], [0.16, 0.25, 0.28], 0.03);
        self.col(0x3a8a6a);
        self.cap([0., 0.65, -0.45], 0.45, 0.11, I);
        self.col(0x202020);
        for i in 0..4 { self.tor([0.2, 0.3 + i as f32 * 0.025, 0.1], 0.12, 0.012, I) }
        self.off = [0.; 3]; self.yaw = 0.;
    }

    fn clutter(&mut self) {
        // shelving with boxes, tins and tyres
        for (sx, sz, yaw) in [(-3.6f32, -1.6f32, 1.5708f32), (3.65, -1.9, 1.5708), (-1.6, -2.7, 0.0)] {
            self.off = [sx, 0., sz]; self.yaw = yaw;
            self.col(0x8a9098);
            for x in [-0.7, 0.7] { for z in [-0.18, 0.18] { self.bx([x, 1.0, z], [0.015, 1.0, 0.015], 0.002) } }
            for l in 0..4 {
                let y = 0.2 + l as f32 * 0.55;
                self.col(0xa0a4a8);
                self.bx([0., y, 0.], [0.72, 0.012, 0.2], 0.002);
                for i in 0..7 {
                    let h = ((i * 37 + l * 17 + (sx * 10.0) as i32 as usize % 7) % 10) as f32 * 0.012;
                    self.col([0xd0a060, 0x6a8caf, 0xb85c4a, 0x7aa06a, 0xd8d0b8, 0x8a6aa8][(i * 5 + l) % 6]);
                    let x = -0.58 + i as f32 * 0.195;
                    if (i + l) % 3 == 0 { self.cyl([x, y + 0.1 + h * 0.5, 0.], 0.07, 0.088 + h * 0.5) } else { self.bx([x, y + 0.1 + h * 0.5, 0.], [0.075, 0.088 + h * 0.5, 0.12], 0.006) }
                }
            }
        }
        self.off = [0.; 3]; self.yaw = 0.;
        self.col(0x202024);
        for i in 0..4 { self.tor([-3.2, 0.1 + i as f32 * 0.19, 2.4], 0.24, 0.09, I) }
        // tool chest
        self.col(0xb82c2c);
        self.bx([2.2, 0.5, -2.65], [0.4, 0.5, 0.25], 0.02);
        self.col(0xd0d4d8);
        for i in 0..6 { self.bx([2.2, 0.16 + i as f32 * 0.14, -2.39], [0.3, 0.012, 0.012], 0.004) }
        // timber stack
        for i in 0..8 { self.col([0xc89a64, 0xb98a5a][i % 2]); self.bx([3.0 + (i % 4) as f32 * 0.11, 0.06 + (i / 4) as f32 * 0.09, 2.6], [0.05, 0.04, 0.9], 0.004) }
        // ceiling pipes and strip lights
        self.col(0x8a9098);
        for i in 0..3 { self.cap([0., 2.8, -2.2 + i as f32 * 0.15], 3.9, 0.03, rot_z(1.5708)) }
        self.cur = Mat { c: rgb(0xffffff), refl: 0., glow: 1.0 };
        for x in [-1.5, 1.5] { self.bx([x, 2.9, 0.4], [0.7, 0.03, 0.06], 0.01) }
    }

    /// Scene at `t`, with top-level shapes that differ between two times split out as moving.
    pub fn build(level: Level, t: f32) -> Scene {
        let (mut s, o) = (Self::raw(level, t), Self::raw(level, t + 0.0137));
        let mut depth = 0;
        for i in &s.tape {
            let top = depth == 1 && i.join == Join::Min && i.kind != Kind::Merge;
            if i.kind == Kind::Merge { depth -= 1 }
            if matches!(i.join, Join::Push) { depth += 1 }
            let (a, b) = (&s.prims[i.prim as usize], &o.prims[i.prim as usize]);
            s.moving.push(a.m != b.m || a.t != b.t);
            if top && (a.m != b.m || a.t != b.t) { s.dynm.push(*i) } else { s.stat.push(*i) }
        }
        s.both = s.stat.iter().chain(&s.dynm).copied().collect();
        if let Some(f) = s.dynm.first_mut() { f.join = Join::Push }
        s
    }
    fn raw(level: Level, t: f32) -> Scene {
        let heavy = level == Level::Heavy;
        let mut s = Scene { tape: vec![], stat: vec![], dynm: vec![], moving: vec![], both: vec![], prims: vec![], mats: vec![], glows: vec![], lo: [-4.2, -0.2, -3.2], hi: [4.2, 3.2, 3.7],
            depth0: true, cur: Mat { c: [0.; 3], refl: 0., glow: 0. }, off: [0.; 3], yaw: 0. };
        s.col(0x9a9a94); s.bx([0., -0.1, 0.], [4.2, 0.1, 3.7], 0.);
        s.col(0xc9c2b0); s.bx([0., 1.5, -3.1], [4.2, 1.7, 0.1], 0.);
        if level == Level::Light {
            s.off = [0., 0., -2.55]; s.bench(t, heavy); s.off = [0.; 3];
            s.glows.push(([-0.38, 1.4, -2.6], [0.5, 0.4, 0.2]));
        } else {
            s.col(0xb8bcae); s.bx([-4.1, 1.5, 0.], [0.1, 1.7, 3.7], 0.); s.bx([4.1, 1.5, 0.], [0.1, 1.7, 3.7], 0.);
            s.off = [0.4, 0., -2.55]; s.bench(t, heavy);
            s.off = [-0.2, 0.0, 0.6]; s.yaw = 0.25; s.car(t, heavy); s.yaw = 0.;
            s.machines(t); s.clutter();
            for g in [([0.85, 1.3, -2.6], [0.1, 0.35, 0.4]), ([1.6, 0.7, 0.9], [0.4, 0.35, 0.2]), ([-1.5, 2.7, 0.4], [0.5, 0.5, 0.45]), ([1.5, 2.7, 0.4], [0.5, 0.5, 0.45])] { s.glows.push(g) }
        }
        s
    }
}
