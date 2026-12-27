# Can the real program find a name that was typed badly, in eight languages, and does a bigger shelf make it slower?
# The titles are made up. cargo build --release -p ferry && python3 research/search.py > research/search.txt
import json, os, random, shutil, subprocess, tempfile, time, zipfile
FERRY = os.path.join(os.path.dirname(__file__), "../target/release/ferry"); random.seed(2)
V={"English":"tide paper fox night garden lamplighter salt iron hours harbour cinder road whale moth season shore silver crane winter letter tower storm crown amber river signal ghost market velvet knife copper moon thunder valley ember witch orchard".split(),
"Vietnamese":"đêm vườn biển trăng rừng sông núi gió mưa lửa kiếm rồng hoa chim tuyết bóng đường thành phố ngọn đèn thuyền cáo giấy muối sắt mùa đông thư tháp bão".split(),
"Arabic":"ليل حديقة بحر قمر غابة نهر جبل ريح مطر نار سيف تنين زهرة طائر ثلج ظل طريق مدينة مصباح سفينة ثعلب ورق ملح حديد شتاء رسالة برج عاصفة تاج".split(),
"Russian":"ночь сад море луна лес река гора ветер дождь огонь меч дракон цветок птица снег тень дорога город фонарь корабль лиса бумага соль железо зима письмо башня".split(),
"Japanese":"夜 庭 海 月 森 川 山 風 雨 火 剣 竜 花 鳥 雪 影 道 町 灯台 船 きつね 紙 塩 鉄 冬 手紙 塔 嵐 王冠 ランプ ものがたり 少年 魔女".split(),
"Chinese":"夜晚 花园 大海 月亮 森林 河流 山脉 风暴 下雨 火焰 宝剑 巨龙 花朵 飞鸟 白雪 影子 道路 城市 灯塔 轮船 狐狸 纸张 食盐 钢铁 冬天 书信 高塔 皇冠 少年 女巫".split(),
"Korean":"밤 정원 바다 달 숲 강 산 바람 비 불꽃 검 용 꽃 새 눈 그림자 길 도시 등대 배 여우 종이 소금 강철 겨울 편지 탑 폭풍 왕관 소년 마녀".split(),
"Thai":"กลางคืน สวน ทะเล ดวงจันทร์ ป่า แม่น้ำ ภูเขา ลม ฝน ไฟ ดาบ มังกร ดอกไม้ นก หิมะ เงา ถนน เมือง ประภาคาร เรือ จิ้งจอก กระดาษ เกลือ เหล็ก ฤดูหนาว".split()}
NOSPACE = {"Japanese", "Chinese", "Thai"}
PNG = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0"
def titles(each):
    out = {}
    for l, w in V.items():
        some = set()
        while len(some) < each: some.add(("の" if l == "Japanese" else "" if l in NOSPACE else " ").join(random.sample(w, 3)))
        out[l] = sorted(some)
    return out
class Shelf:
    def __init__(self, names):
        self.dir = tempfile.mkdtemp(); os.mkdir(self.dir + "/c")
        for i, n in enumerate(names):
            with zipfile.ZipFile(f"{self.dir}/c/{n}.cbz", "w") as z: z.writestr("1.png", PNG + i.to_bytes(4, "big"))
        subprocess.run([FERRY, "look", self.dir + "/c", "--data", self.dir + "/d"], check=True, stdout=subprocess.DEVNULL)
        self.p = subprocess.Popen([FERRY, "mcp", "--full", self.dir + "/c", "--data", self.dir + "/d"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); self.took = []
    def find(self, words):
        ask = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "find", "arguments": {"words": words, "most": 10}, "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}}
        at = time.time(); self.p.stdin.write(json.dumps(ask) + "\n"); self.p.stdin.flush(); got = json.loads(self.p.stdout.readline()); self.took.append(time.time() - at)
        return [s["title"] for s in got["result"]["structuredContent"]["series"]]
    def times(self):
        t = sorted(self.took); self.took = []; return f"median {t[len(t) // 2] * 1000:.1f} ms, slowest in twenty {t[int(len(t) * .95)] * 1000:.1f} ms, worst {t[-1] * 1000:.1f} ms"
    def close(self): self.p.stdin.close(); self.p.wait(); shutil.rmtree(self.dir)

drop = lambda q, k: q[:k] + q[k + 1:]
swap = lambda q, k: q[:k] + q[k + 1] + q[k] + q[k + 2:]
for each in (250, 2500):
    T = titles(each); s = Shelf([n for some in T.values() for n in some]); r = random.Random(5)
    print(f"{each * len(T)} comics")
    for what, spoil in (("as written", lambda q, k: q), ("the first two thirds", lambda q, k: q[:max(2, len(q) * 2 // 3)]), ("one letter missing", drop), ("two letters swapped", swap)):
        hit = {}
        for l, some in T.items():
            for _ in range(40):
                q = r.choice(some); typed = spoil(q, r.randrange(1, len(q) - 1)); got = s.find(typed)
                hit[l] = hit.get(l, 0) + (q in got or (what == "the first two thirds" and any(g.startswith(typed) for g in got)))
        missed = {l: 40 - n for l, n in hit.items() if n < 40}
        print(f"  {what}: {sum(hit.values())} of {40 * len(T)} in the first ten{f', missed {missed}' if missed else ''}. {s.times()}")
    short = ["海", "夜", "龙", "달", "검", "ลม", "fox", "a", "sea"]
    print(f"  short words that find something: {sum(bool(s.find(q)) for q in short)} of {len(short)}. {s.times()}")
    s.close()
