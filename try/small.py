import json,os,re,subprocess,urllib.request,urllib.parse,concurrent.futures as cf
B={'before':os.path.abspath('old-pf'),'with 242':os.path.abspath('new-pf')}; D='w/'; os.makedirs(D,exist_ok=True); rows=json.load(open('try/count.json'))
def get(u): return urllib.request.urlopen(urllib.parse.quote(u,safe=':/~'),timeout=40).read()
def pic(a):
    n,(f,i,_)=a
    for _ in range(3):
        try:
            L=[x['href'].replace('http://','https://') for x in json.loads(get('https://images-api.nasa.gov/asset/'+i))['collection']['items']]
            u=next(x for s in('~medium.jpg','~large.jpg','~small.jpg','~orig.jpg','~thumb.jpg') for x in L if x.endswith(s))
            open(f'{D}{n}.jpg','wb').write(get(u))
            subprocess.run(['ffmpeg','-v','error','-y','-loop','1','-t','2','-i',f'{D}{n}.jpg','-vf',"scale='min(1920,iw)':'min(1920,ih)':force_original_aspect_ratio=decrease:force_divisible_by=2,fps=10",'-pix_fmt','yuv420p','-c:v','libx264','-crf','18',f'{D}{n}.mp4'],check=True); return n
        except Exception as e: err=e
    print('no clip',n,err)
with cf.ThreadPoolExecutor(6) as e: have=[n for n in e.map(pic,enumerate(rows)) if n is not None]
jobs=[]
for n in have:
    for w,h in((480,270),(320,180),(180,320),(160,90)):
        f=f'{D}{n}-{w}x{h}.html'; open(f,'w').write(f'<film width="1080" height="1920" fps="10"><scene id="a" duration="2s"><video src="{n}.mp4" style="position: absolute; left: 100px; top: 100px; width: {w}px; height: {h}px; object-fit: cover"></video><h1 style="position: absolute; left: 100px; top: 1200px; font-size: 80px">Only today</h1></scene></film>'); jobs.append((n,(w,h),f))
def go(j):
    r=[]
    for k in B:
        p=subprocess.run([B[k],'facts',j[2],'--at','1'],capture_output=True,text=True); r.append((p.returncode,[[float(x) for x in re.findall(r'-?\d+',l.split('  ',2)[-1])] for l in p.stdout.splitlines() if l.strip().startswith('face in')]))
    return j,r
def near(a,b):
    w=min(a[0]+a[2],b[0]+b[2])-max(a[0],b[0]); h=min(a[1]+a[3],b[1]+b[3])-max(a[1],b[1]); i=max(w,0)*max(h,0); return i/(a[2]*a[3]+b[2]*b[3]-i)
with cf.ThreadPoolExecutor(4) as e: R=list(e.map(go,jobs))
print('CLIPS',len(have),'failed',sum(x[0]!=0 for _,r in R for x in r))
for s in((480,270),(320,180),(180,320),(160,90)):
    r=[x for x in R if x[0][1]==s]; a=[b for _,x in r for b in x[0][1]]; c=[b for _,x in r for b in x[1][1]]
    lost=[(j[0],b) for j,x in r for b in x[0][1] if not any(near(b,y)>.4 for y in x[1][1])]; new=[(j[0],b) for j,x in r for b in x[1][1] if not any(near(b,y)>.4 for y in x[0][1])]
    print('BOX',s,'films',len(r),'faces before',len(a),'with 242',len(c),'lost',lost[:8],'new',new[:8],'films with a face',sum(bool(x[0][1]) for _,x in r),sum(bool(x[1][1]) for _,x in r))
sizes={tuple(json.load(open(p))['size']) for p in __import__('glob').glob(D+'.postyframes/clips/*/about.json')}; print('SIZES',len(sizes),sorted(sizes)[:12])
