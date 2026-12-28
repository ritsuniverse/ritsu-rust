import json,sys
sys.stdout.reconfigure(encoding='utf8')
N={'HitCircle':'tête','SliderHeadCircle':'tête','SliderTick':'tick','SliderRepeat':'retour','SliderTailCircle':'fin'}
for m in('nm','cl'):
    tot=bad=late=casebad=0; dts=[]
    for g in range(6):
        d=f'sl/{g}/'; cs=json.load(open(d+'cases.json')); lz=[]
        for l in open(d+f'w-{m}/out/judged.txt',encoding='utf8'):
            n,st,at,h,t=l.strip().split(';'); 
            if n!='Slider': lz.append((n,float(st),float(at),int(h)))
        rs=json.load(open(d+f'rs-{m}.json'))['judgements']
        for i,c in enumerate(cs):
            a=[x for x in lz if c['start']-1<=x[1]<=c['start']+c['dur']+1]
            a.sort(key=lambda x:(x[1],x[0]=='SliderTailCircle'))
            b={r[1]:r for r in rs if r[0]==i}
            heads=[x for x in a if x[0]=='SliderHeadCircle']; nest=[x for x in a if x[0]!='SliderHeadCircle']
            pairs=[(heads[0],b.get(0))]+[(x,b.get(k+1)) for k,x in enumerate(nest)]
            out=[]
            if len(b)!=len(a): out.append(f'nombre {len(a)} / {len(b)}')
            for x,r in pairs:
                if r is None: continue
                tot+=1
                if x[3]!=(r[3]>0): bad+=1; out.append(f"{N.get(x[0],x[0])}+{x[1]-c['start']:.0f}: lazer {'ok' if x[3] else 'RATÉ'} à {x[2]-c['start']:.0f}, Ritsu {'ok' if r[3]>0 else 'RATÉ'} à {r[2]-c['start']:.0f}")
                elif abs(x[2]-r[2])>1.01: late+=1; dts.append((round(r[2]-x[2],1),c['name'],N.get(x[0]),round(x[2]-c['start'])))
            if out: casebad+=1; print(m,g,c['name'],'|',' ; '.join(out))
    print('==',m,tot,'jugements,',bad,'différents,',casebad,'cas,',late,'à plus de 1 ms',dts[:8])
