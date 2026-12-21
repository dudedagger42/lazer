"""Exactly what the app does per frame: base + lightmap lookups, no filtering."""
import numpy as np, colorsys, sys, json
from PIL import Image
def frame(name, colors):
    b=np.array(Image.open(f"out/{name}.png")).astype(np.float32)/255
    lm=np.array(Image.open(f"out/{name}-light.png"))
    R=lm[...,0:1]/255; G=lm[...,1]; B=lm[...,2:3]/255; A=lm[...,3]
    pal=np.vstack([colors,np.zeros((256-len(colors),3))]).astype(np.float32)
    lit=pal[G]*0.8+0.2; lit[G==255]=0
    rgb=b[...,:3]*(1-R)+R*lit
    al=b[...,3:4]
    bg=np.array([30,28,34])/255
    out=bg*(1-al)+rgb*al
    # Glow colour is blended between neighbouring LEDs: sample at 1/8 size,
    # blur lightly, and scale back up (cheap enough to do every frame).
    gc=pal[A]; Hh,Ww=A.shape; s=8
    small=gc[::s,::s]
    import cv2
    small=cv2.GaussianBlur(small,(0,0),1.6)
    gc=cv2.resize(small,(Ww,Hh),interpolation=cv2.INTER_LINEAR)
    out=out+B*gc*0.8
    return Image.fromarray((out.clip(0,1)*255).astype(np.uint8))
def wave(n,xs,ph): return np.array([colorsys.hsv_to_rgb((x+ph)%1,1,1) for x in xs])
ims=[]
for name,n in (("basilisk",3),("huntsman",198),("firefly",15),("blade",96)):
    lm=np.array(Image.open(f"out/{name}-light.png")); W=lm.shape[1]
    xs=np.zeros(n)
    for i in range(n):
        ys_,xs_=np.nonzero((lm[...,1]==i)|(lm[...,3]==i))
        xs[i]=xs_.mean()/W if len(xs_) else 0
    ims.append(frame(name,wave(n,xs,0.1)))
H=360; sc=[i.resize((int(i.width*H/i.height),H),Image.LANCZOS) for i in ims]
sheet=Image.new("RGB",(sum(i.width for i in sc)+20*5,H+40),(30,28,34)); x=20
for i in sc: sheet.paste(i,(x,20)); x+=i.width+20
sheet.save("dev/sheet-lit.png"); print(sheet.size)
