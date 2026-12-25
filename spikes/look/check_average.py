"""Averages whose answer is known, alone and inside each other: drawn as a grey picture and compared."""
import math,os,subprocess,sys,tempfile
import numpy as np
from PIL import Image
ball='trace(ball(1), { from: [2 * %s, 2 * %s, 5], dir: [0, 0, -1], far: 9 }).hit'
T=[('average(u => u.x)',.5),('average(a => average(b => a.x * b.y))',.25),('average(a => average(b => max(a.x, b.x)))',2/3),
('average(a => max(average(b => a.x * b.x), 0.25))',.3125),
('average(a => average(b => average(c => average(d => average(e => e.x * a.x)))))',.25),
('average(a => average(b => average(c => average(d => average(e => max(e.x, a.x))))))',2/3),
('1 * average(a => average(b => a.x < 0.3 and b.x < 0.5))',.15),
('1 * average(u => %s)'%(ball%('u.x','0')),.5),
('1 * average(u => average(v => %s))'%(ball%('u.x','v.x')),math.pi/16)]
bad=0
with tempfile.TemporaryDirectory() as d:
    for e,want in T:
        for exact in (False,True):
            open(d+'/a.zs','w').write(f'picture = xy => let v = {e} [v, v, v]')
            subprocess.run(['target/release/look-spike',d+'/a.zs','--size','64x64','--quiet','--out',d+'/a.png'],check=True,env={**os.environ,**({'BRUTE':'1'} if exact else {})})
            a=np.asarray(Image.open(d+'/a.png').convert('RGB'))[...,0]/255; off,noise=abs(a.mean()-want),a.std(); ok=off<.004 and noise<.01; bad+=not ok
            print('ok ' if ok else 'BAD',f'{"exact" if exact else "drawn"} {a.mean():.4f} for {want:.4f}, noise {noise:.4f}: {e[:70]}')
sys.exit(bad>0)
