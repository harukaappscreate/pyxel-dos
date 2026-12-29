"""Notes of the AdLib chip in emulator/src/sound.rs against ymfm.   python tests/opl.py <oplplay> <oplref>

oplplay: emulator/src/bin/oplplay.rs. oplref: tests/oplref.cpp with https://github.com/aaronsgiles/ymfm (BSD-3-Clause), not included.
"""
import struct
import subprocess
import sys

import numpy as np

def play(prog,ev,sec):
    n=int(sec*49716); open('/tmp/o.in','wb').write(struct.pack('<2I',n,len(ev))+b''.join(struct.pack('<IBBH',int(t*49716),a,v,0) for t,a,v in ev)); subprocess.run([prog,'/tmp/o.in','/tmp/o.out'],check=True); return np.frombuffer(open('/tmp/o.out','rb').read(),'<i2').astype(float)
A, B = sys.argv[1:3]
def note(m=None,c=None,fb=0,con=0,fnum=0x244,block=4,extra=(),off=None,ch=0):
    s=[0,1,2,8,9,10,16,17,18][ch]; e=[(0,1,0x20)]+[(0,a,v) for a,v in extra]
    for o,d in ((s,m),(s+3,c)):
        x=dict(am=0,vib=0,egt=1,ksr=0,mul=1,ksl=0,tl=63,ar=15,dr=0,sl=0,rr=15,ws=0); x.update(d or {}); e+=[(0,0x20+o,x['am']<<7|x['vib']<<6|x['egt']<<5|x['ksr']<<4|x['mul']),(0,0x40+o,x['ksl']<<6|x['tl']),(0,0x60+o,x['ar']<<4|x['dr']),(0,0x80+o,x['sl']<<4|x['rr']),(0,0xE0+o,x['ws'])]
    e+=[(0,0xC0+ch,fb<<1|con),(0,0xA0+ch,fnum&255),(.01,0xB0+ch,0x20|block<<2|fnum>>8)]
    return e+([(off,0xB0+ch,block<<2|fnum>>8)] if off else [])
C={f'ar{a}':note(c=dict(tl=0,ar=a)) for a in (3,6,9,12,14)}|{f'dr{a}':note(c=dict(tl=0,dr=a,sl=15)) for a in (2,5,8,11,14)}|{f'rr{a}':note(c=dict(tl=0,rr=a),off=.2) for a in (3,6,9,12)}|{f'wave{w}':note(c=dict(tl=0,ws=w)) for w in range(4)}
C|={f'fm{t}':note(m=dict(tl=t,mul=2),c=dict(tl=0)) for t in (0,16,32)}|{f'fb{f}':note(m=dict(tl=8),c=dict(tl=0),fb=f) for f in (2,5,7)}|{f'ksl{k}b{b}':note(c=dict(tl=0,ksl=k),block=b) for k in (1,2,3) for b in (3,6)}
C|={'vib':note(c=dict(tl=0,vib=1)),'deepvib':note(c=dict(tl=0,vib=1),extra=[(0xBD,0x40)]),'am':note(c=dict(tl=0,am=1)),'deepam':note(c=dict(tl=0,am=1),extra=[(0xBD,0x80)]),'percussive':note(c=dict(tl=0,egt=0,dr=4,sl=3,rr=6)),'ksr':note(c=dict(tl=0,ksr=1,dr=5,sl=15),block=6),'add':note(m=dict(tl=6,mul=3),c=dict(tl=6),con=1,ch=7)}
worst = 0
for n,e in C.items():
    a, b = play(A, e, 1.), play(B, e, 1.); m = min(len(a), len(b)) // 497 * 497
    a, b = [np.sqrt((x[:m].reshape(-1, 497) ** 2).mean(1)) + 1 for x in (a, b)]; off = np.abs(20 * np.log10(a / b))[b > b.max() / 100].mean(); worst = max(worst, off); print(f"{n:10} {off:.2f} dB")
print(f"{len(C)} notes, at most {worst:.2f} dB off")
