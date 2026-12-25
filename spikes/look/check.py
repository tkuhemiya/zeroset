#!/usr/bin/env python3
"""Draws every scene twice, with all the engine's shortcuts and with none, and compares. A shortcut may never change a picture.
  check.py [scene ...]"""
import glob, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
import numpy as np
from PIL import Image
here = os.path.dirname(os.path.abspath(__file__)); exe = os.path.join(here, 'target/release/look-spike'); most = 1.5  # % of pixels: thin edges land on one side or the other
scenes = sys.argv[1:] or [s for s in sorted(glob.glob(here + '/scenes/*.zs') + glob.glob(here + '/scenes/checks/*.zs')) if not s.endswith('/lib.zs')]
def compare(scene):
    with tempfile.TemporaryDirectory() as d:
        plain = os.path.join(d, 's.zs'); open(plain, 'w').write(open(scene).read().replace('smooth: 6', 'smooth: 1')); ims = []
        for more in ({}, {'BRUTE': '1'}):
            p = subprocess.run([exe, plain, '--size', '280x280', '--quiet', '--out', d + '/o.png'], env={**os.environ, **more}, capture_output=True, text=True)
            if p.returncode: return scene, None, p.stderr.strip()[-300:]
            ims.append(np.asarray(Image.open(d + '/o.png').convert('RGB'), int))
        return scene, (np.abs(ims[0] - ims[1]).max(2) > 12).mean() * 100, ''
bad = 0
with ThreadPoolExecutor(2) as pool:
    for scene, off, wrong in pool.map(compare, scenes):
        ok = off is not None and off <= most; bad += not ok; print(f"{'ok ' if ok else 'BAD'} {os.path.basename(scene)}: " + (f'{off:.2f}% of pixels differ' if off is not None else wrong))
sys.exit(bad > 0)
