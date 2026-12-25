"""Compare two y4m clips: per-frame error, worst 32px block, and error that changes from frame to frame (flicker)."""
import sys,numpy as np,itertools
W,H=1920,1080; fs=W*H*3//2+6
def frames(f):
    h=open(f,'rb'); h.readline()
    while True:
        b=h.read(fs)
        if len(b)<fs: return
        yield np.frombuffer(b,np.uint8,W*H,6).reshape(H,W).astype(np.int16)
def blk(a): return a[:1056].reshape(33,32,60,32).mean((1,3))
ps=[];wb=[];fl=[];fb=[];nat=[];pe=None;pa=None;vis=[]
for a,b in zip(frames(sys.argv[1]),frames(sys.argv[2])):
    e=b-a; ps.append((e.astype(float)**2).mean()); wb.append(blk(abs(e)).max()); vis.append((abs(e)>8).mean()*100)
    if pe is not None: d=abs(e-pe); fl.append(d.mean()); fb.append(blk(d).max())
    pe=e
print(f"psnr {10*np.log10(65025/max(np.mean(ps),1e-9)):.1f} dB (worst frame {10*np.log10(65025/max(max(ps),1e-9)):.1f}), worst block error {max(wb):.1f}/255, pixels off by >8: {np.mean(vis):.3f}%, flicker mean {np.mean(fl):.3f} worst block {max(fb):.1f}")
