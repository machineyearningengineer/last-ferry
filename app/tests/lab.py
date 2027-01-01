"""Isolated Ferry checks against a fake catalogue. lab.py APP OUT SCENARIO. Never touches the real library."""
import http.server,threading,time,struct,zlib,sys,os,tempfile,subprocess,json,shutil,re
from pathlib import Path
HERE=Path(__file__).resolve().parents[2]
app,out,scene=Path(sys.argv[1]).resolve(),sys.argv[2],sys.argv[3]
BIN=os.environ.get('BIN',str(HERE/'target/release/ferry'))
log=[];t0=time.monotonic()
def png(w,h,c):
    k=lambda n,b:struct.pack('>I',len(b))+n+b+struct.pack('>I',zlib.crc32(n+b))
    return b'\x89PNG\r\n\x1a\n'+k(b'IHDR',struct.pack('>2I5B',w,h,8,2,0,0,0))+k(b'IDAT',zlib.compress((b'\0'+bytes(c)*w)*h))+k(b'IEND',b'')
DIGIT=[[int(c) for c in d] for d in ('75557','26227','71747','71717','55711','74717','74757','71122','75757','75717')]
def page(w,h,c,n):
    """One colour with a white frame and its number all the way down, so a picture says which pages are where."""
    k=lambda t,b:struct.pack('>I',len(b))+t+b+struct.pack('>I',zlib.crc32(t+b))
    dot,text=max(8,w//20),str(n);left=(w-dot*(4*len(text)-1))//2
    def row(y):
        if y<8 or y>=h-8:return b'\xff'*3*w
        line=bytearray(b'\xff'*24+bytes(c)*(w-16)+b'\xff'*24);r=(y%300-60)//dot
        if 0<=r<5:
            for i,d in enumerate(text):
                for b in range(3):
                    if DIGIT[int(d)][r]>>(2-b)&1:
                        x=left+dot*(4*i+b);line[3*x:3*(x+dot)]=b'\xff'*3*dot
        return bytes(line)
    return b'\x89PNG\r\n\x1a\n'+k(b'IHDR',struct.pack('>2I5B',w,h,8,2,0,0,0))+k(b'IDAT',zlib.compress(b''.join(b'\0'+row(y) for y in range(h)),1))+k(b'IEND',b'')
# Where the pages aren't all one shape: a wide one at 6, or a cover and credits around a strip. `late` pages take their time.
FLOW='down' if 'strip' in scene or scene.startswith('covers') else 'ltr' if 'ltr' in scene else 'rtl'
ODD=scene.startswith(('wide','covers'))
def shape(n):
    if scene.startswith('covers'):return (600,900) if n in(1,12) else (400,1400)
    return (1200,900) if n==6 else (600,900)
COL=[(20,130,130),(229,148,45),(147,80,150),(60,90,180),(180,60,60),(90,160,70)]
def feed(entries,title='Trial'):
    return f'<feed xmlns="http://www.w3.org/2005/Atom" xmlns:pse="http://vaemendis.net/opds-pse/ns"><title>{title}</title>{entries}</feed>'.encode()
class H(http.server.BaseHTTPRequestHandler):
    def log_message(s,*a):pass
    def do_GET(s):
        p=s.path;kind='application/atom+xml'
        m=re.match(r'/item/(\d+)/page/(\d+)',p)
        if m:
            c,n=int(m[1]),int(m[2]);log.append((round(time.monotonic()-t0,2),f'ch{c} p{n+1}'))
            if scene=='slow' and c==1 and n>=1:time.sleep(8)
            if ODD:
                if 'late' in scene and n+1 in((1,2,3,4,5) if FLOW=='down' else (1,2,3,6)):time.sleep(1.5)
                data,kind=page(*shape(n+1),COL[n%6],n+1),'image/png'
            else:data,kind=png(*((400,1400) if 'strip' in scene else (600,900)),COL[n%6]),'image/png'
        elif p.startswith('/series'):
            fl=FLOW
            data=feed(''.join(f'<entry><title>Chapter {c} · Group · Name {c}</title><link rel="http://opds-spec.org/acquisition" type="application/x-cbz" href="/item/{c}/c.cbz"/><link rel="http://vaemendis.net/opds-pse/stream" type="image/png" href="/item/{c}/page/{{pageNumber}}" pse:count="12"/></entry>' for c in (1,2,3)),'Series A')
        else:data=feed('<entry><title>Series A</title><link rel="subsection" type="application/atom+xml;kind=navigation" href="/series/a?flow=%s"/></entry>'%FLOW)
        try:
            s.send_response(200);s.send_header('Content-Type',kind);s.send_header('Content-Length',str(len(data)));s.end_headers();s.wfile.write(data)
        except OSError:pass
srv=http.server.ThreadingHTTPServer(('127.0.0.1',0),H);threading.Thread(target=srv.serve_forever,daemon=True).start()
with tempfile.TemporaryDirectory(prefix='ferrylab.') as d:
    d=os.path.realpath(d);home=d+'/h';data=home+'/Library/Application Support/ferry';tmp=d+'/t'
    for x in (data,tmp,home+'/Comics/Northbound/Chapter 1'):os.makedirs(x)
    env={**os.environ,'HOME':home,'CFFIXED_USER_HOME':home,'TMPDIR':tmp}
    for n in '12':shutil.copy(HERE/'app/assets/app/icon.png',home+f'/Comics/Northbound/Chapter 1/{n}.png')
    a=d+'/Probe.app';subprocess.run(['ditto',app,a],check=True)
    for k in ('CFBundleIdentifier','CFBundleName','CFBundleDisplayName'):subprocess.run(['plutil','-replace',k,'-string','page.lastferry.lab%d'%os.getpid() if 'Id' in k else 'FerryLab',a+'/Contents/Info.plist'],check=True)
    subprocess.run(['codesign','-fs','-',a],check=True,capture_output=True)
    def cli(*x,inp=None):return json.loads(subprocess.run([BIN,*x,home+'/Comics','--data',data,'--json'],env=env,input=inp,text=True,capture_output=True,check=True).stdout)
    cli('look')
    server=cli('connect','--name','Trial',inp=f'http://127.0.0.1:{srv.server_port}/\n')['at']
    series=cli('browse','--at',server)['folders'][0]['at'];books=[b['book'] for b in cli('browse','--at',series)['books']]
    def run(name,steps):
        s=f'resize:1120:800;wait:1200;wait-for:rail-open:4000;press:rail-open;wait-for:browse-source-{server}:3000;press:browse-source-{server};wait-for:there-{series}:5000;press:there-{series};wait-for:stream-{books[0]}:5000;'+steps
        # Each starts on the shelf, and not where the one before it stopped.
        more=['--exact-settings-dir',tempfile.mkdtemp(dir=d)]
        j=f'{out}-{name}'
        log.append((round(time.monotonic()-t0,2),'launch '+name))
        r=subprocess.run([a+'/Contents/MacOS/Ferry','--exact-background','--exact-appearance','light','--exact-probe',os.path.abspath(j+'.json'),'--exact-exit-after-probe','--exact-snapshot-png',os.path.abspath(j+'.png'),'--exact-script',s,*more],env=env,capture_output=True,text=True,timeout=80)
        try:
            q=json.load(open(j+'.json'));print(name,'missed',q['script']['missed'],[t for t in q['texts'] if ' of ' in t or 'left' in t][:8])
        except Exception as e:print(name,e,r.stderr[-600:])
    b=books;YES='wait-for:stream-continue:5000;press:stream-continue;' # the notice about streaming
    go=lambda n:f'press:page-entry;wait:500;type:page-number:{n};wait:200;submit:page-number;wait:1200;'
    if scene.startswith('wide'):
        o=f'press:stream-{b[0]};'+YES+f'wait:2500;'
        run('1',o);run('3',o+go(3));run('5',o+go(5));run('6',o+go(6));run('7',o+go(7)+go(1))
        run('shift',o+'press:options;wait:700;press:shift;wait:1500');run('shifted',o+go(3))
        print(''.join(f.read_text() for f in Path(home).rglob('online.json'))[-160:])
    elif scene.startswith('covers'):
        o=f'press:stream-{b[0]};'+YES+f'wait:3000;'
        run('top',o);run('there',o+go(6));up='wait-for:strip:3000;wait:900;scroll:strip:%d;wait:%d'
        # Page 5 comes while a piece of it is on the screen, and 4 while it's out of sight.
        for y in(9139,11400):
            for n in(300,3500):run(f'up-{y}-{n}',f'press:stream-{b[0]};'+YES+up%(y,n))
        run('end',o+'scroll:strip:99999;wait:2500;scroll:strip:99999;wait:2500')
    elif scene=='count-strip':
        # The count under a strip is read while it's still moving. It stops for good only in `still`.
        def count(name):
            q=json.load(open(f'{out}-{name}.json'));return [t for t in q['texts'] if re.fullmatch(r'\d+ of 12',t)][-1:]
        on=f'press:stream-{b[0]};'+YES+'wait:1800;';down=''.join(f'scroll:strip:{y};wait:50;' for y in range(1000,15001,500))
        run('before',on);run('going',on+down);run('still',on+down+'wait:1500')
        print('counts',count('before'),count('going'),count('still'))
        assert count('going')==count('still')!=count('before'),'the count waits for the strip to stop'
    elif scene=='slow':run('slow',f'press:stream-{b[0]};'+YES+f'wait-for:next:5000;press:next;wait:3000')
    else:
        run('first',f'press:stream-{b[0]};'+YES+f'wait:2000;press:page-entry;wait:600;type:page-number:7;wait:300;submit:page-number;wait:1500' if scene=='place' else f'press:stream-{b[0]};'+YES+f'wait:2000;scroll:strip:700;wait:700;scroll:strip:1400;wait:700;scroll:strip:2100;wait:1200')
        for f in Path(home).rglob('online*.json'):print(f.name,oct(f.stat().st_mode)[-3:],f.read_text()[:400])
        run('again',f'press:stream-{b[0]};'+YES+f'wait:2500')
    print(log)
    print('left on disk',[str(p)[len(d):] for p in Path(tmp).rglob('page.*')])
