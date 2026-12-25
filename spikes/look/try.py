#!/usr/bin/env python3
"""Change a scene, draw it, and see the result as a picture and as facts.

  try.py scenes/robot.zs --shape 1200x800 --out DIR  your own design. Each try is shown beside the one before. Later just try.py scenes/robot.zs
  try.py scenes/barn.zs --ref ref.webp --out DIR     only if there is a picture to match: each try is shown beside it, with outlines
  try.py scenes/barn.zs --note "..." --edit <<'END'  change the scene first, then draw. Two kinds of change, mixed freely:
      name = ...                                       a whole definition replaces the one with that name, or is added
      old text ==> new text                            the old text must be in the scene exactly once
      several old lines, then a line with only ==>, then the new lines. A blank line ends it
      END
  --undo                   put the scene back to before the last --edit
  --see [x,y ...]          what the camera sees and doesn't, as text, and where to move it. With pixels: everything behind them
  --set name=value ...     use another value for one of the scene's definitions, this time only
  --list [name ...]        every named thing: how much of it is seen, what hides it, where it is on screen and in the world, its colour
  --at 200,600 roof        what is at a pixel (or on a thing): its place, colour, light values, and what blocks each light ray
  --zoom 640,130,1070,340  a closer look at one area (reference pixels), or at a thing by name: --zoom goose
  --fit 640,700=1.2,0.3,0.8 ...   solves the camera: at least 4 reference pixels and the points of your model (x,y,z) that belong there, best spread out in depth
  --views from_left ...    the main picture and others in one sheet: other cameras, or other versions of an idea
  --picture beam           use another definition as the picture
  --times 0 0.5 1          the scene at several moments in one sheet (`time` in the scene)
  --pick 100,200 500,600   only the reference's colours at these points
"""
import argparse, collections, hashlib, json, os, re, signal, subprocess, sys, time
from PIL import Image, ImageDraw, ImageFilter
import numpy as np
signal.signal(signal.SIGPIPE, signal.SIG_DFL)  # so `| head` ends this quietly
here = os.path.dirname(os.path.abspath(__file__)); a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
a.add_argument('scene'); a.add_argument('--ref'); a.add_argument('--out'); a.add_argument('--edit', action='store_true'); a.add_argument('--undo', action='store_true'); a.add_argument('--list', nargs='*'); a.add_argument('--at', nargs='+'); a.add_argument('--see', nargs='*'); a.add_argument('--set', nargs='+', default=[])
a.add_argument('--picture', default='picture'); a.add_argument('--zoom'); a.add_argument('--views', nargs='+'); a.add_argument('--pick', nargs='+', default=[]); a.add_argument('--height', type=int, default=750); a.add_argument('--note', default=''); a.add_argument('--times', nargs='+'); a.add_argument('--shape'); a.add_argument('--overlay', action='store_true', help=argparse.SUPPRESS); a.add_argument('--fit', nargs='+')
o = a.parse_args(); mind = os.path.join(here, 'target/try.json'); kept = json.load(open(mind)) if os.path.exists(mind) else {}; mine = kept.setdefault(os.path.abspath(o.scene), {})
if o.shape and not o.ref: mine.pop('ref', None)  # back to a design of your own
for k in ('ref', 'out', 'shape'):
    if getattr(o, k): setattr(o, k, getattr(o, k) if k == 'shape' else os.path.abspath(getattr(o, k)))
    if getattr(o, k) and not (k == 'out' and k in mine and (o.zoom or o.picture != 'picture')): mine[k] = getattr(o, k)  # a closer look somewhere else doesn't move the tries
    setattr(o, k, getattr(o, k) or mine.get(k))
if o.pick and not o.ref: sys.exit('There is no reference to pick from. Name it once: --ref picture.png')
o.out = o.out or os.path.join(here, 'target/tries'); json.dump(kept, open(mind, 'w'), indent=1)
ref = Image.open(o.ref).convert('RGB') if o.ref else None; W, H = ref.size if ref else map(int, (o.shape or '1000x1000').split('x')); os.makedirs(o.out, exist_ok=True); back = os.path.join(o.out, 'before-edit.zs')
colour = lambda im, x, y, r=2: (lambda c: f'[{c[0]:.2f}, {c[1]:.2f}, {c[2]:.2f}]')(np.asarray(im.crop((x - r, y - r, x + r + 1, y + r + 1)), float).mean((0, 1)) / 255)
if o.pick:
    for p in o.pick: x, y = map(int, p.split(',')); print(f'{x},{y}: {colour(ref, x, y)}')
    sys.exit()

# ---- changing the scene
def change(text, asked):
    """Applies every change or none. A definition starts at the left edge and runs until the next thing that does."""
    said, wrong, block = [], [], []; blocks = []; start = re.compile(r'([A-Za-z_]\w*) *=(?!=)')
    lines = asked.split('\n'); rest = []; i = 0
    while i < len(lines):  # a swap of several lines: from the last blank line to ==>, and on to the next blank line
        if not lines[i].strip().startswith('==>'): rest.append(lines[i]); i += 1; continue
        old = []
        while rest and rest[-1].strip() and '==>' not in rest[-1]: old.insert(0, rest.pop())
        new = [lines[i].strip()[3:].strip()] if lines[i].strip() != '==>' else []; i += 1
        while i < len(lines) and lines[i].strip() and '==>' not in lines[i]: new.append(lines[i]); i += 1
        blocks.append(('swap', ('\n'.join(old), '\n'.join(new))))
    for l in rest:
        if '==>' in l: blocks.append(('swap', tuple(s.strip() for s in l.split('==>', 1)))); block = None
        elif start.match(l): block = [l]; blocks.append((start.match(l).group(1), block))
        elif block is not None and blocks and (l.startswith((' ', '\t', ')', ']', '}', '|')) or not l.strip()): block.append(l)
        elif l.startswith('#') or not l.strip(): block = None
        else: wrong.append(f'line {asked[:asked.find(l)].count(chr(10)) + 1} is not a definition and not `old ==> new`: {l[:80]}')
    for name, b in blocks:
        if name == 'swap':
            old, new = b; n = text.count(old) if old.strip() else 0
            if not old.strip(): wrong.append(f'nothing before ==> to look for: {new[:80]}'); continue
            if n != 1: wrong.append(f'the scene has this {n} times, not once: {old[:90]}'); continue
            home = [m.group(1) for l in text[:text.find(old) + len(old)].split('\n') if (m := start.match(l))]; text = text.replace(old, new); said.append('a part of ' + home[-1] if home else 'a part'); continue
        new = '\n'.join(b).rstrip(); lines = text.split('\n'); at = [i for i, l in enumerate(lines) if start.match(l) and start.match(l).group(1) == name]
        if not at: text = text.rstrip('\n') + '\n' + new + '\n'; said.append(name + ' (new)'); continue
        end = at[0] + 1; last = end
        while end < len(lines) and (lines[end].startswith((' ', '\t', ')', ']', '}', '|')) or not lines[end].strip()): end += 1; last = end if lines[end - 1].strip() else last
        text = '\n'.join(lines[:at[0]] + [new] + lines[last:]); said.append(name)
    return text, said, wrong
if o.undo:
    if not os.path.exists(back): sys.exit('There is no edit to undo.')
    now = open(o.scene).read(); open(o.scene, 'w').write(open(back).read()); open(back, 'w').write(now); print('Undone. --undo again brings the edit back.')
if o.edit:
    now = open(o.scene).read(); new, said, wrong = change(now, sys.stdin.read())
    if wrong: sys.exit('NOTHING CHANGED\n' + '\n'.join(wrong))
    if new == now: sys.exit('NOTHING CHANGED: the scene already says exactly this')
    open(back, 'w').write(now); open(o.scene, 'w').write(new); print('changed ' + ', '.join(said))

# ---- running the engine
exe = os.path.join(here, 'target/release/look-spike'); raw = os.path.join(o.out, 'raw.png'); size = lambda h: (round(W * h / H), h)
def run(*more, size, out=None): return subprocess.Popen([exe, o.scene, '--size', f'{size[0]}x{size[1]}', '--quiet', *(x for s in o.set for x in ('--set', s)), *(['--out', out] if out else []), *more], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
def wait(p, what=''):
    try: said, wrong = p.communicate(timeout=120)
    except subprocess.TimeoutExpired: p.kill(); sys.exit('STOPPED: over 2 minutes. Something in the scene is far too costly.')
    if p.returncode: sys.exit(f'DID NOT DRAW {what}\n' + wrong.strip()[-1500:])
    if 'note:' in wrong: print(wrong.strip())
    return said
def facts(what, h=750): return json.loads(wait(run('--picture', o.picture, '--ask', what, size=size(h))))
def under(things, k): return [i for i in range(len(things)) if k in chain(things, i)]
def chain(things, i):
    r = [i]
    while things[r[-1]]['up'] is not None: r.append(things[r[-1]]['up'])
    return r
def find(things, name):
    got = [i for i, t in enumerate(things) if t['name'] == name] or [i for i, t in enumerate(things) if re.sub(r' \d+$', '', t['name']) == name]
    if not got: sys.exit(f'Nothing in the 3D world is called `{name}`. There is: ' + ', '.join(sorted({re.sub(r" \d+$", "", t["name"]) for t in things})))
    return got
def trouble(t):
    if t['hole'] or not t['points'] or t['seen'] is None: return None
    if t['cut'] and .03 <= t['cut'][1] < .97 and t['cut'][0] != 'the world': return f"{t['cut'][1]:.0%} of it is cut away by `{t['cut'][0]}`"
    if t['in_view'] < .05: return 'outside the picture'
    if t['seen'] < .1: return 'hidden' + (' behind ' + ' and '.join(b[0] for b in t['blocked']) if t['blocked'] else '')
def box(t, k):  # on screen, in reference pixels
    return [round(v * k) for v in t['screen']] if t['screen'] else None

if o.see is not None: print(wait(run('--picture', o.picture, '--see', *([';'.join(o.see)] if o.see else []), size=(W, H)))); sys.exit()
if o.at:
    j = facts('all'); k = W / j['size'][0]; T = j['things']; gw, gh = j['grid']; spots = []
    for p in o.at:
        if re.fullmatch(r'\d+,\d+', p): spots.append((p, *map(int, p.split(',')))); continue
        for i in find(T, p)[:4]:
            mine_ = set(under(T, i)); c = [(n % gw, n // gw) for n, v in enumerate(j['ids']) if v in mine_]
            if not c: print(f"{T[i]['name']}: not seen. {trouble(T[i]) or 'Too small, or something is in front'}"); continue
            m = np.median(np.array(c), 0); x, y = min(c, key=lambda q: (q[0] - m[0]) ** 2 + (q[1] - m[1]) ** 2); spots.append((T[i]['name'], round((x + .5) * j['step'] * k), round((y + .5) * j['step'] * k)))
    whole = os.path.join(o.out, 'at.png'); d = run('--picture', o.picture, size=size(750), out=whole)
    if not spots: wait(d); sys.exit()
    q = facts(';'.join(f'{x / k},{y / k}' for _, x, y in spots)); wait(d); im = Image.open(whole).convert('RGB').resize((W, H)); num = lambda v: '[' + ', '.join(f'{x:.2f}' for x in v) + ']' if len(v) > 1 else f'{v[0]:.3g}'
    for (name, x, y), p in zip(spots, q['points']):
        print(f"{x},{y}: " + (f"{p['thing'] or 'an unnamed part'}\n  {p['t']:.1f} away, at {num(p['at'])}, facing {num(p['facing'])}" if p['hit'] else 'nothing but sky') + f"\n  drawn {colour(im, x, y)}" + (f", reference {colour(ref, x, y)}" if ref else ''))
        for r in p['rays']: print(f"  ray `{r['name']}`: " + (f"BLOCKED after {r['t']:.2f} of {r['far']:.2f} by {r['thing'].split(' > ')[-1] or 'something'}" if r['hit'] else f"clear for {r['far']:.2f}" + (f", closeness {r['near']:.2f}" if r['near'] < .995 else '')))
        if p['values']: print('  ' + ', '.join(f'{n} {num(v)}' for n, v in p['values']))
    sys.exit()
if o.list is not None:
    d = run('--picture', o.picture, size=size(750), out=raw); j = facts('all'); wait(d); T = j['things']; k = W / j['size'][0]; ids = np.array(j['ids']).reshape(j['grid'][::-1]); im = np.asarray(Image.open(raw).convert('RGB').resize(tuple(j['grid']), Image.BOX), float) / 255
    keep = set(range(len(T))) if not o.list else {q for n in o.list for i in find(T, n) for q in under(T, i)}
    print('thing (indented: inside the one above): share of it seen; box on screen x, y; box in the world x, y, z; share of picture; colour as drawn; how far that is from what is around it (under 0.1 is hard to see); work (operations)')
    for i, t in enumerate(T):
        if i not in keep or (t['hole'] and not o.list): continue
        m = np.isin(ids, under(T, i)); c = im[m].mean(0) if m.any() else None; e = np.pad(m, 1); e = (e[:-2, 1:-1] | e[2:, 1:-1] | e[1:-1, :-2] | e[1:-1, 2:]) & ~m; out = f"; stands out {np.abs(c - im[e].mean(0)).mean():.2f}" if m.any() and e.any() else ''; b = box(t, k); span = lambda a: f"{'..' if t['lo'][a] is None else round(t['lo'][a], 1)} to {'..' if t['hi'][a] is None else round(t['hi'][a], 1)}"
        line = '  ' * t['depth'] + t['name'] + ': ' + ('a hole' if t['hole'] else f"{t['seen']:.0%} seen" if t['points'] else 'endless' if None in t['lo'] + t['hi'] else 'very thin')
        if b: line += f"; x {b[0]} to {b[2]}, y {b[1]} to {b[3]} ({(b[3] - b[1]) / H:.0%} of the height)"
        line += f"; world {span(0)}, {span(1)}, {span(2)}" + (f"; {m.mean():.1%}; [{c[0]:.2f}, {c[1]:.2f}, {c[2]:.2f}]{out}" if c is not None else '') + f"; {t['ops']}"
        print(line + (f"  <- {trouble(t)}" if trouble(t) else ''))
    sys.exit()

t = time.time()
def lines_of(im):  # where colours change, 0 to 1
    v = np.asarray(im.convert('RGB').filter(ImageFilter.GaussianBlur(max(im.height, 600) / 900)), float); e = np.zeros(v.shape[:2])
    e[1:-1, 1:-1] = np.maximum(np.abs(v[1:-1, 2:] - v[1:-1, :-2]).max(2), np.abs(v[2:, 1:-1] - v[:-2, 1:-1]).max(2)); return np.clip(e / 35 - .3, 0, 1)[..., None]
if o.fit:
    # the library's camera(from, to, zoom): a pixel is the middle plus zoom * height / 2 * (side, up) / depth
    pts = [([float(v) for v in q.split('=')[1].split(',')], [float(v) for v in q.split('=')[0].split(',')]) for q in o.fit]; X = np.array([q[0] for q in pts]); Y = np.array([q[1] for q in pts])
    if len(pts) < 4: sys.exit('Give at least 4 points, not all in one plane')
    mid = X.mean(0); unit = lambda v: v / max(np.linalg.norm(v), 1e-9)
    def eye(c): d = np.exp(c[2]); return mid + d * np.array([np.cos(c[1]) * np.cos(c[0]), np.sin(c[1]), np.cos(c[1]) * np.sin(c[0])]), mid + [c[4] * -np.sin(c[0]), c[5], c[4] * np.cos(c[0])], np.exp(c[3])
    def seen(c):
        f, to, zoom = eye(c); w = unit(to - f); u = unit(np.cross(w, [0, 1, 0])); v = np.cross(u, w); q = X - f; z = np.maximum(q @ w, 1e-3); return np.stack([W / 2 + zoom * H / 2 * (q @ u) / z, H / 2 - zoom * H / 2 * (q @ v) / z], 1)
    size_ = max(np.ptp(X, 0).max(), 1e-3); best = None
    for turn_ in np.arange(0, 2 * np.pi, np.pi / 6):
        for lift in (.1, .5):
            for far in (2.5, 8):
                c = np.array([turn_, lift, np.log(size_ * far), np.log(far * 1.2), 0, 0]); err = lambda c: np.append((seen(c) - Y).ravel(), [max(c[1] - 1.45, 0) * 1e3, max(c[2] - np.log(size_ * 30), 0) * 1e2]); e = err(c); damp = 1.
                for _ in range(80):
                    J = np.stack([(err(c + 1e-5 * k) - e) / 1e-5 for k in np.eye(6)], 1); A = J.T @ J; step = np.linalg.lstsq(A + damp * np.diag(np.diag(A) + 1e-6), -J.T @ e, rcond=None)[0]; n_ = c + np.clip(step, -.5, .5); en = err(n_)
                    if en @ en < e @ e: c, e, damp = n_, en, damp * .4
                    else: damp *= 4
                    if damp > 1e9: break
                if best is None or e @ e < best[0]: best = (e @ e, c)
    f, to, zoom = eye(best[1]); num = lambda v: '[' + ', '.join(f'{x:.3g}' for x in v) + ']'; off = np.linalg.norm(seen(best[1]) - Y, axis=1)
    print(f'camera({num(f)}, {num(to)}, {zoom:.3g})\npixels off at each point: ' + ', '.join(f'{v:.0f}' for v in off))
    if off.max() > 15: print(f'The worst is {o.fit[int(off.argmax())]}: that point of the model is probably in the wrong place, so move the part, not the camera. A drawing need not have an exact camera')
    sys.exit()
if o.views or o.times:
    ims = []; tall = (round(700 * W / H), 700) if W <= H else (700, round(700 * H / W)); shots = [(o.picture, t_) for t_ in o.times] if o.times else [(v, '0') for v in [o.picture] + o.views]
    for v, t_ in shots: wait(run('--picture', v, '--time', t_, size=tall, out=raw), v); ims.append(Image.open(raw).convert('RGB'))
    sheet = Image.new('RGB', ((tall[0] + 10) * min(len(ims), 3), (tall[1] + 10) * -(-len(ims) // 3)), 'white')
    for i, im in enumerate(ims): sheet.paste(im, ((tall[0] + 10) * (i % 3), (tall[1] + 10) * (i // 3)))
    sheet.save(os.path.join(o.out, 'times.png' if o.times else 'views.png')); print(f"drew {len(ims)} views in {(time.time() - t) * 1000:.0f} ms. Look at {os.path.join(o.out, 'times.png' if o.times else 'views.png')}"); sys.exit()
area = (0, 0, W, H)
if o.zoom and re.fullmatch(r'\d+(,\d+){3}', o.zoom): area = tuple(map(int, o.zoom.split(',')))
elif o.zoom:
    j = facts('all'); b = [box(j['things'][i], W / j['size'][0]) for i in find(j['things'], o.zoom)]; b = [x for x in b if x]
    if not b: sys.exit(f'{o.zoom} is endless or not in front of the camera, so there is nothing to zoom to')
    b = (min(x[0] for x in b), min(x[1] for x in b), max(x[2] for x in b), max(x[3] for x in b)); m = max(b[2] - b[0], b[3] - b[1], 60) // 5; area = (max(b[0] - m, 0), max(b[1] - m, 0), min(b[2] + m, W), min(b[3] + m, H))
    if area[2] - area[0] < 20 or area[3] - area[1] < 20: sys.exit(f'{o.zoom} is outside the picture')
h = H if o.zoom else o.height; w = round(W * h / H); draw = run('--picture', o.picture, size=(w, h), out=raw); look = o.picture == 'picture' and not o.zoom; ask = run('--picture', o.picture, '--ask', 'all', size=size(750)) if look else None
wait(draw); took = time.time() - t
log = os.path.join(o.out, 'log.tsv'); mark = hashlib.md5(open(o.scene, 'rb').read()).hexdigest(); closer = bool(o.zoom) or o.picture != 'picture' or mine.get('drawn') == mark and os.path.exists(log); mine['drawn'] = mine.get('drawn') if closer else mark; json.dump(kept, open(mind, 'w'), indent=1); n = (sum(1 for l in open(log) if l.split('\t')[4:6] == ['picture', '']) if os.path.exists(log) else 0) + (not closer)  # a closer look isn't a new try
ours = Image.open(raw).convert('RGB').resize((W, H), Image.LANCZOS); small = (W // 10, H // 10)
d = np.abs(np.asarray(ref.resize(small, Image.BOX), float) - np.asarray(ours.resize(small, Image.BOX), float)).mean(2) / 255 if ref else np.zeros(1)
open(log, 'a').write(f'{n}\t{time.time():.0f}\t{took * 1000:.0f}\t{d.mean() * 100:.3f}\t{o.picture}\t{o.zoom or ("again" if closer and look else "")}\t{o.note}\n')
last = os.path.join(o.out, 'whole.png'); old = Image.open(last).convert('RGB') if not ref and not closer and os.path.exists(last) else None; old = old if old and old.size == (W, H) else None
if not o.zoom:  # leave out empty surroundings, so the subject fills the sheet
    m = lines_of(ours)[..., 0] > .5
    if ref or old: m |= lines_of(ref or old)[..., 0] > .5
    ys, xs = np.nonzero(m)
    if len(xs): e = max(W, H) // 30; c = (max(xs.min() - e, 0), max(ys.min() - e, 0), min(xs.max() + e, W), min(ys.max() + e, H)); area = c if (c[2] - c[0]) * (c[3] - c[1]) < .7 * W * H else area
A, B = (ref or old or ours).crop(area), ours.crop(area); two = bool(ref); pair = two or bool(old); s = min(900 / A.height, (560 if two else 800 if old else 1200) / A.width); big = (round(A.width * s), round(A.height * s)); both = Image.new('RGB', (big[0] * (1 + pair + two) + 10 * (pair + two), big[1] + 22), 'white')
both.paste(A.resize(big, Image.LANCZOS), (0, 22)); right = (big[0] + 10) * pair; both.paste(B.resize(big, Image.LANCZOS), (right, 22)); g = ImageDraw.Draw(both)
if two: page = np.full((big[1], big[0], 3), 255.) - lines_of(A.resize(big, Image.LANCZOS)) * [0, 210, 210] - lines_of(B.resize(big, Image.LANCZOS)) * [210, 130, 0]; both.paste(Image.fromarray(np.clip(page, 0, 255).astype('uint8')), (2 * right, 22)); g.text((2 * right + 4, 5), 'OUTLINES: red reference, blue ours', 'black')
pair and g.text((4, 5), 'REFERENCE' if two else 'BEFORE', 'black'); g.text((right + 4, 5), f'OURS, try {n}' if two else f'NOW, try {n}', 'black')
step = next(k for k in (5, 10, 20, 25, 50, 100, 200) if (area[2] - area[0]) / k <= 9 or k == 200)  # rulers, in reference pixels
for left in {0, right, 2 * right * two}:
    for v in range(-(-area[0] // step) * step, area[2], step): x = left + (v - area[0]) * s; g.line((x, 22, x, 30), 'white'); g.text((x + 2, 22), str(v), 'white', stroke_width=1, stroke_fill='black')
    for v in range(-(-area[1] // step) * step, area[3], step): y = 22 + (v - area[1]) * s; g.line((left, y, left + 8, y), 'white'); g.text((left + 2, y), str(v), 'white', stroke_width=1, stroke_fill='black')
f = os.path.join(o.out, f'try-{n:04}{"-closer" if closer else ""}.png'); both.save(f); both.save(os.path.join(o.out, 'latest.png'))
print(f'try {n}: drew {w}x{h} in {took * 1000:.0f} ms. Look at {f}' + ('' if ref or closer else f' (before and now, around what changed). The whole picture: {last}'))
if look:
    if not closer or ref: ours.save(last)
    if ref:
        print(f'average difference from the reference {d.mean() * 100:.2f}%'); ch, cw = -(-d.shape[0] // 8), -(-d.shape[1] // 8)
        cells = sorted(((d[y:y + ch, x:x + cw].mean(), x * 10, y * 10) for y in range(0, d.shape[0], ch) for x in range(0, d.shape[1], cw)), reverse=True)[:3]
        print('  furthest off: ' + '; '.join(f'--zoom {x},{y},{min(x + cw * 10, W)},{min(y + ch * 10, H)} by {v:.0%}' for v, x, y in cells))
    # what a picture doesn't tell: things that are there but can't be seen. Only what is new since the last try
    said, _ = ask.communicate(); T = json.loads(said)['things'] if ask.returncode == 0 else []; now = {}
    for i, q in enumerate(T):
        w_ = trouble(q)
        if w_ and not any(T[u]['name'] in now for u in chain(T, i)[1:]): now[q['name']] = w_
    was = mine.get('trouble', {}); kind = lambda s: re.sub(r'\d+%', '', s or ''); new = {k: v for k, v in now.items() if kind(was.get(k)) != kind(v)}; mine['trouble'] = now; json.dump(kept, open(mind, 'w'), indent=1)
    size_of = {q['name']: q['ops'] for q in T}; new = dict(sorted(new.items(), key=lambda x: -size_of[x[0]]))  # the most work wasted comes first
    for k, v in list(new.items())[:5]: print(f'  can\'t be seen: {k}, {v}')
    if len(new) > 5: print(f'  and {len(new) - 5} more')
    if len(now) > len(new): print(f'  {len(now) - len(new)} as before (--list shows all)')
    for k in was:
        if k not in now and any(q['name'] == k for q in T): print(f'  seen again: {k}')
