"""A chain of random edits with saved work must give the picture that drawing from scratch gives.

  python3 check_edits.py [seed]
"""
import subprocess,sys,shutil,random
import numpy as np
from PIL import Image
import os,tempfile
os.chdir(os.path.dirname(os.path.abspath(__file__))); exe='target/release/look-spike'; seed=int(sys.argv[1]) if len(sys.argv)>1 else 1; P=tempfile.mkdtemp(prefix='edits-')
S={'scenes/islands.zs':('480x270',[('|> move([1.5, 2.6, -2])',['|> move([1.7, 2.6, -2])','|> move([1.5, 3.1, -1.5])']),('sunlight = [1, 0.5, 0.22]',['sunlight = [0.4, 0.5, 1]']),('sun = normalize([-0.62, 0.2, -0.72])',['sun = normalize([-0.5, 0.3, -0.72])']),('sand = matte([0.72, 0.56, 0.36])',['sand = matte([0.2, 0.7, 0.3])']),('  |> join(ball(0.5) |> move([0, 5.4, 0]) |> paint(matte([0, 0, 0]) |> glowing(at => fire * 1.6)))\n',['']),('matte([0.8, 0.6, 0.35])',['matte([0.1, 0.9, 0.35])']),('fog(0.012, haze)) |> (p => store(p, { smooth: 6 })) |> bloom(0.35, 1.1) |> film(0.95)\n\n#',['fog(0.03, haze)) |> (p => store(p, { smooth: 6 })) |> bloom(0.35, 1.1) |> film(0.95)\n\n#']),('view = camera([-6.5, 2.7, 9.5]',['view = camera([-6.0, 2.9, 9.5]'])]),
'scenes/checks/marks.zs':('450x300',[('|> move([1.9, 0, 0])',['|> move([1.6, 0, 0.3])','|> move([2.3, 0.2, 0])']),('teal = matte([0.05, 0.35, 0.4])',['teal = matte([0.5, 0.35, 0.4])']),('lamp = normalize([0.5, 0.8, 0.6])',['lamp = normalize([-0.5, 0.8, 0.6])']),('|> join(spring)',['','|> join(ball(0.5) |> move([-1.5, 0, 1]) |> paint(teal)) |> join(spring)'])]),
'scenes/checks/fire.zs':('480x270',[('thick: 5 * s',['thick: 9 * s']),('line([0.1, 0.3, -0.5]',['line([0.1, 0.8, -0.5]','line([0.9, 0.3, -0.5]']),('matte([0.12, 0.13, 0.12])',['matte([0.3, 0.13, 0.12])']),('[1, 0.3, 0.05] * (9',['[0.1, 0.6, 1] * (9']),('camera([0, 1.7, 7]',['camera([0.5, 1.9, 6]'])]),
'scenes/checks/soft.zs':('240x144',[('move([1.6, 1.1, 1.2])',['move([1.2, 1.1, 1.6])','move([1.6, 1.4, 1.2])']),('0.3 + 0.05 * i',['0.7 - 0.05 * i']),('block([0.12, 1.1, 0.12], 0.02)',['block([0.3, 0.6, 0.12], 0.02)']),('lens(0.07, 6)',['lens(0.02, 6)']),(' * 24 /',[' * 12 /'])])}
rnd=random.Random(seed); bad=0
for f,(size,edits) in S.items():
    text=open(f).read(); d=P+'/save'; shutil.rmtree(d,ignore_errors=True); worst=0; now={}
    for a,_ in edits: assert text.count(a)==1,(f,a)
    for step in range(16):
        if step: k=rnd.randrange(len(edits)); now[k]=rnd.choice([None]+list(range(len(edits[k][1]))))
        t=text
        for k,v in now.items():
            if v is not None: t=t.replace(edits[k][0],edits[k][1][v])
        open(P+'/c.zs','w').write(t); 
        for extra,out in ((['--save',d],'a.png'),([],'b.png')):
            r=subprocess.run([exe,P+'/c.zs','--size',size,'--quiet','--out',P+'/'+out,*extra],capture_output=True,text=True); assert r.returncode==0,r.stderr
        a,b=[np.asarray(Image.open(P+'/'+x).convert('RGB')).astype(int) for x in ('a.png','b.png')]; e=(abs(a-b).max(2)>12).mean()*100; worst=max(worst,e)
        if e>0.3: print(f,step,now,'%.2f%%'%e, 'max',abs(a-b).max()); bad+=1; Image.open(P+'/a.png').save(P+f'/bad{bad}a.png'); Image.open(P+'/b.png').save(P+f'/bad{bad}b.png')
    print('BAD' if worst>0.3 else 'ok ',f,'worst %.3f%% of pixels'%worst)
if not bad: shutil.rmtree(P)
else: sys.exit(f'pictures that differ are in {P}')
