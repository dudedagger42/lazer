"""Huntsman: mask keyboard + wrist rest, and redraw the volume dial cleanly."""
import cv2, numpy as np
kb=cv2.imread("dev/kb-warp.png"); h,wd=kb.shape[:2]
S=4; a=np.zeros((h*S,wd*S),np.uint8)
def rr(x0,y0,x1,y1,r):
    x0,y0,x1,y1,r=[int(v*S) for v in (x0,y0,x1,y1,r)]
    cv2.rectangle(a,(x0+r,y0),(x1-r,y1),255,-1); cv2.rectangle(a,(x0,y0+r),(x1,y1-r),255,-1)
    for cx in (x0+r,x1-r):
        for cy in (y0+r,y1-r): cv2.circle(a,(cx,cy),r,255,-1,cv2.LINE_AA)
rr(1,1,1150,361,10); rr(3,367,1147,h-2,14)
BASE=(1125,54,30); TOP=(1134,45,25.5)
cv2.circle(a,(BASE[0]*S,BASE[1]*S),BASE[2]*S,255,-1,cv2.LINE_AA)
cv2.circle(a,(int(TOP[0]*S),int(TOP[1]*S)),int(TOP[2]*S),255,-1,cv2.LINE_AA)
a=cv2.resize(a,(wd,h),interpolation=cv2.INTER_AREA)
# Dial drawn at 4x: cylinder side, top face, translucent LED ring, knurled cap.
big=cv2.resize(kb,(wd*S,h*S),interpolation=cv2.INTER_CUBIC).astype(np.float32)
yy,xx=np.mgrid[0:h*S,0:wd*S].astype(np.float32)/S
def disc(c,r): return np.clip(r-np.hypot(xx-c[0],yy-c[1]),0,1)
side=disc(BASE[:2],BASE[2]); top=disc(TOP[:2],TOP[2]); cap=disc(TOP[:2],TOP[2]-5)
shade=24+10*np.clip((yy-BASE[1]+BASE[2])/(2*BASE[2]),0,1)       # side darker toward the bottom
def put(m,col):
    global big
    big=big*(1-m[...,None])+np.asarray(col,np.float32)[None,None,:]*m[...,None]
put(side,np.zeros(3)); big+=side[...,None]*shade[...,None]
d=np.hypot(xx-TOP[0],yy-TOP[1])
put(top,(44,44,46))                                               # unlit ring: smoky translucent
knurl=30+4*np.cos(d*3.2)+6*np.clip(1-d/(TOP[2]-5),0,1)            # brushed cap, lighter centre
put(cap,np.zeros(3)); big+=cap[...,None]*knurl[...,None]
out=cv2.resize(big.clip(0,255).astype(np.uint8),(wd,h),interpolation=cv2.INTER_AREA)
# Keep the photo outside the dial.
dial=cv2.resize(np.maximum(side,top),(wd,h),interpolation=cv2.INTER_AREA)[...,None]
out=(out*dial+kb*(1-dial)).astype(np.uint8)
o=cv2.cvtColor(out,cv2.COLOR_BGR2BGRA); o[...,3]=a
cv2.imwrite("dev/huntsman.png",o)
