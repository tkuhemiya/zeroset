#!/usr/bin/env python3
"""Draw a scene and put it next to a reference picture.

  try.py scenes/barn.zs --ref ref.webp                      draw, compare, print the score
  try.py ... --zoom 640,130,1070,340                        the same, for one area (in reference pixels)
  try.py ... --views from_left from_above                   the main picture and other cameras in one sheet, no reference
  try.py ... --picture beam                                 draw another definition from the scene
  try.py ... --pick 100,200 500,600                   only print the reference's colours at these points
Everything goes to --out (default: a `tries` folder next to the scene's build), newest as latest.png.
"""
import argparse, os, subprocess, sys, time
from PIL import Image, ImageDraw
import numpy as np
here = os.path.dirname(os.path.abspath(__file__)); a = argparse.ArgumentParser()
a.add_argument('scene'); a.add_argument('--ref', required=True); a.add_argument('--out', default=os.path.join(here, 'target/tries'))
a.add_argument('--picture', default='picture'); a.add_argument('--zoom'); a.add_argument('--views', nargs='+'); a.add_argument('--pick', nargs='+', default=[]); a.add_argument('--height', type=int, default=750); a.add_argument('--note', default='')
o = a.parse_args(); ref = Image.open(o.ref).convert('RGB'); W, H = ref.size
if o.pick:
    for p in o.pick:
        x, y = map(int, p.split(',')); c = np.asarray(ref.crop((x - 2, y - 2, x + 3, y + 3)), float).mean((0, 1)) / 255; print(f'{x},{y}: [{c[0]:.2f}, {c[1]:.2f}, {c[2]:.2f}]')
    sys.exit()
os.makedirs(o.out, exist_ok=True); box = tuple(map(int, o.zoom.split(','))) if o.zoom else (0, 0, W, H)
h = H if o.zoom else o.height; w = round(W * h / H); raw = os.path.join(o.out, 'raw.png'); t = time.time()
exe = os.path.join(here, 'target/release/look-spike')
if o.views:
    ims = []
    for v in [o.picture] + o.views:
        r = subprocess.run([exe, o.scene, '--picture', v, '--size', '560x700', '--out', raw], capture_output=True, text=True, timeout=120)
        if r.returncode: sys.exit(f'DID NOT DRAW {v}\n' + r.stderr[-1500:])
        ims.append(Image.open(raw).convert('RGB'))
    sheet = Image.new('RGB', (570 * min(len(ims), 3), 710 * -(-len(ims) // 3)), 'white')
    for i, im in enumerate(ims): sheet.paste(im, (570 * (i % 3), 710 * (i // 3)))
    sheet.save(os.path.join(o.out, 'views.png')); print(f"drew {len(ims)} views in {(time.time() - t) * 1000:.0f} ms. Look at {os.path.join(o.out, 'views.png')}"); sys.exit()
try: r = subprocess.run([exe, o.scene, '--picture', o.picture, '--size', f'{w}x{h}', '--out', raw], capture_output=True, text=True, timeout=120)
except subprocess.TimeoutExpired: sys.exit('STOPPED: over 2 minutes. Something in the scene is far too costly.')
took = time.time() - t
if r.returncode: sys.exit('DID NOT DRAW\n' + r.stderr[-1500:])
log = os.path.join(o.out, 'log.tsv'); n = sum(1 for _ in open(log)) + 1 if os.path.exists(log) else 1
ours = Image.open(raw).convert('RGB').resize((W, H), Image.LANCZOS); small = (W // 10, H // 10)
d = np.abs(np.asarray(ref.resize(small, Image.BOX), float) - np.asarray(ours.resize(small, Image.BOX), float)).mean(2) / 255
A, B = ref.crop(box), ours.crop(box); s = min(900 / A.height, 800 / A.width); size = (round(A.width * s), round(A.height * s)); both = Image.new('RGB', (size[0] * 2 + 10, size[1] + 22), 'white')
both.paste(A.resize(size, Image.LANCZOS), (0, 22)); both.paste(B.resize(size, Image.LANCZOS), (size[0] + 10, 22)); g = ImageDraw.Draw(both); g.text((4, 5), 'REFERENCE', 'black'); g.text((size[0] + 14, 5), f'OURS, try {n}', 'black')
step = next(k for k in (5, 10, 20, 25, 50, 100, 200) if (box[2] - box[0]) / k <= 9 or k == 200)  # rulers, in reference pixels
for left in (0, size[0] + 10):
    for v in range(-(-box[0] // step) * step, box[2], step): x = left + (v - box[0]) * s; g.line((x, 22, x, 30), 'white'); g.text((x + 2, 22), str(v), 'white', stroke_width=1, stroke_fill='black')
    for v in range(-(-box[1] // step) * step, box[3], step): y = 22 + (v - box[1]) * s; g.line((left, y, left + 8, y), 'white'); g.text((left + 2, y), str(v), 'white', stroke_width=1, stroke_fill='black')
f = os.path.join(o.out, f'try-{n:04}.png'); both.save(f); both.save(os.path.join(o.out, 'latest.png'))
if o.picture == 'picture' and not o.zoom: ours.save(os.path.join(o.out, 'whole.png'))
print(f'try {n}: drew {w}x{h} in {took * 1000:.0f} ms. Look at {f}')
if o.picture == 'picture':
    print(f'average difference {d.mean() * 100:.2f}% (0 is identical)'); cells = [(d[j * 25:(j + 1) * 25, i * 24:(i + 1) * 24].mean(), i, j) for i in range(5) for j in range(6)]
    for v, i, j in sorted(cells)[::-1][:4]: print(f'  worst area {i * 240},{j * 250},{i * 240 + 240},{j * 250 + 250}: {v * 100:.1f}%')
open(log, 'a').write(f'{n}\t{time.time():.0f}\t{took * 1000:.0f}\t{d.mean() * 100:.3f}\t{o.picture}\t{o.zoom or ""}\t{o.note}\n')
