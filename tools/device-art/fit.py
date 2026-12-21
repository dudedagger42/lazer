import json, cv2, numpy as np, sys
L=[json.loads(l) for l in open("dev/layout.jsonl")]
def fit(img, ids, src, dst, out):
    (cx0,cy0,cx1,cy1),(px0,py0,px1,py1)=src,dst
    sx=(px1-px0)/(cx1-cx0); sy=(py1-py0)/(cy1-cy0)
    im=cv2.imread(img,cv2.IMREAD_UNCHANGED)
    if im.shape[2]==4: im=im[...,:3].copy()
    boxes={}
    for i,x,y,w,h,n in L:
        if i in ids and (w>2 and h>2):
            X0=px0+(x-cx0)*sx; Y0=py0+(y-cy0)*sy; X1=X0+(w+1)*sx; Y1=Y0+(h+1)*sy
            boxes.setdefault(i,[]).append([round(X0),round(Y0),round(X1),round(Y1),n])
            cv2.rectangle(im,(round(X0),round(Y0)),(round(X1)-3,round(Y1)-3),(0,255,255),1)
    cv2.imwrite(out,im); return boxes
hk=fit("dev/kb-warp.png",range(3,135),(215,177,419,233),(5,24,1147,338),"dev/fit-huntsman.png")
bk=fit("dev/blade-deck.png",range(216,312),(36,193,180,247),(108,83,966,410),"dev/fit-blade.png")
json.dump({"huntsman":hk,"blade":bk},open("dev/keys.json","w"))
print(len(hk),len(bk))
