"""Put the Blade's lid above the top-down deck. The screen is left empty:
the app fills it with the user's own Windows wallpaper at runtime."""
import json, cv2, numpy as np
from PIL import Image
PAD=60
base=np.array(Image.open("out/blade.png")); light=np.array(Image.open("out/blade-light.png"))
H,W=base.shape[:2]; dw=W-2*PAD                    # deck width without padding
LID=int(dw*0.64)                                   # 16:10 panel plus bezels
S=4; lid=np.zeros((LID*S,dw*S,4),np.uint8)
def rr(img,x0,y0,x1,y1,r,col):
    x0,y0,x1,y1,r=[int(v*S) for v in (x0,y0,x1,y1,r)]
    cv2.rectangle(img,(x0+r,y0),(x1-r,y1),col,-1); cv2.rectangle(img,(x0,y0+r),(x1,y1),col,-1)
    for cx in (x0+r,x1-r): cv2.circle(img,(cx,y0+r),r,col,-1,cv2.LINE_AA)
rr(lid,0,0,dw,LID,26,(36,35,37,255))              # matte black lid, rounded top corners
side=16; top=22; chin=34
sx0,sy0,sx1,sy1=side,top,dw-side,LID-chin
rr(lid,sx0-1,sy0-1,sx1+1,sy1+1,6,(12,12,13,255))  # glass edge
cv2.rectangle(lid,(sx0*S,sy0*S),(sx1*S,sy1*S),(0,0,0,255),-1)
cv2.circle(lid,(dw*S//2,top*S//2),int(2.2*S),(70,70,74,255),-1,cv2.LINE_AA)   # webcam
lid=cv2.resize(lid,(dw,LID),interpolation=cv2.INTER_AREA)
hinge=np.zeros((5,dw,4),np.uint8); hinge[...]=(18,18,19,255)
lidall=np.vstack([lid,hinge])
out=np.zeros((H+lidall.shape[0],W,4),np.uint8)
out[PAD:PAD+lidall.shape[0],PAD:PAD+dw]=lidall
out[lidall.shape[0]:]=np.where(base[...,3:4]>0,base,out[lidall.shape[0]:])
lm=np.zeros((H+lidall.shape[0],W,4),np.uint8); lm[...,1]=255; lm[...,3]=255
lm[lidall.shape[0]:]=light
Image.fromarray(out).save("out/blade.png"); Image.fromarray(lm,"RGBA").save("out/blade-light.png")
meta=json.load(open("out/blade.json"))
meta["screen"]=[PAD+sx0,PAD+sy0,sx1-sx0,sy1-sy0]
json.dump(meta,open("out/blade.json","w")); print(out.shape, meta)
