"""What you keep, in the real Mac app: stars, a highlight, notes and a drawing. keep.py APP OUT, with LOOK=dark for the dark theme. A throwaway home, never the real library."""
import json,os,re,subprocess,sys,tempfile
from pathlib import Path
here=Path(__file__).resolve().parent;app,out=Path(sys.argv[1]).resolve(),os.path.abspath(sys.argv[2])
BIN=os.environ.get('BIN',str(here.parent.parent/'target/release/ferry'))
with tempfile.TemporaryDirectory(prefix='ferrykeep.') as d:
    d=os.path.realpath(d);home=d+'/h';data=home+'/Library/Application Support/ferry';tmp=d+'/t'
    for x in (data,tmp,home+'/Comics'):os.makedirs(x)
    env={**os.environ,'HOME':home,'CFFIXED_USER_HOME':home,'TMPDIR':tmp}
    boxes=subprocess.run(['sh',str(here/'words.sh'),home+'/Comics'],check=True,capture_output=True,text=True).stdout.strip().splitlines()[-1]
    a=d+'/Probe.app';subprocess.run(['ditto',str(app),a],check=True)
    for k in ('CFBundleIdentifier','CFBundleName','CFBundleDisplayName'):subprocess.run(['plutil','-replace',k,'-string','page.lastferry.keep%d'%os.getpid() if 'Id' in k else 'FerryKeep',a+'/Contents/Info.plist'],check=True)
    subprocess.run(['codesign','-fs','-',a],check=True,capture_output=True)
    def cli(name,*x):
        r=subprocess.run([BIN,name,*x,'--data',data,'--json'],env=env,text=True,capture_output=True)
        if r.returncode:raise SystemExit(f'{name}: {r.stderr or r.stdout}')
        return json.loads(r.stdout)
    C=home+'/Comics'
    cli('look',C);w=cli('shelf',C)['works'][0];r=w['release'];s=cli('series',C)['series'][0]['id']
    def note(*x):return cli('note',r,C,'--page','1',*x)
    n=note('--quote','The tide went out and took','--boxes',boxes,'--note','The whole book in one line')['id']
    note('--line',' '.join(f'{2000+i*60} {5000+int(500*__import__("math").sin(i/6))}' for i in range(100)),'--pen','45')
    note('--note','Read this one again in winter')
    cli('mark',r,C,'--whole')
    # The folder a person would choose, kept the way the app keeps it.
    notes=home+'/Notes';os.makedirs(notes);os.makedirs(home+'/Library/Application Support/page.lastferry.app');keep=d+'/keep.swift'
    Path(keep).write_text('import Foundation\nlet a=CommandLine.arguments\ntry URL(filePath:a[1]).bookmarkData().write(to:URL(filePath:a[2]))\n')
    subprocess.run(['swift',keep,notes,home+'/Library/Application Support/page.lastferry.app/ferry-notebook'],check=True,capture_output=True)
    def run(name,steps,look=os.environ.get('LOOK','light')):
        j=f'{out}-{name}'
        try:p=subprocess.run([a+'/Contents/MacOS/Ferry','--exact-background','--exact-appearance',look,'--exact-probe',j+'.json','--exact-exit-after-probe','--exact-snapshot-png',j+'.png','--exact-script','resize:1000:800;wait:1500;'+steps],env=env,capture_output=True,text=True,timeout=60)
        except subprocess.TimeoutExpired:return print(name,'timed out')
        try:q=json.load(open(j+'.json'));print(name,'missed',q['script']['missed'],q['texts'][:14])
        except Exception as e:print(name,e,p.stderr[-600:])
    names=sys.argv[3:]
    read=f'wait-for:series-{s}:4000;press:series-{s};wait-for:begin:3000;wait:500;press:begin;wait:900;'
    # It opens where it was left, so only the first look at the page has to find its way there.
    page='wait:2200;'
    all={'shelf':'','read':read+page,'menu':page+'press:reader-links;wait:700','desk':page+'press:reader-links;wait:500;press:reader-write;wait:1500','starred':'press:other;wait:500;press:marks;wait:1200','notes':'press:other;wait:500;press:notes;wait:1200'}
    all['pen']=all['desk']+';press:tool-pen;wait:600'
    for name in names or ['starred','notes','read','menu','desk','pen']:run(name,all[name])
    # What the app wrote there by itself.
    for f in sorted(Path(notes).rglob('*')):
        if f.is_file():print('---',f.relative_to(notes));print(f.read_text())
