import sys
from PIL import Image, ImageDraw
import os
OLD=os.path.abspath(os.path.dirname(os.path.abspath(__file__))+'/../../../../old_screenshot')+'/'
def comp(sid,theme='dark'):
    o=Image.open(OLD+f'{sid}.{theme}.png').convert('RGB'); r=Image.open(f'out/{sid}.{theme}.png').convert('RGB')
    def fit(im,mw=760,mh=560):
        s=min(mw/im.width,mh/im.height,1.0); return im.resize((max(1,int(im.width*s)),max(1,int(im.height*s))))
    a,b=fit(o),fit(r)
    c=Image.new('RGB',(a.width+b.width+30,max(a.height,b.height)+24),(90,90,90))
    c.paste(a,(5,20)); c.paste(b,(a.width+25,20))
    d=ImageDraw.Draw(c); d.text((5,4),f'OLD {o.size}',fill=(255,255,255)); d.text((a.width+25,4),f'RUST {r.size}',fill=(255,255,255))
    c.save(f'out/cmp-{sid}.png')
for s in sys.argv[1:]: comp(s)
