"""Draws the wand, the car and its pieces of `assets/effects`. Run it from the root of the repository."""
import math, random
random.seed(7)
D,B,S,L='#2b1d2e','#2f7fd1','#215c9c','#8cc2f5'
def r(x,y,w,h,c): return f'<path fill="{c}" d="M{x} {y}h{w}v{h}h-{w}z"/>'
def g(*p): return ''.join(p)
HEAD='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" shape-rendering="crispEdges">\n  <!-- {}: drawn for this project. AGPL-3.0-only. -->\n'
def save(n,w,h,what,style,body):
    open(f'assets/effects/{n}.svg','w').write(HEAD.format(w,h,what)+'  <style>\n'+''.join('    '+l+'\n' for l in style)+'  </style>\n'+''.join('  '+l+'\n' for l in body)+'</svg>\n')
def wheel(cx,cy):
    rows=[(-6,2),(-5,4),(-4,5),(-3,5),(-2,6),(-1,6),(0,6),(1,6),(2,5),(3,5),(4,4),(5,2)]
    t=''.join(f'M{cx-h} {cy+y}h{2*h}v1h-{2*h}z' for y,h in rows)
    return f'<path fill="#1f1a24" d="{t}"/>'+r(cx-3,cy-3,6,6,'#c9ced6')+r(cx-1,cy-3,2,6,'#7f8794')+r(cx-3,cy-1,6,2,'#7f8794')
star=lambda x,y,c: f'<path fill="{c}" d="M{x+2} {y}h1v1h1v1h1v1h-1v1h-1v1h-1v-1h-1v-1h-1v-1h1v-1h1z"/>'
def seat(): return r(32,7,6,9,D)+r(33,8,4,8,'#a8432f')+r(33,8,4,1,'#d86a4f')
def shield(): 
    p=''.join(r(x,y,3,2,D)+r(x+1,y,1,2,'#cfeaff') for x,y in[(63,13),(62,11),(61,9),(60,7),(59,5)])
    return p
def steering(): return r(55,10,2,5,D)+r(56,12,3,2,D)
def rear():  # boot and wheel arch
    return r(18,14,16,1,D)+r(17,15,1,1,D)+r(16,16,1,11,D)+r(17,16,17,11,B)+r(18,15,16,1,L)+r(17,22,17,5,S)+r(17,27,17,1,D)
def door(): return r(34,14,24,14,D)+r(35,16,22,11,B)+r(35,16,22,1,L)+r(35,22,22,5,S)+r(37,18,4,1,D)+star(45,17,'#f2c14e')
def front(): return r(58,14,15,1,D)+r(73,15,2,1,D)+r(75,16,1,11,D)+r(58,16,17,11,B)+r(58,15,15,1,L)+r(58,22,17,5,S)+r(58,27,17,1,D)+r(66,18,6,1,S)
def lamp(): return r(73,17,3,4,D)+r(74,18,2,2,'#ffe27a')
def tail(): return r(16,17,2,4,'#e2402f')
def bump_f(): return r(73,24,4,3,'#c9ced6')+r(73,26,4,1,'#7f8794')
def bump_r(): return r(14,24,4,3,'#c9ced6')+r(14,26,4,1,'#7f8794')
def lid_open(): return r(29,2,4,13,D)+r(30,3,2,11,B)+r(30,3,1,11,L)
def hole(): return r(18,13,12,3,D)+r(19,14,10,2,'#120c14')
shell=[seat(),shield(),steering(),rear(),door(),front(),lamp(),tail(),bump_f(),bump_r()]
save('car-open',80,36,'A conjured car with its boot open',['#lid { transform-origin: 30px 14px; animation: lid 600ms ease-out forwards; }','@keyframes lid { 0% { transform: rotate(-80deg); } 60% { transform: rotate(8deg); } 100% { transform: rotate(0deg); } }'],
 shell+[hole(),f'<g id="lid">{lid_open()}</g>',wheel(28,30),wheel(64,30)])
save('car-shut',80,36,'The same with its boot shut',['#car { transform-origin: 40px 36px; animation: slam 250ms ease-out forwards; }','@keyframes slam { 0% { transform: scale(1, 0.9); } 60% { transform: scale(1, 1.03); } 100% { transform: scale(1, 1); } }'],
 ['<g id="car">']+shell+[wheel(28,30),wheel(64,30),'</g>'])
smoke=lambda i,x,y,s,c: f'<g class="smoke s{i}">{r(x+1,y,s,s+2,c)}{r(x,y+1,s+2,s,c)}</g>'
save('car-runs',80,36,'The same at full speed',[
 '.back { transform-origin: 28px 30px; animation: spin 240ms linear infinite; }','.front { transform-origin: 64px 30px; animation: spin 240ms linear infinite; }',
 '.smoke { animation: smoke 480ms linear infinite; }','.s1 { animation-delay: -160ms; } .s2 { animation-delay: -320ms; }',
 '.line { animation: line 300ms linear infinite; }','.l1 { animation-delay: -100ms; } .l2 { animation-delay: -200ms; }',
 '@keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }',
 '@keyframes smoke { 0% { transform: translate(6px, 0); opacity: 1; } 100% { transform: translate(-6px, -6px); opacity: 0; } }',
 '@keyframes line { 0% { transform: translateX(6px); opacity: 0; } 30% { opacity: 1; } 100% { transform: translateX(-4px); opacity: 0; } }'],
 [smoke(0,7,29,3,'#d9d2cc'),smoke(1,8,30,2,'#b9a8a0'),smoke(2,6,28,4,'#eee8e2'),
  f'<g class="line">{r(4,12,9,1,"#8a7f86")}</g>',f'<g class="line l1">{r(6,17,7,1,"#8a7f86")}</g>',f'<g class="line l2">{r(3,22,9,1,"#8a7f86")}</g>']
 +shell+[f'<g class="back">{wheel(28,30)}</g>',f'<g class="front">{wheel(64,30)}</g>'])
# wand
save('wand',24,24,'A wand that conjures',['#wand { transform-origin: 4px 20px; animation: wave 450ms ease-in-out infinite; }','.spark { animation: spark 450ms ease-out infinite; }','.b { animation-delay: -150ms; } .c { animation-delay: -300ms; }',
 '@keyframes wave { 0%, 100% { transform: rotate(-14deg); } 50% { transform: rotate(24deg); } }','@keyframes spark { 0% { transform: translate(0, 0); opacity: 1; } 100% { transform: translate(4px, 3px); opacity: 0; } }'],
 ['<g id="wand">'+''.join(r(3+i,19-i,2,2,'#5a3a2a' if i>2 else '#f4efe9') for i in range(11))+'<path fill="#e08a00" d="M15 2h2v3h3v2h-1v1h-1v3h-2v-1h-2v1h-2V8h-1V7h-1V5h5z"/><path fill="#ffe27a" d="M15 4h2v2h1v1h-1v2h-2V8h-2V6h2z"/></g>',
  f'<g class="spark">{r(18,9,2,2,"#ffe27a")}</g>',f'<g class="spark b">{r(12,12,1,1,"#c77dff")}{r(19,3,1,1,"#c77dff")}</g>',f'<g class="spark c">{r(15,12,2,2,"#8cc2f5")}{r(8,6,1,1,"#ffe27a")}</g>'])
# poof
def puff(x,y,s,c,l): return r(x+s//4,y,s-2*(s//4),s,c)+r(x,y+s//4,s,s-2*(s//4),c)+r(x+s//4,y+s//4,s//3,s//4,l)
st=['.p { animation: grow 600ms ease-out forwards; }','@keyframes grow { 0% { transform: scale(0.8); opacity: 1; } 45% { transform: scale(1.1); opacity: 1; } 100% { transform: scale(1.35); opacity: 0; } }']; bd=[]
for i,(x,y,s) in enumerate([(8,24,22),(24,12,24),(42,8,26),(58,16,24),(66,28,20),(20,28,20),(40,26,24)]):
    st.append(f'#p{i} {{ transform-origin: {x+s//2}px {y+s//2}px; }}'); bd.append(f'<g id="p{i}" class="p">{puff(x,y,s,"#e9ddf5" if i%2 else "#d3bfe8","#ffffff")}</g>')
for i in range(9):
    a=math.pi*(i/8); dx,dy=round(math.cos(a)*26),-round(math.sin(a)*14)
    st.append(f'#t{i} {{ animation: t{i} 600ms ease-out forwards; }}'); st.append(f'@keyframes t{i} {{ 0% {{ transform: translate(0, 0); opacity: 1; }} 70% {{ opacity: 1; }} 100% {{ transform: translate({dx}px, {dy}px); opacity: 0; }} }}')
    bd.append(f'<g id="t{i}">{star(43,26,["#ffe27a","#c77dff","#8cc2f5"][i%3])}</g>')
save('poof',90,50,'Out of nothing',st,bd)
# crash: pieces fly by gravity, bounce on the floor and fade. Numbers from a small simulation.
OX,OY,FL,T=44,34,70,2.6
st,bd=[],[]
def fly(i,art,cx,cy,rad,vx,vy,spin,fade=2.1,grav=95,bounce=.42):
    cx,cy=cx+OX,cy+OY; x,y,a=cx,cy,0.; N=520; dt=T/N; keep=[(0,x,y,a)]; hit=False
    for k in range(1,N+1):
        vy+=grav*dt; x+=vx*dt; y+=vy*dt; a+=spin*dt
        b=False
        if y>FL-rad and vy>0:
            y=FL-rad; b=True; vy=-vy*bounce if vy>9 else 0; vx*=.72; spin*=.6
            if vy==0: vx*=.985; spin*=.9
        if x>119-rad: x=119-rad; vx=-abs(vx)*.6
        if (b and vy!=0) or k%26==0: keep.append((k/N,x,y,a))
    fs=[]
    for t,x,y,a in keep:
        o=1 if t*T<fade else max(0,1-(t*T-fade)/(T-fade))
        fs.append(f'{t*100:.1f}% {{ transform: translate({x-cx:.1f}px, {y-cy:.1f}px) rotate({a:.0f}deg); opacity: {o:.2f}; }}')
    st.append(f'#c{i} {{ transform-origin: {cx}px {cy}px; animation: c{i} {int(T*1000)}ms linear forwards; }}'); st.append(f'@keyframes c{i} {{ '+' '.join(fs)+' }')
    bd.append(f'<g id="c{i}"><g transform="translate({OX} {OY})">{art}</g></g>')
n=0
def add(*a,**k):
    global n; fly(n,*a,**k); n+=1
add(rear(),25,21,7,-34,-38,-70); add(door(),46,21,7,-22,-62,160); add(front(),66,21,7,-9,-30,-50)
add(seat(),35,12,5,-30,-74,-260); add(shield(),62,10,5,-14,-84,320); add(steering(),57,13,3,-40,-90,-500)
add(wheel(28,30),28,30,6,-46,-34,-420,bounce=.6); add(wheel(64,30),64,30,6,-26,-70,-300,bounce=.6)
add(lid_open(),31,8,5,-50,-66,380); add(lamp(),74,19,2,-18,-78,400); add(tail(),17,19,2,-20,-50,-300)
add(bump_f(),75,25,2,-30,-58,500); add(bump_r(),16,25,2,-14,-44,-420)
for k in range(12):
    x,y=random.randint(54,70),random.randint(6,18); s=random.choice([1,2,2]); add(r(x,y,s,s,random.choice(['#cfeaff','#8cc2f5','#ffffff'])),x+s/2,y+s/2,1,random.uniform(-62,-4),random.uniform(-95,-35),random.uniform(-700,700),fade=1.4)
for k in range(12):
    x,y=random.randint(66,75),random.randint(12,26); add(r(x,y,2,2,random.choice(['#ffe27a','#ff9a2e','#e2402f'])),x+1,y+1,1,random.uniform(-90,-10),random.uniform(-100,-10),0,fade=.5,grav=120)
for k in range(6):
    x,y,s=40+k*6,12+random.randint(0,10),random.choice([12,14,16]); i=f'm{k}'; cx,cy=x+OX+s//2-8,y+OY+s//2
    st.append(f'#{i} {{ transform-origin: {cx}px {cy}px; animation: {i} {1300+k*200}ms ease-out forwards; }}')
    st.append(f'@keyframes {i} {{ 0% {{ transform: translate(0, 0) scale(0.4); opacity: 0.95; }} 30% {{ opacity: 0.9; }} 100% {{ transform: translate({-4-k*3}px, {-20-k*3}px) scale(1.5); opacity: 0; }} }}')
    bd.append(f'<g id="{i}">{puff(cx-s//2,cy-s//2,s,["#6b6470","#8d8590","#4b4550"][k%3],"#aaa3ad")}</g>')
save('crash',120,70,'The car against the side of the display, in pieces',st,bd)
