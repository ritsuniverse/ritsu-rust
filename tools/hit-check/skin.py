import os,zipfile
from PIL import Image,ImageDraw,ImageFilter
os.makedirs('T',exist_ok=True)
def ring(n,size,r,fill=None,line=None,w=0,blur=0):
    a=Image.new('RGBA',(size*4,)*2); d=ImageDraw.Draw(a); c=size*2; R=r*4
    d.ellipse((c-R,c-R,c+R,c+R),fill=fill,outline=line,width=w*4); a=a.resize((size,)*2,Image.LANCZOS)
    if blur: a=a.filter(ImageFilter.GaussianBlur(blur))
    a.save(f'T/{n}.png')
ring('hitcircle@2x',256,116,fill=(200,200,200,255)); ring('hitcircleoverlay@2x',256,118,line=(255,255,255,255),w=12)
ring('approachcircle@2x',256,120,line=(255,255,255,255),w=8); ring('lighting@2x',400,110,fill=(255,255,255,255),blur=40)
ring('cursor@2x',80,30,fill=(255,255,0,255)); ring('sliderb0@2x',256,110,line=(255,200,0,255),w=10); ring('sliderfollowcircle@2x',560,250,line=(0,255,255,255),w=12)
ring('sliderscorepoint@2x',32,14,fill=(255,255,255,255)); ring('reversearrow@2x',160,40,line=(255,0,255,255),w=20)
for i in range(10): 
    a=Image.new('RGBA',(60,90)); ImageDraw.Draw(a).rectangle((12+i,8,40,82),outline=(0,0,0,255),width=10); a.save(f'T/default-{i}@2x.png')
for n,c in (('hit300',(80,160,255,255)),('hit100',(80,255,80,255)),('hit50',(255,220,60,255)),('hit0',(255,40,40,255))):
    a=Image.new('RGBA',(160,80)); ImageDraw.Draw(a).rectangle((4,4,155,75),fill=c); a.save(f'T/{n}@2x.png')
open('T/skin.ini','w').write('[General]\nName: Hit check\nAuthor: Ritsu\nVersion: 2.5\nCursorExpand: 1\n\n[Colours]\nCombo1: 230,80,120\nCombo2: 80,200,160\n')
z=zipfile.ZipFile('T.zip','w')
for f in os.listdir('T'): z.write('T/'+f,f)
