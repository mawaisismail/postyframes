import difflib,json,os,re,subprocess,time,urllib.parse,urllib.request
P=os.path.abspath('target/release/postyframes'); OUT=os.path.abspath('seen'); os.makedirs(OUT,exist_ok=True); os.makedirs('w',exist_ok=True); os.chdir('w')
CLIPS={'epps':('iss061m2627771232_Live_Interviews_Jeanette_Epps_191004',120,None),'kim':('iss072m260781259_Interviews_with_Expedition_73_Flight_Engineer_Jonny_Kim_250319',200,None),'two':('iss071m262191509_Expedition71_NASA_Astronauts_Dyson_and_Williams_Talk_with_Society_of_Women_Engineers_240806',240,None),'berrios':('jsc2021m000284_NASA_Astronaut_Candidate_Marcos_Berrios - Spanish Language',15,'es')}
def run(*a):
    t=time.time(); o=subprocess.run(a,capture_output=True,text=True); return o.stdout+o.stderr+('' if o.returncode==0 else '\n[exit %d]'%o.returncode)
log=open(OUT+'/report.txt','w')
def say(*a):
    print(*a,flush=True); print(*a,file=log,flush=True)
get=lambda u:urllib.request.urlopen(u,timeout=90).read().decode('utf-8','replace')
plain=lambda w:re.sub(r"[^\w']",'',w.lower())
def hear(f,out,lang):
    e=run(P,'hear',f,'-o',out)
    if not os.path.exists(out): raise Exception('hear '+f+': '+e[-900:])
    return e,json.load(open(out))['words']
say(run(P,'fetch','voice','hearing')[-600:])
for name,(ident,at,lang) in CLIPS.items():
    try:
        q=urllib.parse.quote(ident); d=json.loads(get('https://images-api.nasa.gov/asset/'+q)); all=[i['href'] for i in d['collection']['items']]
        url=urllib.parse.quote([i for i in all if i.endswith('~medium.mp4')][0].replace('http://','https://'),safe=':/~%'); f=name+'.mp4'
        e=run('ffmpeg','-v','error','-y','-ss',str(at),'-t','60','-i',url,'-vf','scale=1280:-2,fps=30','-c:v','libx264','-preset','veryfast','-crf','20','-pix_fmt','yuv420p','-c:a','aac','-b:a','160k',f)
        say('\n########',name,e[:300]); subs=[i for i in all if i.endswith(('.srt','.vtt'))]; say('subtitles by NASA:',subs)
        if subs:
            t=get(urllib.parse.quote(subs[0].replace('http://','https://'),safe=':/~%')); sec=lambda x:sum(float(v.replace(',','.'))*60**i for i,v in enumerate(reversed(x.split(':')))); keep=[]
            for b in re.split(r'\n\s*\n',t.replace('\r','')):
                m=re.search(r'([\d:.,]+) --> ([\d:.,]+)',b)
                if m and sec(m[2])>at and sec(m[1])<at+60: keep.append(' '.join(b.split('\n')[b.split('\n').index(next(l for l in b.split('\n') if '-->' in l))+1:]))
            say('NASA:',' '.join(keep))
        e,W=hear(f,name+'.json',lang); say(e[:3500]); say('HEARD:',' '.join(w[0] for w in W))
        h=name+'.html'; say(run(P,'start',f,'-o',h)); say(run(P,'check',h)[:2500])
        page=open(h).read(); m=re.search(r'\n\s*drop="([^"]*)"',page); drops=[tuple(float(x.strip(' s')) for x in p.strip().split('-')) for p in m[1].split('|') if p.strip()] if m else []
        say(run(P,'render',h,'-o',name+'-film.mp4','--draft')[:300]); say(os.listdir('.')); open(name+'-whole.html','w').write(re.sub(r'drop="[^"]*"','drop=""',page)); say(run(P,'render',name+'-whole.html','-o',name+'-whole.mp4','--draft')[-300:])
        _,F=hear(name+'-film.mp4',name+'-film.json',lang); _,C=hear(name+'-whole.mp4',name+'-whole.json',lang)
        moved=lambda t:t-sum(b-a for a,b in drops if b<=t)
        want=[(w[0],moved(w[1]),moved(w[2])) for w in W if not any(a<=(w[1]+w[2])/2<=b for a,b in drops)]
        gone=[w for w in W if any(a<=(w[1]+w[2])/2<=b for a,b in drops)]
        say('words inside what was taken out:',gone); cuts=[moved(b) for a,b in drops]; say('cuts in the film at',[round(c,2) for c in cuts])
        def differ(A,B,tag):
            s=difflib.SequenceMatcher(None,[plain(w[0]) for w in A],[plain(w[0]) for w in B],autojunk=False); off=[]
            for k,i1,i2,j1,j2 in s.get_opcodes():
                if k=='equal': off+=[(A[i][0],A[i][1],B[i-i1+j1][1]-A[i][1]) for i in range(i1,i2)]
                else:
                    t=A[min(i1,len(A)-1)][1]; near=min([abs(t-c) for c in cuts] or [99]); say('  %s %s at %.2f s: "%s" -> "%s"%s'%(tag,k,t,' '.join(w[0] for w in A[i1:i2]),' '.join(w[0] for w in B[j1:j2]),'   <<< %.1f s from a cut'%near if near<1.2 else ''))
            v=sorted(abs(o[2]) for o in off); say('  %s: %d of %d words the same; time off: middle %.2f s, 95%% %.2f s, most %.2f s'%(tag,len(off),len(A),v[len(v)//2],v[int(len(v)*.95)],v[-1]))
            for o in off:
                if abs(o[2])>.3: say('     "%s" at %.2f is %.2f s off'%o)
        differ(want,F,'FILM'); differ([tuple(w) for w in W],C,'CONTROL without cuts')
        say(run(P,'captions',h,'-o',name+'.srt')[-300:])
        if os.path.exists(name+'.srt'): say(open(name+'.srt').read()[:2500])
        run(P,'sheet',h,'-o',f'{OUT}/{name}-sheet.png'); shots=[]
        for c in cuts[:4]:
            w=next((x for x in want if x[1]>=c+.02 and x[2]-x[1]>.12),None)
            if w: t=round((w[1]+w[2])/2,2); run(P,'still',h,'--at',str(t),'-o',f'{OUT}/{name}-{t}.png'); shots.append((t,w[0]))
        say('stills, with the word said there:',shots)
    except Exception as x: say('FAILED',name,repr(x))
