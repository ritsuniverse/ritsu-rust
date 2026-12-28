# Sliders one after the other, each followed in its own way. One frame per ms while it lasts.
import json,random,hashlib,math
R=54.4-4.48*4  # CS4
R=36.48
lines=[];fr=[];cases=[]
T=[1500]
def ball(L,spans,dur,t):
    p=max(0,min(1,t/dur))*spans; k=int(p); f=p-k
    if k>=spans: k=spans-1;f=1
    return 80+L*(f if k%2==0 else 1-f)
def case(name,fn,L=300,spans=1,ms=1000,sv=None,lead=250,tail=250):
    """fn(t)->(dx,dy,keys) or ('abs',x,y,keys); t from the head; None: far, no key"""
    t0=T[0]; dur=ms*spans
    # one uninherited line per slider: velocity = 140 px a beat, so beat = ms*140/L
    beat=ms*140/L
    tps.append(f"{t0},{beat:.12g},4,1,0,80,1,0")
    lines.append(f"80,192,{t0},6,0,L|{80+L}:192,{spans},{L}")
    fr.append(dict(ms=t0-lead-1.,pos=[500.,380.],keys=0))
    for t in range(-lead,dur+tail+1):
        r=fn(t)
        if r is None: x,y,k=500,380,0
        elif r[0]=='abs': _,x,y,k=r
        else: x,y,k=ball(L,spans,dur,t)+r[0],192+r[1],r[2]
        fr.append(dict(ms=float(t0+t),pos=[round(x,3),round(y,3)],keys=k))
    fr.append(dict(ms=t0+dur+tail+1.,pos=[500.,380.],keys=0))
    cases.append(dict(name=name,start=t0,L=L,spans=spans,dur=dur)); T[0]=t0+dur+lead+tail+300
tps=[]
on=lambda d,a=0,b=10**9:(lambda t:(0,d if 0<t else 0,1 if a<=t<=b else 0))
for f in (0.95,0.99,1.01,1.5,2.35,2.39,2.41,2.6): case(f'suivi à {f} r',on(f*R),ms=500)
for b in (30,34,35,36,37,38,45,60): case(f'relâché {b} ms avant la fin',(lambda b:lambda t:(0,0,1 if 0<=t<=500-b else 0))(b),ms=500)
for b in (30,35,36,37,45): case(f'parti {b} ms avant la fin',(lambda b:lambda t:(0,0 if t<=500-b else 4*R,1 if 0<=t else 0))(b),ms=500)
# tick at the beat: L=300, 140 a beat -> ticks at 467 and 933 ms for 1000 ms
tick=1000*140/300
for a,b in ((-20,-2),(-20,-1),(-20,0),(-20,1),(-20,2),(-20,5),(-5,-1),(0,10),(1,10)):
    case(f'relâché de {a} à {b} ms autour du tick',(lambda a,b:lambda t:(0,0,1 if 0<=t and not a<=t-tick<=b else 0))(a,b))
for d,b in ((1.5,-10),(0.9,-10),(0.9,-1),(0.9,1),(1.5,300)):
    case(f'sorti puis revenu à {d} r, {b} ms du tick',(lambda d,b:lambda t:(0,0 if t<200 else (3*R if t-tick<b else d*R),1 if 0<=t else 0))(d,b))
for late in (30,60,100,140):
    for d in (0,2.2): case(f'tête {late} ms en retard, tick passé, à {d} r après',(lambda l,d:lambda t:('abs',80,192,0) if t<l else ((0,0,1) if t>l+80 else ('abs',80,192,1)) if d==0 else ('abs',80,192,1) if t<=l else (0,d*R,1))(late,d),L=280,ms=100*280//140 if False else 400)
for late in (30,60,100,140): case(f'tête {late} ms en retard, ticks tous les 40 ms',(lambda l:lambda t:('abs',80,192,1 if t>=l else 0) if t<l+5 else (0,0,1))(late),L=560//2,ms=80)
for d in (0.9,1.5): case(f'tête ratée, touche à 200 ms, à {d} r',(lambda d:lambda t:(0,d*R,1 if t>=200 else 0))(d))
case('tête ratée, touche tenue avant',lambda t:(0,0,1))
case('K1 tenue, K2 tape la tête puis lâche',lambda t:(0,0,1 if t<0 else 3 if t<100 else 1))
case('K1 tenue, K2 tape et reste',lambda t:(0,0,1 if t<0 else 3 if t<100 else 2))
case('K1 tenue, K2 tape, K1 lâchée puis reprise, K2 lâchée',lambda t:(0,0,1 if t<0 else 3 if t<100 else 2 if t<150 else 3 if t<200 else 1))
case('tête à K1, passe à K2 sans trou',lambda t:(0,0,0 if t<0 else 1 if t<200 else 3 if t<250 else 2))
case('tête à K1, passe à K2 avec 1 ms de trou',lambda t:(0,0,0 if t<0 else 1 if t<200 else 0 if t<201 else 2))
case('K1 et K2 en même temps, K1 lâchée',lambda t:(0,0,0 if t<0 else 3 if t<100 else 2))
case('K1 et K2 en même temps, K2 lâchée',lambda t:(0,0,0 if t<0 else 3 if t<100 else 1))
for e in (30,60,100): case(f'tête {e} ms en avance',(lambda e:lambda t:(0,0,1 if t>=-e else 0))(e))
for d in (0,1.5,2.3,2.5): case(f'aller-retours rapides, curseur fixe à {d} r',(lambda d:lambda t:('abs',80+(30 if t>0 else 0),192+(d*R if t>0 else 0),1 if t>=0 else 0))(d),L=60,spans=8,ms=60)
case('slider très court, tapé',lambda t:('abs',80,192,1 if 0<=t<30 else 0),L=20,ms=30)
for h in (10,20,40,60): case(f'slider de 80 ms, tenu {h} ms',(lambda h:lambda t:('abs',80,192,1 if 0<=t<h else 0))(h),L=40,ms=80)
rnd=random.Random(7)
for i in range(110):
    spans=rnd.choice((1,1,2,3)); L=rnd.choice((140,200,300)); ms=rnd.choice((250,400,700))
    late=int(rnd.gauss(0,45)); 
    A=rnd.uniform(.2,2.9); w=rnd.uniform(200,900); ph=rnd.uniform(0,6); gaps=[]
    for _ in range(rnd.choice((0,0,1,2))):
        a=rnd.uniform(0,ms*spans); gaps.append((a,a+rnd.uniform(1,60)))
    sw=rnd.uniform(0,ms*spans); second=rnd.random()<.3
    def fn(t,late=late,A=A,w=w,ph=ph,gaps=gaps,sw=sw,second=second):
        if t<late-3: return ('abs',80,192,0)
        if t<late: return ('abs',80,192,0)
        if t<=late+2: return ('abs',80,192,1)
        k=0 if any(a<=t<b for a,b in gaps) else (3 if second and sw<=t<sw+40 else 2 if second and t>=sw+40 else 1)
        e=min(1,(t-late)/120)
        return (0,A*R*math.sin(t/w*6.283+ph)*e,k)
    case(f'au hasard {i}',fn,L=L,spans=spans,ms=ms,lead=200,tail=100)

HEAD="osu file format v14\n\n[General]\nAudioFilename: none.mp3\nMode: 0\nStackLeniency: 0\n\n[Metadata]\nTitle:Slider check\nArtist:Ritsu\nCreator:Ritsu\nVersion:Sliders\n\n[Difficulty]\nHPDrainRate:0\nCircleSize:4\nOverallDifficulty:5\nApproachRate:9\nSliderMultiplier:1.4\nSliderTickRate:1\n\n[TimingPoints]\n"
import os
G=6; n=len(cases)
for g in range(G):
    a,b=n*g//G,n*(g+1)//G; off=cases[a]['start']-1500
    hi=cases[b]['start']-400 if b<n else 10**12
    sh=lambda l,k:','.join(str(int(v)-off) if j==k else v for j,v in enumerate(l.split(',')))
    d=f'sl/{g}'; os.makedirs(d,exist_ok=True)
    open(d+'/s.osu','w',newline='\n').write(HEAD+"\n".join(sh(l,0) for l in tps[a:b])+"\n\n[HitObjects]\n"+"\n".join(sh(l,2) for l in lines[a:b])+"\n")
    json.dump([dict(f,ms=f['ms']-off) for f in fr if off+1000<=f['ms']<hi],open(d+'/frames.json','w'))
    cs=[dict(c,start=c['start']-off) for c in cases[a:b]]; json.dump(cs,open(d+'/cases.json','w'))
    open(d+'/end','w').write(str(cs[-1]['start']+cs[-1]['dur']+500)); print(g,len(cs),open(d+'/end').read())
