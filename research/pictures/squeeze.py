# Which picture format is smallest at the same visible quality? Real comic pages: Pepper&Carrot, David Revoy, CC BY 4.0.
import subprocess as sp, os, sys, tempfile, zlib, concurrent.futures as cf
art=sys.argv[1]; t=tempfile.mkdtemp(); GOAL=80
run=lambda *a: sp.run(a,check=True,capture_output=True,text=True).stdout
size=os.path.getsize
def score(ref,f):
    out=f+".png"; run("djxl",f,out) if f.endswith(".jxl") else run("magick",f,"-depth","8",out)
    s=float(run("ssimulacra2",ref,out).split()[0]); os.remove(out); return s
enc={"jpg":lambda r,q,o:run("magick",r,"-quality",str(q),o),
 "webp":lambda r,q,o:run("cwebp","-quiet","-m","6","-sharp_yuv","-q",str(q),r,"-o",o),
 "avif":lambda r,q,o:run("magick",r,"-quality",str(q),"-define","heic:speed=4","-define","heic:chroma=444",o),
 "jxl":lambda r,q,o:run("cjxl","-q",str(q),"-e","7",r,o)}
def best(ref,k):
    lo,hi,ans=30,100,None
    while lo<=hi:
        q=(lo+hi)//2; o=f"{ref}.{k}{q}.{k}"; enc[k](ref,q,o); s=score(ref,o); n=size(o); os.remove(o)
        if s>=GOAL: ans=(n,q,s); hi=q-1
        else: lo=q+1
    return ans
jobs=[]
with cf.ThreadPoolExecutor(6) as ex:
    refs=[]
    for i in (1,2,3,4):
        r=f"{t}/{i}.png"; run("magick",f"{art}/p{i}.jpg","-resize","1600x","-depth","8",r); refs.append(r)
    fut={(r,k):ex.submit(best,r,k) for r in refs for k in enc}
    tot={k:[fut[r,k].result() for r in refs] for k in enc}
    for k,v in tot.items(): print(f"colour {k}: "+(f"{sum(x[0] for x in v)//4//1024} KB a page, quality settings {[x[1] for x in v]}" if all(v) else f"never reached {GOAL}: {v}"))
    print(f"colour lossless png: {sum(map(size,refs))//4//1024} KB")
    # Black and white with printed dots: the same pages turned into pure black and white dots
    b={"png":0,"webp":0,"jxl":0}
    for i,r in enumerate(refs):
        d=f"{t}/bw{i}.png"; run("magick",r,"-colorspace","Gray","-ordered-dither","h8x8a","-type","bilevel","-define","png:compression-level=9",d); b["png"]+=size(d)
        run("cwebp","-quiet","-z","9",d,"-o",d+".webp"); b["webp"]+=size(d+".webp"); run("cjxl","-d","0","-e","8",d,d+".jxl"); b["jxl"]+=size(d+".jxl")
    for k,v in b.items(): print(f"dots exact {k}: {v//4//1024} KB a page")
    a=c=z=0; same=True
    for i in (1,2,3,4):
        j=f"{art}/p{i}.jpg"; run("cjxl","--lossless_jpeg=1",j,f"{t}/j{i}.jxl"); run("djxl",f"{t}/j{i}.jxl",f"{t}/j{i}.jpg"); d=open(j,"rb").read(); same&=d==open(f"{t}/j{i}.jpg","rb").read(); a+=len(d); c+=size(f"{t}/j{i}.jxl"); z+=len(zlib.compress(d,9))
    print(f"original jpg {a//4//1024} KB, stored as jxl {c//4//1024} KB ({100-c*100/a:.0f}% smaller), comes back byte for byte: {same}"); print(f"zipping the jpg saves {100-z*100/a:.1f}%")
sp.run(["rm","-r",t])
