import json, cv2, numpy as np
from PIL import Image, ImageFilter
def bright_mask(rgb, box, thr):
    x0,y0,x1,y1=box; m=np.zeros(rgb.shape[:2],np.uint8)
    c=rgb[y0:y1,x0:x1].astype(np.float32); lum=c.max(2)
    m[y0:y1,x0:x1]=(lum>thr).astype(np.uint8)*255
    return m
def soften(m,s=0.8):
    return np.array(Image.fromarray(m).filter(ImageFilter.GaussianBlur(s)))
# ---- Basilisk: wheel (0), logo (1), underglow (2).
im=np.array(Image.open("dev/basilisk.png").convert("RGBA")); rgb=im[...,:3].copy(); a=im[...,3]
H,W=a.shape
wheel=bright_mask(rgb,(180,85,250,225),150)
# The logo is overexposed in the photo: trace only its brightest core,
# smooth it at 5x, and paint out the bloom around it.
x0,y0,x1,y1=130,470,270,580
core=(rgb[y0:y1,x0:x1].astype(np.float32).mean(2)>225).astype(np.uint8)*255
big=cv2.GaussianBlur(cv2.resize(core,None,fx=5,fy=5,interpolation=cv2.INTER_CUBIC),(0,0),2.5)
big=((big>127)*255).astype(np.uint8)
logo=np.zeros(rgb.shape[:2],np.uint8)
logo[y0:y1,x0:x1]=cv2.resize(big,(x1-x0,y1-y0),interpolation=cv2.INTER_AREA)
bloom=bright_mask(rgb,(x0,y0,x1,y1),55)
lit=cv2.dilate(np.maximum(np.maximum(wheel,bloom),logo),np.ones((3,3),np.uint8),iterations=3)
base=cv2.inpaint(rgb,lit,4,cv2.INPAINT_TELEA)
base=(base.astype(np.float32).mean(2,keepdims=True).repeat(3,2)*0.9).astype(np.uint8)
Image.fromarray(np.dstack([base,a])).save("dev/basilisk-base.png")
zones={"0":{"mask":"wheel"},"1":{"mask":"logo"},"2":{"glow":"outline"}}
Image.fromarray(soften(wheel)).save("dev/basilisk-wheel.png")
Image.fromarray(logo).save("dev/basilisk-logo.png")
json.dump(zones,open("dev/basilisk-zones.json","w"))
# ---- Firefly: rotate so the hub points away from the user; 15 edge LEDs.
f=Image.open("dev/firefly.png").convert("RGBA").rotate(90,expand=True)
fa=np.array(f); rgb=fa[...,:3].copy(); a=fa[...,3]
H,W=a.shape
ys,xs=np.nonzero(a>128)
# pad body excludes the hub bump at the top
top=int(np.percentile(ys[(xs<W*0.2)|(xs>W*0.8)],0.5)); bot=int(ys.max()); left=int(xs.min()); right=int(xs.max())
logo_box=(int(W*0.78),top,right,int(top+H*0.22))
logo=bright_mask(rgb,logo_box,95)
edge=np.zeros_like(a); cv2.rectangle(edge,(left,top),(right,bot),255,9)
lit=cv2.dilate(logo,np.ones((3,3),np.uint8),iterations=2)
base=cv2.inpaint(rgb,lit,4,cv2.INPAINT_TELEA).astype(np.float32)
base=(base.mean(2,keepdims=True).repeat(3,2)*0.92).astype(np.uint8)
Image.fromarray(np.dstack([base,a])).save("dev/firefly-base.png")
Image.fromarray(soften(logo)).save("dev/firefly-logo.png")
seg=[]
h=(bot-top)/5; w=(right-left)/5
for j in range(5):  # left strip, top to bottom: 201..205
    seg.append([201+j,left,round(top+j*h),left+6,round(top+(j+1)*h)])
for j in range(5):  # bottom strip, left to right: 206..210
    seg.append([206+j,round(left+j*w),bot-6,round(left+(j+1)*w),bot])
for j in range(5):  # right strip, bottom to top: 211..215
    seg.append([211+j,right-6,round(bot-(j+1)*h),right,round(bot-j*h)])
json.dump({"edges":seg,"logo_led":211+4,"body":[left,top,right,bot]},open("dev/firefly-zones.json","w"))
print("firefly",W,H,left,top,right,bot)
