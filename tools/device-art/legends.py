"""Unlit base + crisp legend layer + zone map for both keyboards."""
import json, cv2, numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter
FONT="C:/Windows/Fonts/bahnschrift.ttf"; SYM="C:/Windows/Fonts/seguisym.ttf"
SECOND={"`":"~","1":"!","2":"@","3":"#","4":"$","5":"%","6":"^","7":"&","8":"*","9":"(","0":")","-":"_","=":"+","[":"{","]":"}","\\":"|",";":":","'":"\"",",":"<",".":">","/":"?"}
HUNT={"Esc":"esc","~":"`","Back":"\u2190","Tab":"tab","Caps":"caps","Enter":"enter","Shift":"shift","Ctrl":"ctrl","Alt":"alt","Fn":"fn","Win":"\u229e","Menu":"\u2630","Space":"","Pr":"prt sc","Sc":"scr lk","Pa":"pause","Ins":"ins","Ho":"home","Pg":"pg","Del":"del","End":"end","#":"num","Ent":"enter","<":"\u2190","v":"\u2193","^":"\u2191",">":"\u2192",".":"del"}
MEDIA={"|<","> ",">|","O",">"}
def unlit(rgb, region):
    """Turn lit keycaps off: paint out the photographed legends and glow,
    then drop colour and squash highlights, inside region only."""
    f0=rgb.astype(np.float32)
    lum=f0.mean(2); sat=f0.max(2)-f0.min(2)
    local=cv2.medianBlur(lum.clip(0,255).astype(np.uint8),31).astype(np.float32)
    lit=(lum>local+14)&(region>0)
    lit=cv2.dilate(lit.astype(np.uint8)*255,np.ones((3,3),np.uint8),iterations=2)
    rgb=cv2.inpaint(rgb,lit,4,cv2.INPAINT_TELEA)
    f=rgb.astype(np.float32)
    lum=f.mean(2,keepdims=True)
    # Keep the photo's own keycap shading; just remove colour cast and dim a little.
    out=np.repeat(lum*0.82,3,2)*np.array([0.98,1.0,1.04])
    m=cv2.GaussianBlur(region.astype(np.float32),(0,0),2)[...,None]
    return (f*(1-m)+out*m).clip(0,255).astype(np.uint8)
def pad(i):
    """Numpad and navigation keys of the Huntsman (matrix columns 14+)."""
    return 3<=i<135 and (i-3)%22>=14
def legend_layer(size, keys, scale):
    L=Image.new("L",size,0); d=ImageDraw.Draw(L)
    for i,x0,y0,x1,y1,label in keys:
        if not label: continue
        w,h=x1-x0,y1-y0
        text=label
        letter=len(text)==1 and text.isalnum()
        unit=min(w,h)
        sz=int(unit*(0.34 if letter or len(text)==1 else 0.24)*scale)
        font=ImageFont.truetype(SYM if any(ord(c)>0x2000 for c in text) else FONT, sz)
        cx=(x0+x1)/2; cy=(y0+y1)/2
        if text in SECOND and not text.isalpha() and not pad(i):
            small=ImageFont.truetype(FONT,int(sz*0.8))
            d.text((cx,cy-h*0.16),SECOND[text],font=small,fill=255,anchor="mm")
            d.text((cx,cy+h*0.17),text,font=small,fill=255,anchor="mm")
        else:
            d.text((cx,cy),text,font=font,fill=255,anchor="mm")
    return L
def build(name, img, keys, plate, ring_ids=(), ring_boxes=()):
    im=np.array(Image.open(img).convert("RGBA"))
    rgb=im[...,:3]
    region=np.zeros(rgb.shape[:2],np.uint8); x0,y0,x1,y1=plate; region[y0:y1,x0:x1]=1
    if name=="huntsman": cv2.circle(region,(1128,50),33,0,-1)   # the redrawn dial stays as drawn
    # Ring LEDs (media keys / dial) keep their photographed shape as the lit mask.
    ring=Image.new("L",(rgb.shape[1],rgb.shape[0]),0)
    # Media buttons light a "C" arc; the volume dial a full ring. Drawn at 4x for smooth edges.
    if ring_boxes:
        S=4; big=Image.new("L",(ring.width*S,ring.height*S),0); d=ImageDraw.Draw(big)
        for cx in (962,1012,1062):
            # Each media button has a full, even light ring (the photo's crescent is only the camera angle).
            cy=51; r=17.5
            d.ellipse([(cx-r)*S,(cy-r)*S,(cx+r)*S,(cy+r)*S],outline=255,width=int(3*S))
        r=25; d.ellipse([(1134-r)*S,(45-r)*S,(1134+r)*S,(45+r)*S],outline=255,width=int(4.5*S))
        ring=big.resize(ring.size,Image.LANCZOS)
    base=rgb.copy(); base=unlit(base,region)
    if name=="huntsman":
        for cx in (962,1012,1062):
            cv2.circle(base,(cx,51),19,(29,29,30),-1,cv2.LINE_AA)
            cv2.circle(base,(cx,51),19,(48,48,50),1,cv2.LINE_AA)
    out=np.dstack([base,im[...,3]])
    Image.fromarray(out).save(f"dev/{name}-base.png")
    lg=legend_layer(ring.size,[k for k in keys if k[0] not in ring_ids],1.0)
    lg=Image.fromarray(np.maximum(np.array(lg),np.array(ring)))
    lg.save(f"dev/{name}-legend.png")
    return out, np.array(lg)
# Huntsman keys from the fitted studio layout.
fit=json.load(open("dev/keys.json"))["huntsman"]
hk=[]; ring_ids=[]; ring_boxes=[]
for i,boxes in fit.items():
    for x0,y0,x1,y1,n in boxes:
        if n in ("|<",">",">|","O") and int(i)<3+22:   # media row, column 17-20
            ring_ids.append(int(i)); ring_boxes.append((x0,y0,x1,y1)); continue
        label=HUNT.get(n,n)
        if n=="Pg": label="pg up" if int(i)<3+2*22 else "pg dn"
        if n=="#": label="num"
        if n=="." and int(i)>3+5*22: label="del"
        hk.append([int(i),x0,y0,x1,y1,label])
hk+= [[i,*b,""] for i,b in zip(ring_ids,ring_boxes)]
build("huntsman","dev/huntsman.png",hk,(0,0,1154,362),ring_ids,ring_boxes)
bk=json.load(open("dev/blade-keys.json"))
build("blade","dev/blade-deck.png",bk,(104,82,966,410))
json.dump({"huntsman":hk,"blade":bk},open("dev/zones-keys.json","w"))
print(len(hk),len(bk))
