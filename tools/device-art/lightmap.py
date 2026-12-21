"""Bake each device photo into base.png (unlit RGBA) + light.png (RGBA lightmap).
lightmap R = how much LED light shows (legends, rings, edges), G = LED index for R,
B = glow strength (between keys and around the device), A = LED index for B.
LED index is local to the device (0..n-1); 255 = none."""
import json, cv2, numpy as np
from PIL import Image, ImageFilter
PAD=60
def load(p): return np.array(Image.open(p).convert("RGBA"))
def padded(a,v=0):
    return cv2.copyMakeBorder(a,PAD,PAD,PAD,PAD,cv2.BORDER_CONSTANT,value=v)
def nearest(seeds_img):
    """Label every pixel with the value of the nearest seed pixel (seeds: 255=none)."""
    free=(seeds_img==255).astype(np.uint8)
    _,lab=cv2.distanceTransformWithLabels(free,cv2.DIST_L2,5,labelType=cv2.DIST_LABEL_PIXEL)
    ys,xs=np.nonzero(free==0); vals=np.zeros(lab.max()+1,np.uint8)+255
    # label ids are assigned to zero pixels in raster order
    order=np.argsort(ys*free.shape[1]+xs)
    vals[1:len(order)+1]=seeds_img[ys[order],xs[order]]
    return vals[lab]
def blur(m,s): return cv2.GaussianBlur(m.astype(np.float32),(0,0),s)
def underglow(alpha, close=0, sigma=20, gain=1.25):
    """Wide, soft light around a silhouette. Small gaps (keyboard to wrist
    rest) are closed first so no light appears between the parts."""
    a=(alpha>128).astype(np.uint8)*255
    if close: a=cv2.morphologyEx(a,cv2.MORPH_CLOSE,np.ones((close,close),np.uint8))
    # Two blurs: a wide, faint spread plus a softer near glow, both fading
    # from the edge outward rather than starting at full strength.
    far=blur(a,sigma*1.8)/255; near=blur(a,sigma*0.6)/255
    g=(0.55*far+0.45*near)*(1-a/255)*gain
    # Light comes from under the device: it builds up over a few pixels from
    # the outline instead of starting at full strength against the edge.
    d=cv2.distanceTransform((alpha<128).astype(np.uint8),cv2.DIST_L2,5)
    g*=0.35+0.65*np.clip(d/5,0,1)
    return np.clip(g,0,0.85)
def smooth_alpha(a):
    """Anti-aliased outline: trace the shape at 4x, smooth the contour, scale back down."""
    h,w=a.shape
    big=cv2.resize(a.astype(np.float32),(w*4,h*4),interpolation=cv2.INTER_LINEAR)
    big=cv2.GaussianBlur(big,(0,0),3.0)
    big=(big>127.5).astype(np.float32)*255
    return cv2.resize(big,(w,h),interpolation=cv2.INTER_AREA).clip(0,255).astype(np.uint8)
def clean(name, rgba):
    """Even out the photo's lighting and wipe fingerprints and dust, keeping edges."""
    b=rgba[...,:3].astype(np.float32); a=rgba[...,3].astype(np.float32)/255
    inside=(a>0.5).astype(np.float32)
    lum=b.mean(2)
    # 1. Lighting: divide out the large-scale brightness, restore the median level.
    k=lambda m,s: cv2.GaussianBlur(m,(0,0),s)
    if name=="firefly":   # flat object: even out the photo's light falloff
        big=k(lum*inside,45)/np.maximum(k(inside,45),1e-3)
        level=np.median(big[inside>0])
        b=b*np.clip(level/np.maximum(big,1),0.75,1.35)[...,None]
    if name in ("huntsman","blade"):   # drawn already
        return rgba
    # 2. Smudges: edge-preserving smoothing, a few gentle passes.
    u=b.clip(0,255).astype(np.uint8)
    for _ in range(3): u=cv2.bilateralFilter(u,9,14,6)
    b=u.astype(np.float32)
    # 3. Mouse pad face: a plain matte surface, rebuilt from its own colour.
    if name=="firefly":
        body=(a>0.5).astype(np.uint8)
        face=cv2.erode(body,np.ones((3,3),np.uint8),iterations=7)
        ys,xs=np.nonzero(body); top=ys.min()
        face[:top+70,int(xs.min()+0.3*(xs.max()-xs.min())):int(xs.max()-0.3*(xs.max()-xs.min()))]=0  # keep the hub
        col=np.median(b[face>0],0)
        f=cv2.GaussianBlur(face.astype(np.float32),(0,0),2)[...,None]
        b=b*(1-f)+col*f
    # Fine grain so cleaned surfaces stay matte, not plastic.
    b+=np.random.default_rng(3).normal(0,1.3,b.shape[:2])[...,None]*inside[...,None]
    out=rgba.copy(); out[...,:3]=b.clip(0,255).astype(np.uint8); out[...,3]=smooth_alpha(rgba[...,3]); return out
def save(name, base_rgba, light, light_zone, glow, glow_zone, meta):
    base_rgba=clean(name,base_rgba)
    # The photos were exposed for the lit LEDs, which lifts the black finish to grey.
    b=base_rgba.astype(np.float32); lum=b[...,:3].mean(2,keepdims=True)
    b[...,:3]=(lum+(b[...,:3]-lum)*0.5)*(0.95 if name=="basilisk" else 0.78 if name=="firefly" else 1.0)
    base_rgba=b.clip(0,255).astype(np.uint8)
    Image.fromarray(padded(base_rgba)).save(f"out/{name}.png")
    if name=="blade":   # flat deck, the input of blade_view.py
        Image.fromarray(padded(base_rgba)).save("dev/blade-flat.png")
    lm=np.dstack([light,light_zone,glow,glow_zone]).astype(np.uint8)
    Image.fromarray(lm,"RGBA").save(f"out/{name}-light.png")
    if name=="blade": Image.fromarray(lm,"RGBA").save("dev/blade-flat-light.png")
    json.dump(meta,open(f"out/{name}.json","w"))
def keyboard(name, base, legend, keys, first, inset, between, outline_leds=None):
    global_name=name
    b=load(base); H,W=b.shape[:2]
    lg=padded(np.array(Image.open(legend)))
    zone=np.full((H+2*PAD,W+2*PAD),255,np.uint8)
    for i,x0,y0,x1,y1,label in keys:
        zone[y0+PAD+inset:y1+PAD-inset,x0+PAD+inset:x1+PAD-inset]=i-first
    # Round media buttons and the dial get no square key glow.
    halo_keys=np.zeros_like(zone)
    for i,x0,y0,x1,y1,label in keys:
        if label or i<135: 
            if not (name=="huntsman" and 3<=i<25 and (i-3)>=17):
                r=6 if name=="huntsman" else 5   # keycaps have rounded corners
                X0,Y0,X1,Y1=x0+PAD+inset,y0+PAD+inset,x1+PAD-inset-1,y1+PAD-inset-1
                cv2.rectangle(halo_keys,(X0+r,Y0),(X1-r,Y1),1,-1); cv2.rectangle(halo_keys,(X0,Y0+r),(X1,Y1-r),1,-1)
                for cx in (X0+r,X1-r):
                    for cy in (Y0+r,Y1-r): cv2.circle(halo_keys,(cx,cy),r,1,-1)
    # Even band of light around every key: a fixed-width ring, softened only
    # slightly, so it doesn't pool where key corners meet.
    ring_px=3 if name=="huntsman" else 2
    k=cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(2*ring_px+1,2*ring_px+1))
    band=(cv2.dilate(halo_keys,k)-halo_keys).astype(np.float32)
    band=cv2.GaussianBlur(band,(0,0),0.9)*(0.62 if name=="huntsman" else 0.4)
    near=nearest(zone)
    light_zone=np.where(lg>0,near,255)
    glow=np.clip(blur(lg,1.6)/255*0.22+band,0,1)
    a=padded(b[...,3])
    glow_zone=near.copy()
    if outline_leds:
        # Underglow around the silhouette, owned by the nearest perimeter LED.
        seeds=np.full_like(zone,255)
        for i,x,y in outline_leds: cv2.circle(seeds,(int(x)+PAD,int(y)+PAD),3,int(i-first),-1)
        ring=underglow(a,close=25)
        gz=nearest(seeds)
        glow_zone=np.where(ring>glow,gz,glow_zone); glow=np.maximum(glow,ring)
    leds=[[i,x0+PAD,y0+PAD,x1+PAD,y1+PAD] for i,x0,y0,x1,y1,_ in keys]
    for i,x,y in (outline_leds or []):
        leds.append([i,int(x)+PAD-9,int(y)+PAD-9,int(x)+PAD+9,int(y)+PAD+9])
    save(name,b,lg,light_zone,(glow*255).astype(np.uint8),glow_zone,{"first":first,"leds":leds})
import os; os.makedirs("out",exist_ok=True)
Z=json.load(open("dev/zones-keys.json"))
# Huntsman underglow LEDs: canvas strips mapped through the same fit as the keys.
L=[json.loads(l) for l in open("dev/layout.jsonl")]
fx=lambda x: 5+(x-215)*1142/204; fy=lambda y: 24+(y-177)*314/56
hu=[(i,fx(x+w/2),fy(y+h/2)) for i,x,y,w,h,n in L if 135<=i<201]
keyboard("huntsman","dev/huntsman-base.png","dev/huntsman-legend.png",Z["huntsman"],3,3,2.2,hu)
keyboard("blade","dev/blade-base.png","dev/blade-legend.png",Z["blade"],216,0,1.4)
# Basilisk: wheel 0, logo 1, underglow 2.
b=load("dev/basilisk-base.png"); H,W=b.shape[:2]
b[...,3]=smooth_alpha(b[...,3])   # glow follows the smooth outline
wheel=padded(np.array(Image.open("dev/basilisk-wheel.png"))); logo=padded(np.array(Image.open("dev/basilisk-logo.png")))
light=np.maximum(wheel,logo); lz=np.where(wheel>=logo,0,1).astype(np.uint8); lz[light==0]=255
a=padded(b[...,3]).astype(np.float32)
ring=underglow(a)
inner=np.clip(blur(light,3)/255*0.5,0,1)
glow=np.maximum(ring,inner); gz=np.where(ring>=inner,2,np.where(blur(wheel,3)>=blur(logo,3),0,1)).astype(np.uint8)
def bbox(m):
    ys,xs=np.nonzero(m>0); return [int(xs.min()),int(ys.min()),int(xs.max())+1,int(ys.max())+1]
ax0,ay0,ax1,ay1=bbox(a>128); mh=ay1-ay0
leds=[[0,*bbox(wheel)],[1,*bbox(logo)],
      [2,ax0-8,ay0+mh//3,ax0+6,ay1-mh//8],[2,ax1-6,ay0+mh//3,ax1+8,ay1-mh//8],[2,ax0+20,ay1-8,ax1-20,ay1+8]]
save("basilisk",b,light,lz,(glow*255).astype(np.uint8),gz,{"first":0,"leds":leds})
# Firefly: 15 edge LEDs around the rounded edge, logo shares the nearest LED.
b=load("dev/firefly-base.png"); H,W=b.shape[:2]; fz=json.load(open("dev/firefly-zones.json"))
# The pad is an exact rounded rectangle; only the cable hub keeps the photo's outline.
l,t,r_,bt=fz["body"]; S4=4; rr_=np.zeros((H*S4,W*S4),np.uint8); R=30
cv2.rectangle(rr_,((l+R)*S4,t*S4),((r_-R)*S4,bt*S4),255,-1); cv2.rectangle(rr_,(l*S4,(t+R)*S4),(r_*S4,(bt-R)*S4),255,-1)
for cx in (l+R,r_-R):
    for cy in (t+R,bt-R): cv2.circle(rr_,(cx*S4,cy*S4),R*S4,255,-1,cv2.LINE_AA)
rr_=cv2.resize(rr_,(W,H),interpolation=cv2.INTER_AREA)
hub=b[...,3].copy(); hub[t+6:,:]=0
b[...,3]=np.maximum(rr_,smooth_alpha(hub))
# Colour for pixels the photo outline missed comes from the pad face.
miss=(b[...,3]>0)&(b[...,:3].max(2)<8)
b[miss,:3]=np.median(b[(b[...,3]>200)&(b[...,:3].max(2)>8),:3],0).astype(np.uint8)
a=padded(smooth_alpha(b[...,3]))
body=(a>128).astype(np.uint8)
af=a.astype(np.float32)/255
inner=cv2.GaussianBlur(cv2.erode(af,np.ones((3,3),np.float32),iterations=4),(0,0),0.8)
band=np.clip(af-inner,0,1)
# No LEDs on the cable side between the corners.
ys,xs=np.nonzero(body); top=ys.min()
band[:top+14,int(xs.min()+0.12*(xs.max()-xs.min())):int(xs.max()-0.12*(xs.max()-xs.min()))]=0
seeds=np.full(a.shape,255,np.uint8)
for i,x0,y0,x1,y1 in fz["edges"]:
    cv2.rectangle(seeds,(x0+PAD,y0+PAD),(x1+PAD,y1+PAD),int(i-201),-1)
near=nearest(seeds)
logo=padded(np.array(Image.open("dev/firefly-logo.png")))
light=np.maximum(band*230,logo).astype(np.uint8)
lz=np.where(light>0,near,255).astype(np.uint8)
ring=underglow(a,sigma=16,gain=1.5)
glow=np.maximum(ring,np.clip(blur(logo,3)/255*0.5,0,1))
leds=[[i,x0+PAD,y0+PAD,x1+PAD,y1+PAD] for i,x0,y0,x1,y1 in fz["edges"]]
save("firefly",b,light,lz,(glow*255).astype(np.uint8),near,{"first":201,"leds":leds})
print("baked")
