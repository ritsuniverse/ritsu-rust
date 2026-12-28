import json
# A row of circles, each judged differently, then sliders; the cursor leaves right after each hit.
objs=[];fr=[]
def frame(ms,x,y,k): fr.append(dict(ms=float(ms),pos=[float(x),float(y)],keys=k))
AWAY=(20,370)
frame(0,*AWAY,0)
lines=[]
for i,(late,kind) in enumerate([(0,'300'),(70,'100'),(105,'50'),(None,'miss'),(-30,'300early')]):
    t=2000+i*1500; x,y=256,120
    lines.append(f"{x},{y},{t},{5 if i%2==0 else 1},0,0:0:0:0:")
    if late is None: continue
    h=t+late
    frame(h-20,*AWAY,0);frame(h-1,x,y,0);frame(h,x,y,1);frame(h+10,x,y,0);frame(h+12,*AWAY,0)
t=9500
lines.append(f"116,192,{t},6,0,L|396:192,2,280")   # 2 spans, 1000 ms each, ticks each 500
import math
frame(t-20,*AWAY,0);frame(t-1,116,192,0)
for k in range(0,2001,8):
    p=k/1000; p=p if p<=1 else 2-p
    frame(t+k,116+280*p,192,1)
frame(t+2010,116,192,0);frame(t+2012,*AWAY,0)
frame(15000,*AWAY,0)
osu="""osu file format v14

[General]
AudioFilename: none.mp3
Mode: 0
StackLeniency: 0

[Metadata]
Title:Hit check
Artist:Ritsu
Creator:Ritsu
Version:Hits

[Difficulty]
HPDrainRate:0
CircleSize:4
OverallDifficulty:5
ApproachRate:8
SliderMultiplier:1.4
SliderTickRate:1

[TimingPoints]
0,500,4,1,0,80,1,0

[HitObjects]
"""+"\n".join(lines)+"\n"
open('hits.osu','w',newline='\n').write(osu)
json.dump(fr,open('frames.json','w'))
print(len(fr))
