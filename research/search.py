# Can SQLite find a name with a letter missing, in many languages? The titles are made up. python3 research/search.py > research/search.txt
import sqlite3,random,time,unicodedata as U
random.seed(2)
V={"English":"tide paper fox night garden lamplighter salt iron hours harbour cinder road whale moth season shore silver crane winter letter tower storm crown amber river signal ghost market velvet knife copper moon thunder valley ember witch orchard".split(),
"Vietnamese":"đêm vườn biển trăng rừng sông núi gió mưa lửa kiếm rồng hoa chim tuyết bóng đường thành phố ngọn đèn thuyền cáo giấy muối sắt mùa đông thư tháp bão".split(),
"Arabic":"ليل حديقة بحر قمر غابة نهر جبل ريح مطر نار سيف تنين زهرة طائر ثلج ظل طريق مدينة مصباح سفينة ثعلب ورق ملح حديد شتاء رسالة برج عاصفة تاج".split(),
"Russian":"ночь сад море луна лес река гора ветер дождь огонь меч дракон цветок птица снег тень дорога город фонарь корабль лиса бумага соль железо зима письмо башня".split(),
"Japanese":"夜 庭 海 月 森 川 山 風 雨 火 剣 竜 花 鳥 雪 影 道 町 灯台 船 きつね 紙 塩 鉄 冬 手紙 塔 嵐 王冠 ランプ ものがたり 少年 魔女".split(),
"Chinese":"夜晚 花园 大海 月亮 森林 河流 山脉 风暴 下雨 火焰 宝剑 巨龙 花朵 飞鸟 白雪 影子 道路 城市 灯塔 轮船 狐狸 纸张 食盐 钢铁 冬天 书信 高塔 皇冠 少年 女巫".split(),
"Korean":"밤 정원 바다 달 숲 강 산 바람 비 불꽃 검 용 꽃 새 눈 그림자 길 도시 등대 배 여우 종이 소금 강철 겨울 편지 탑 폭풍 왕관 소년 마녀".split(),
"Thai":"กลางคืน สวน ทะเล ดวงจันทร์ ป่า แม่น้ำ ภูเขา ลม ฝน ไฟ ดาบ มังกร ดอกไม้ นก หิมะ เงา ถนน เมือง ประภาคาร เรือ จิ้งจอก กระดาษ เกลือ เหล็ก ฤดูหนาว".split()}
nospace={"Japanese","Chinese","Thai"}
S=[];L=[];seen=set()
for l,w in V.items():
    n=0
    while n<2500:
        t=("の" if l=="Japanese" else "" if l in nospace else " ").join(random.sample(w,3))
        if t not in seen: seen.add(t);S.append(t);L.append(l);n+=1
def fold(s):
    s=U.normalize("NFKD",s).casefold().replace("đ","d"); s="".join(c for c in s if not U.category(c).startswith("M") or "\u3099"<=c<="\u309a" or "\u0e00"<=c<="\u0e7f")
    s=U.normalize("NFC",s); return "".join(chr(ord(c)-0x60) if "ァ"<=c<="ヶ" else c for c in s)
def grams(s):
    s=" "+fold(s)+" "; return {s[i:i+2] for i in range(len(s)-1)}|{s[i:i+3] for i in range(len(s)-2)}
hexed=lambda g:"x"+g.encode("utf-8").hex()
def bench(name,make,ask):
    d=sqlite3.connect(":memory:");make(d);res={}
    T=[]
    for l in V:
        ids=[i for i,x in enumerate(L) if x==l];r1=random.Random(5);hit=0
        for _ in range(40):
            i=r1.choice(ids);q=S[i];k=r1.randrange(1,len(q)-1);q=q[:k]+q[k+1:]   # one letter missing
            a=time.time();r=ask(d,q);T.append(time.time()-a);hit+=i in r
        res[l]=hit
    T.sort();print(name,res,"median ms",round(T[len(T)//2]*1000,1),"p95",round(T[int(len(T)*.95)]*1000,1))
    # one short word, two letters or fewer
    ok=sum(bool(ask(d,q)) for q in ["海","夜","龙","달","검","ลม","fox"]);print("   short words that find something:",ok,"of 7")
def m1(d): d.execute("create virtual table f using fts5(t,tokenize='trigram remove_diacritics 1')");d.executemany("insert into f(rowid,t) values(?,?)",enumerate(S))
def a1(d,q):
    g={q[i:i+3] for i in range(len(q)-2)}
    return [r[0] for r in d.execute("select rowid from f where f match ? order by bm25(f) limit 10",(" OR ".join('"%s"'%x for x in g),))] if g else []
def m2(d): d.execute("create virtual table f using fts5(t,content='',detail=full,tokenize='ascii')");d.executemany("insert into f(rowid,t) values(?,?)",((i," ".join(map(hexed,grams(s)))) for i,s in enumerate(S)))
def a2(d,q): return [r[0] for r in d.execute("select rowid from f where f match ? order by bm25(f) limit 10",(" OR ".join(map(hexed,grams(q))),))]
print(len(S),"titles, 8 languages, 40 searches each with one letter missing, found in top 10")
bench("SQLite's own threes ",m1,a1);bench("our folded pairs+threes",m2,a2)
# the same again, with one letter swapped for its neighbour, and only half a title typed
for name,make,ask in (("threes",m1,a1),("pairs+threes",m2,a2)):
    d=sqlite3.connect(":memory:");make(d);r1=random.Random(9);sw=half=0
    for _ in range(160):
        i=r1.randrange(len(S));q=S[i];k=r1.randrange(0,len(q)-1);sw+=i in ask(d,q[:k]+q[k+1]+q[k]+q[k+2:])
        q=S[i][:max(2,len(S[i])*2//3)];r=ask(d,q);half+=any(fold(q) in fold(S[j]) for j in r)
    print(name,"swapped neighbours",sw,"of 160; two thirds typed",half,"of 160")
