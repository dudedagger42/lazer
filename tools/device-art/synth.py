"""Draw clean keyboards from the measured key geometry (no photo smudges).
Huntsman: aluminium top plate with floating keycaps; the wrist rest stays a
cleaned photo. Blade: matte deck, recessed keyboard well with chiclet keys,
speaker grilles and trackpad, all drawn."""
import json, cv2, numpy as np
from PIL import Image
S=4   # supersampling
rng=np.random.default_rng(11)
Z=json.load(open("dev/zones-keys.json"))
def canvas(h,w,col): c=np.zeros((h*S,w*S,3),np.float32); c[:]=col; return c
def rrect(img,x0,y0,x1,y1,r,col):
    x0,y0,x1,y1,r=[int(round(v*S)) for v in (x0,y0,x1,y1,r)]
    cv2.rectangle(img,(x0+r,y0),(x1-r,y1),col,-1); cv2.rectangle(img,(x0,y0+r),(x1,y1-r),col,-1)
    for cx in (x0+r,x1-r):
        for cy in (y0+r,y1-r): cv2.circle(img,(cx,cy),r,col,-1,cv2.LINE_AA)
def vgrad(img,x0,y0,x1,y1,r,c0,c1):
    """Rounded rect with a vertical gradient (lighter at the top edge)."""
    m=np.zeros(img.shape[:2],np.uint8); rrect(m,x0,y0,x1,y1,r,255)
    ys=np.arange(img.shape[0])[:,None]/S
    t=np.clip((ys-y0)/max(y1-y0,1),0,1)
    col=np.asarray(c0,np.float32)*(1-t[...,None])+np.asarray(c1,np.float32)*t[...,None]
    f=(m>0)[...,None]
    img[:]=np.where(f,np.broadcast_to(col,img.shape),img)
def down(img): return cv2.resize(img,(img.shape[1]//S,img.shape[0]//S),interpolation=cv2.INTER_AREA)
def grain(img,amt): return img+rng.normal(0,amt,img.shape[:2])[...,None]
legend_unlit=0.10   # unlit legends read as faint translucent grey

# ---------------- Huntsman ----------------
photo=np.array(Image.open("dev/huntsman-base.png").convert("RGBA")).astype(np.float32)
H,W=photo.shape[:2]
img=canvas(H,W,(0,0,0))
plate=(27,27,29)
rrect(img,1,1,1150,361,10,plate)
# keycaps: dark side walls, a slightly lighter dished top face
for i,x0,y0,x1,y1,label in Z["huntsman"]:
    if 3<=i<25 and (i-3)>=17: continue          # media buttons and dial are drawn below
    rrect(img,x0+2,y0+2,x1-2,y1-2,6,(17,17,18))
    vgrad(img,x0+6,y0+4,x1-6,y1-8,5,(40,40,43),(31,31,33))
for cx in (962,1012,1062):
    cv2.circle(img,(cx*S,51*S),19*S,(20,20,21),-1,cv2.LINE_AA)
    cv2.circle(img,(cx*S,51*S),15*S,(33,33,35),-1,cv2.LINE_AA)
hk=down(img)
hk=grain(hk,0.9)
# keep the redrawn dial and the cleaned wrist-rest photo
out=photo[...,:3].copy()
body=np.zeros((H,W),np.float32); body[:363,:1152]=1
dial=np.zeros((H,W),np.uint8); cv2.circle(dial,(1134,45),31,1,-1)
body[dial>0]=0
# wrist rest: smooth matte black, drawn; the photo only lends its embossed logo
wr_a=photo[367:,:,3]/255
wh=wr_a.shape[0]
yy=np.arange(wh)[:,None].astype(np.float32)
wrist=np.zeros((wh,W,3),np.float32)+ (24-6*yy/wh)[...,None]            # faint top-to-front falloff
inner=cv2.erode((wr_a>0.5).astype(np.uint8),np.ones((3,3),np.uint8),iterations=3)
rim=((wr_a>0.5)&(inner==0)).astype(np.float32)
wrist+=rim[...,None]*7                                                   # soft rounded edge catching light
# Embossed logo, from the clean outline traced for the mouse: lit upper-left edge, shadowed lower-right.
lm=np.array(Image.open("dev/basilisk-logo.png")).astype(np.float32)/255
ys,xs=np.nonzero(lm>0.3); lm=lm[ys.min():ys.max()+1,xs.min():xs.max()+1]
lw=74; lm=cv2.resize(lm,(lw,int(lm.shape[0]*lw/lm.shape[1])),interpolation=cv2.INTER_AREA)
logo=np.zeros((wh,W),np.float32); cy,cx=118,575
logo[cy-lm.shape[0]//2:cy-lm.shape[0]//2+lm.shape[0],cx-lw//2:cx-lw//2+lw]=lm
emb=cv2.GaussianBlur(logo,(0,0),0.8)
relief=np.roll(np.roll(emb,1,0),1,1)-np.roll(np.roll(emb,-1,0),-1,1)
wrist+=(relief*9-emb*2)[...,None]
out[367:,:]=grain(wrist,0.5)
out=out*(1-body[...,None])+hk*body[...,None]
lg=np.array(Image.open("dev/huntsman-legend.png")).astype(np.float32)/255
out=out+lg[...,None]*255*legend_unlit*body[...,None]
Image.fromarray(np.dstack([out.clip(0,255),photo[...,3]]).astype(np.uint8)).save("dev/huntsman-base.png")

# ---------------- Blade deck ----------------
photo=np.array(Image.open("dev/blade-base.png").convert("RGBA")).astype(np.float32)
H,W=photo.shape[:2]
img=canvas(H,W,(0,0,0))
deck=(30,30,32)
rrect(img,0,0,W-1,H-1,26,deck)
cv2.rectangle(img,(0,0),((W-1)*S,30*S),deck,-1)                       # square at the hinge
rrect(img,100,78,968,414,8,(16,16,17))                                 # recessed keyboard well
for gx0,gx1 in ((14,92),(976,1054)):                                   # speaker grilles: fine perforation
    rrect(img,gx0,84,gx1,406,6,(24,24,26))
    for yy in range(90,402,6):
        for xx in range(gx0+5,gx1-3,6):
            cv2.circle(img,(xx*S,yy*S),int(1.1*S),(12,12,13),-1,cv2.LINE_AA)
for i,x0,y0,x1,y1,label in Z["blade"]:
    rrect(img,x0+1,y0+1,x1-1,y1-1,5,(22,22,24))
    vgrad(img,x0+2,y0+2,x1-2,y1-3,4,(36,36,39),(30,30,32))
rrect(img,279,420,796,722,10,(40,40,43))                               # trackpad: glass, faint rim
rrect(img,281,422,794,720,9,(33,33,36))
bd=grain(down(img),0.8)
lg=np.array(Image.open("dev/blade-legend.png")).astype(np.float32)/255
bd=bd+lg[...,None]*255*legend_unlit
Image.fromarray(np.dstack([bd.clip(0,255),photo[...,3]]).astype(np.uint8)).save("dev/blade-base.png")
print("synth ok")
