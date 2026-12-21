import cv2, numpy as np
from PIL import Image
# ---- Blade deck: skin -> matte black matching the photo's own lighting.
w=cv2.imread("dev/deck-warp.png").astype(np.float32)
H,W=w.shape[:2]
keep=np.zeros((H,W),np.uint8)
cv2.rectangle(keep,(0,80),(W-1,411),255,-1)
cv2.rectangle(keep,(279,419),(796,723),255,-1)
L=np.array([79,71,65],np.float32); R=np.array([47,40,35],np.float32)
t=np.linspace(0,1,W)[None,:,None]
fill=(L*(1-t)+R*t)*np.linspace(1.04,0.92,H)[:,None,None]
fill+=np.random.default_rng(7).normal(0,1.0,(H,W,1))
k=keep.astype(np.float32)/255
# Feather the speaker grilles into the new finish; keep the keyboard well crisp.
soft=cv2.GaussianBlur(k,(0,0),6)
well=np.zeros_like(k); well[78:414,102:969]=1; well[417:726,277:799]=1
k=np.where(well>0,cv2.GaussianBlur(k,(3,3),0),soft)[...,None]
out=np.clip(w*k+fill*(1-k),0,255).astype(np.uint8)
a=np.zeros((H,W),np.uint8); r=26
cv2.rectangle(a,(0,0),(W-1,H-1-r),255,-1); cv2.rectangle(a,(r,0),(W-1-r,H-1),255,-1)
for cx in (r,W-1-r): cv2.circle(a,(cx,H-1-r),r,255,-1,cv2.LINE_AA)
o=cv2.cvtColor(out,cv2.COLOR_BGR2BGRA); o[...,3]=a
cv2.imwrite("dev/blade-deck.png",o)

def defringe(path, px):
    im=np.array(Image.open(path).convert("RGBA")).astype(np.float32)
    a=im[...,3]
    hard=(a>128).astype(np.uint8)
    hard=cv2.erode(hard,np.ones((3,3),np.uint8),iterations=px)
    soft=cv2.GaussianBlur(hard.astype(np.float32),(3,3),0)
    # Pull edge colours from a little inside so no background tint survives.
    inner=cv2.erode(hard,np.ones((3,3),np.uint8),iterations=3)
    rgb=im[...,:3]
    fillc=cv2.inpaint(rgb.astype(np.uint8),(1-inner).astype(np.uint8)*255,5,cv2.INPAINT_TELEA).astype(np.float32)
    band=(hard>0)&(inner==0)
    rgb[band]=np.minimum(rgb[band],fillc[band])
    im[...,:3]=rgb; im[...,3]=soft*255
    Image.fromarray(im.astype(np.uint8)).save(path)
defringe("dev/basilisk.png",3)
f=Image.open("dev/firefly.png"); f=f.crop((0,0,742,f.size[1])); f.save("dev/firefly.png")
defringe("dev/firefly.png",1)
defringe("dev/huntsman.png",1)
for n in ["blade-deck","huntsman","basilisk","firefly"]:
    c=Image.open(f"dev/{n}.png").convert("RGBA")
    for tag,col in (("check",(232,232,236,255)),("dark",(33,30,36,255))):
        bg=Image.new("RGBA",c.size,col); bg.alpha_composite(c); bg.convert("RGB").save(f"dev/{n}-{tag}.png")
