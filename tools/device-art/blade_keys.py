import json
P=57.36; X0=104; X1=964; Y0=83; RP=54.8; KH=50
def row(r): return Y0+r*RP
keys=[]  # (matrix id, x0,y0,x1,y1, label)
def k(r,c,x0,x1,label,rr=None,top=None,bot=None):
    y=row(r if rr is None else rr)
    y0=y if top is None else top; y1=y+KH if bot is None else bot
    keys.append([216+r*16+c,round(x0)+2,round(y0)+2,round(x1)-2,round(y1)-2,label])
top=["Esc"]+[f"F{i}" for i in range(1,13)]
for i,l in enumerate(top): k(0,i,X0+i*P,X0+(i+1)*P,l)
k(0,14,X0+13*P,X0+14*P,"Del"); k(0,15,X0+14*P,X1,"\u23fb")
for i,l in enumerate("` 1 2 3 4 5 6 7 8 9 0 - =".split()): k(1,i,X0+i*P,X0+(i+1)*P,l)
k(1,13,X0+13*P,X1,"\u2190")
k(2,0,X0,189,"tab")
for i,l in enumerate("Q W E R T Y U I O P [ ]".split()): k(2,1+i,189+i*P,189+(i+1)*P,l)
k(2,13,189+12*P,X1,"\\")
k(3,0,X0,203,"caps")
for i,l in enumerate("A S D F G H J K L ; '".split()): k(3,1+i,203+i*P,203+(i+1)*P,l)
k(3,13,203+11*P,X1,"enter")
k(4,0,X0,217,"shift")
for i,l in enumerate("Z X C V B N M , . /".split()): k(4,2+i,217+i*P,217+(i+1)*P,l)
k(4,13,217+10*P,X1,"shift")
for i,(c,l) in enumerate([(0,"ctrl"),(1,"fn"),(2,"\u229e"),(3,"alt")]): k(5,c,X0+i*P,X0+(i+1)*P,l)
k(5,6,X0+4*P,X1-6*P,"")
for i,(c,l) in enumerate([(10,"alt"),(11,"fn"),(12,"ctrl"),(13,"<")]): k(5,c,X1-6*P+i*P,X1-5*P+i*P,l)
y=row(5)
k(4,15,X1-2*P,X1-P,"^",rr=5,bot=y+KH/2)
k(5,14,X1-2*P,X1-P,"v",top=y+KH/2)
k(5,15,X1-P,X1,">")
json.dump(keys,open("dev/blade-keys.json","w"))
print(len(keys))
