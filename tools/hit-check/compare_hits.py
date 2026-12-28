# Rows: osu!lazer, Ritsu, difference. s-*: circles, m-*: miss, l-*: slider.
import os
SHIFT=int(os.environ.get('RITSU_SHIFT','0'))
from PIL import Image,ImageDraw,ImageChops,ImageStat
ms=lambda t:f'{t:07.1f}.png'
def crop(c,k,t,b):
    # Ritsu 0.5.2 drew the playfield 8 units (12 pixels here) too high: RITSU_SHIFT=12 lines it up.
    if c=='rs': b=(b[0],b[1]-SHIFT,b[2],b[3]-SHIFT)
    return Image.open(f'{c}-{k}/{ms(t)}').convert('RGB').crop(b)
C=(520,144,760,384); SL=(310,252,970,492)
def sheet(k,times,b,out,z=1):
    w,h=int((b[2]-b[0])*z),int((b[3]-b[1])*z)
    im=Image.new('RGB',(len(times)*(w+2),3*(h+2)+14),(70,0,70)); d=ImageDraw.Draw(im)
    for i,t in enumerate(times):
        a,r=crop('lz',k,t,b),crop('rs',k,t,b); x=ImageChops.difference(a,r)
        for j,p in enumerate((a,r,x)): im.paste(p.resize((w,h),Image.LANCZOS),(i*(w+2),14+j*(h+2)))
        d.text((i*(w+2)+4,1),f'{t:.0f}  diff {sum(ImageStat.Stat(x).mean)/3:.2f}',fill=(255,255,255))
    im.save(out)
if __name__=='__main__':
    for k in ('T-on-lit','T-off-dark','A-on-lit','A-on-dark','A-off-dark'):
        sheet(k,[1980,2000,2020,2060,2100,2160,2220,2350,2750],C,f's-{k}.png',.8)
        sheet(k,[9500,9560,10000,10060,10500,10560,10660,11500,11560,11660],SL,f'l-{k}.png',.3)
        sheet(k,[6490,6510,6550,6590,6630,6670,6770,6890],C,f'm-{k}.png',.8)
