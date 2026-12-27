import json,math,os,re,struct,subprocess,urllib.parse,urllib.request
P=os.path.abspath('target/release/postyframes'); OUT=os.path.abspath('seen'); os.makedirs(OUT,exist_ok=True); os.makedirs('w',exist_ok=True); os.chdir('w')
CLIPS={'epps':('iss061m2627771232_Live_Interviews_Jeanette_Epps_191004',120),'kim':('iss072m260781259_Interviews_with_Expedition_73_Flight_Engineer_Jonny_Kim_250319',200),'berrios':('jsc2021m000284_NASA_Astronaut_Candidate_Marcos_Berrios - Spanish Language',15),'sayer':('GSFC_20141113_Volcanoes_m10183_Change_Clouds',15),'two':('iss071m262191509_Expedition71_NASA_Astronauts_Dyson_and_Williams_Talk_with_Society_of_Women_Engineers_240806',240),'pair65':('iss065m261891729_Expedition_65_WFLA_210708',150)}
def run(*a): 
    o=subprocess.run(a,capture_output=True,text=True); return o.stdout+o.stderr
log=open(OUT+'/report.txt','w')
def say(*a):
    print(*a); print(*a,file=log)
def levels(f):
    raw=subprocess.run(['ffmpeg','-v','error','-i',f,'-vn','-af','highpass=f=90','-ac','1','-ar','16000','-f','f32le','-'],capture_output=True).stdout
    w=struct.unpack('<%df'%(len(raw)//4),raw); n=160
    return [10*math.log10(sum(v*v for v in w[i:i+n])/n+1e-10) for i in range(0,len(w)-n,n)]
for name,(ident,at) in CLIPS.items():
    try:
        d=json.load(urllib.request.urlopen('https://images-api.nasa.gov/asset/'+urllib.parse.quote(ident),timeout=60))
        url=[i['href'] for i in d['collection']['items'] if i['href'].endswith('~medium.mp4')][0].replace('http://','https://')
        url=urllib.parse.quote(url,safe=':/~%')
        f=name+'.mp4'
        e=run('ffmpeg','-v','error','-y','-ss',str(at),'-t','40','-i',url,'-vf','scale=1920:-2,fps=30','-c:v','libx264','-preset','veryfast','-crf','20','-pix_fmt','yuv420p','-c:a','aac','-b:a','160k',f)
        say('########',name,e[:300])
        for kind,more in (('',[]),('-up',['--size','1080x1920'])):
            h=name+kind+'.html'; say(run(P,'start',f,'-o',h,*more)); page=open(h).read()
            say(run(P,'check',h)[:900]); run(P,'sheet',h,'-o',f'{OUT}/{name}{kind}-sheet.png')
        page=open(name+'.html').read(); m=re.search(r'drop="([^"]*)"',page)
        L=levels(f); top=sorted(L)[int(len(L)*.9)]; say('speech level (90%%) %.0f dB, quietest 5%% %.0f dB'%(top,sorted(L)[len(L)//20]))
        for p in (m[1].split('|') if m else []):
            a,b=[float(x.strip(' s')) for x in p.strip().split('-')]
            part=L[int(a*100):int(b*100)]; show=lambda t:' '.join('%d'%(max(L[i:i+5])-top) for i in range(max(0,int((t-.4)*100)),min(len(L)-5,int((t+.4)*100)),5))
            say('out %.2f-%.2f loudest inside %.0f dB under speech\n   around its start %s\n   around its end   %s'%(a,b,top-max(part),show(a),show(b)))
        fc=run(P,'facts',name+'.html'); say('\n'.join(l for l in fc.splitlines() if 'cut at' in l))
    except Exception as x: say('FAILED',name,repr(x))
