import subprocess,os,time,shutil,glob,json,urllib.request,urllib.parse,concurrent.futures as cf,statistics
B={'before':os.path.abspath('old-pf'),'after':os.path.abspath('new-pf')}; os.makedirs('w',exist_ok=True)
def ff(*a): subprocess.run(['ffmpeg','-v','error','-y',*a],check=True)
C='examples/words-behind/clip.mp4'
ff('-stream_loop','-1','-i',C,'-t','600','-an','-c:v','libx264','-preset','ultrafast','-r','10','w/person10min.mp4')
ff('-f','lavfi','-i','testsrc2=s=640x360:r=10:d=600','-c:v','libx264','-preset','ultrafast','-pix_fmt','yuv420p','w/made10min.mp4')
ff('-i',C,'-an','-c','copy','w/clip.mp4')
for a in('90','180','270'): ff('-display_rotation',a,'-i',C,'-an','-c','copy',f'w/turned{a}.mp4')
L={'one':('iss061m2627771232_Live_Interviews_Jeanette_Epps_191004',120),'two':('jsc2021m000284_NASA_Astronaut_Candidate_Marcos_Berrios - Spanish Language',15),'three':('iss071m262191509_Expedition71_NASA_Astronauts_Dyson_and_Williams_Talk_with_Society_of_Women_Engineers_240806',240),'four':('GSFC_20141113_Volcanoes_m10183_Change_Clouds',15),'five':('iss072m260781259_Interviews_with_Expedition_73_Flight_Engineer_Jonny_Kim_250319',200),'six':('iss065m261891729_Expedition_65_WFLA_210708',150)}
def get(a):
    k,(i,t)=a
    try:
        h=json.load(urllib.request.urlopen('https://images-api.nasa.gov/asset/'+urllib.parse.quote(i),timeout=40))['collection']['items']; f=[x['href'] for x in h if x['href'].endswith('.mp4')]
        u=next((x for s in('~medium','~small','~mobile','~large','~orig') for x in f if s in x),f[0]); u=urllib.parse.quote(u.replace('http:','https:'),safe=':/~')
        subprocess.run(['ffmpeg','-v','error','-y','-ss',str(t),'-t','16','-i',u,'-an','-vf','scale=1280:-2,fps=30','-c:v','libx264','-crf','20','-pix_fmt','yuv420p',f'w/{k}.mp4'],check=True,timeout=300)
    except Exception as e: print('no clip',k,str(e)[:200])
with cf.ThreadPoolExecutor(3) as p: list(p.map(get,L.items()))
def hwm(pid):
    try: return next(int(l.split()[1]) for l in open(f'/proc/{pid}/status') if l.startswith('VmHWM'))/1024
    except Exception: return 0
def go(b,f,*more):
    shutil.rmtree('w/.postyframes',ignore_errors=True); t=time.time()
    p=subprocess.Popen([b,'facts',f,*more],stdout=open('out.txt','w'),stderr=subprocess.STDOUT); top=0; kids={}
    while p.poll() is None:
        top=max(top,hwm(p.pid))
        for k in open(f'/proc/{p.pid}/task/{p.pid}/children').read().split() if os.path.exists(f'/proc/{p.pid}/task/{p.pid}/children') else []: kids[k]=max(kids.get(k,0),hwm(k))
        time.sleep(.02)
    k=sorted(open(x,'rb').read() for x in glob.glob('w/.postyframes/physics/*'))
    return p.returncode,time.time()-t,top,max(kids.values(),default=0),open('out.txt').read(),k
for f in sorted(glob.glob('w/*.mp4')):
    o,n=(go(B[k],f) for k in('before','after')); size=sum(len(x) for x in o[5])
    print('BOXES',os.path.basename(f),'kept files',len(o[5]),len(n[5]),'bytes',size,'same to the last digit',o[5]==n[5] and size>0,'same words',o[4]==n[4],'codes',o[0],n[0])
for f in('w/person10min.mp4','w/made10min.mp4'):
    for k in('before','after'):
        r=[go(B[k],f) for _ in range(3)]
        print('LONG',f,k,'seconds',[round(x[1],1) for x in r],'program MB',[round(x[2]) for x in r],'ffmpeg MB',[round(x[3]) for x in r])
    r=go(B['after'],f,'--json'); print('LONG',f,'without looking for faces: seconds',round(r[1],1),'program MB',round(r[2]))
print('cores',os.cpu_count(),'load',os.getloadavg())
