"""Blade in perspective, as photographed: lid mostly open, seen from the front
and above. The flat drawn deck and lid are projected onto the outlines
measured in the photo; the light map is projected the same way. The screen
is left for the app, which maps the wallpaper through `screen_h`."""
import json, cv2, numpy as np
from PIL import Image
PAD=60; K=1.5                                          # output scale over photo pixels
deck_b=np.array(Image.open("out/blade.png")); deck_l=np.array(Image.open("out/blade-light.png"))
deck_b=deck_b[PAD:-PAD,PAD:-PAD]; deck_l=deck_l[PAD:-PAD,PAD:-PAD]   # flat deck, no padding
DH,DW=deck_b.shape[:2]
# Flat lid with bezels; the screen stays transparent-black for the app.
LH=int(DW*0.64); S=4
lid=np.zeros((LH*S,DW*S,4),np.uint8)
def rr(img,x0,y0,x1,y1,r,col):
    x0,y0,x1,y1,r=[int(v*S) for v in (x0,y0,x1,y1,r)]
    cv2.rectangle(img,(x0+r,y0),(x1-r,y1),col,-1); cv2.rectangle(img,(x0,y0+r),(x1,y1),col,-1)
    for cx in (x0+r,x1-r): cv2.circle(img,(cx,y0+r),r,col,-1,cv2.LINE_AA)
rr(lid,0,0,DW,LH,26,(30,30,32,255))
side,top,chin=16,22,14
sx0,sy0,sx1,sy1=side,top,DW-side,LH-chin
rr(lid,sx0-1,sy0-1,sx1+1,sy1+1,6,(10,10,11,255))
cv2.rectangle(lid,(sx0*S,sy0*S),(sx1*S,sy1*S),(0,0,0,255),-1)
cv2.circle(lid,(DW*S//2,top*S//2),int(2.2*S),(70,70,74,255),-1,cv2.LINE_AA)
lid=cv2.resize(lid,(DW,LH),interpolation=cv2.INTER_AREA)
# Outlines measured in the photo (photo pixels).
LID=np.float32([[527,20],[1249,22],[1215,447],[590,449]])
DECK=np.float32([[587,451],[1215,449],[1252,887],[534,895]])
x0,y0=LID[:,0].min()-40,LID[:,1].min()-30
x1,y1=DECK[:,0].max()+40,DECK[:,1].max()+50
OW,OH=int((x1-x0)*K),int((y1-y0)*K)
def place(q): return np.float32([[(x-x0)*K,(y-y0)*K] for x,y in q])
def warp(img,src_wh,quad,interp):
    w,h=src_wh
    M=cv2.getPerspectiveTransform(np.float32([[0,0],[w,0],[w,h],[0,h]]),place(quad))
    return cv2.warpPerspective(img,M,(OW,OH),flags=interp,borderMode=cv2.BORDER_CONSTANT,borderValue=0),M
def over(dst,src):
    a=src[...,3:4].astype(np.float32)/255
    dst[...,:3]=dst[...,:3]*(1-a)+src[...,:3]*a
    dst[...,3:4]=np.maximum(dst[...,3:4],src[...,3:4])
base=np.zeros((OH,OW,4),np.float32)
# Soft contact shadow under the deck.
sh=np.zeros((OH,OW),np.float32)
cv2.fillConvexPoly(sh,np.int32(place(DECK)+[[0,10*K],[0,10*K],[0,16*K],[0,16*K]]),1.0)
sh=cv2.GaussianBlur(sh,(0,0),14)*0.55
base[...,3]=sh*255
lid_w,_=warp(lid,(DW,LH),LID,cv2.INTER_AREA)
# Deck front edge: a thin aluminium side below the front of the deck.
edge=np.zeros((OH,OW,4),np.float32)
bl,br=place(DECK)[3],place(DECK)[2]
cv2.fillConvexPoly(edge,np.int32([bl,br,br+[0,9*K],bl+[0,9*K]]),(22,22,24,255),cv2.LINE_AA)
deck_w,Md=warp(deck_b,(DW,DH),DECK,cv2.INTER_AREA)
over(base,edge.astype(np.float32)); over(base,lid_w.astype(np.float32)); over(base,deck_w.astype(np.float32))
# Light map: intensities bilinear, LED indices nearest.
lm=np.zeros((OH,OW,4),np.uint8); lm[...,1]=255; lm[...,3]=255
inten,_=warp(deck_l[...,[0,2,0]].copy(),(DW,DH),DECK,cv2.INTER_LINEAR)
idx,_=warp(deck_l[...,[1,3,1]].copy(),(DW,DH),DECK,cv2.INTER_NEAREST)
inside,_=warp(np.full((DH,DW),255,np.uint8),(DW,DH),DECK,cv2.INTER_NEAREST)
lm[...,0]=inten[...,0]; lm[...,2]=inten[...,1]
lm[...,1]=np.where(inside>0,idx[...,0],255); lm[...,3]=np.where(inside>0,idx[...,1],255)
# Screen: output pixel -> (u, v) in the screen, for the app's wallpaper.
Ml=cv2.getPerspectiveTransform(np.float32([[0,0],[DW,0],[DW,LH],[0,LH]]),place(LID))
scr=np.float32([[sx0,sy0],[sx1,sy0],[sx1,sy1],[sx0,sy1]])
scr_out=cv2.perspectiveTransform(scr[None],Ml)[0]
Hs=cv2.getPerspectiveTransform(scr_out,np.float32([[0,0],[1,0],[1,1],[0,1]]))
Image.fromarray(base.clip(0,255).astype(np.uint8)).save("out/blade.png")
Image.fromarray(lm,"RGBA").save("out/blade-light.png")
meta=json.load(open("out/blade.json")); meta.pop("screen",None)
meta["screen_h"]=[float(v) for v in Hs.flatten()]
xs,ys=scr_out[:,0],scr_out[:,1]
meta["screen_box"]=[int(xs.min()),int(ys.min()),int(np.ceil(xs.max())),int(np.ceil(ys.max()))]
json.dump(meta,open("out/blade.json","w")); print(OW,OH,meta["screen_box"])
