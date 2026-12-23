// Two websites and one community, all inside this page. The rules are the real community program.
const box = document.querySelector("#waiting"), boss = await make(), about = "a".repeat(64), at = "https://community.example"
const club = community({ id: boss.id }, { door: "open", seal: () => "{}" })
room = async (u, o) => { try { return o?.method === "POST" ? new Response(await club.hear(o.body), { status: 202 }) : new Response(JSON.stringify(club.about(about))) } catch (e) { return new Response(e.message, { status: 403 }) } }
const tags = ["#talk1", "#talk2"].map(id => { const t = document.createElement("ferry-comments"); for (const [k, v] of Object.entries({ about, in: boss.id, at })) t.setAttribute(k, v); document.querySelector(id).append(t); return t })
const queue = () => { const w = club.waiting(); box.replaceChildren(...w.map(c => { const m = JSON.parse(JSON.parse(c.raw).body), p = document.createElement("p"), yes = document.createElement("button"); p.textContent = `${m.name}: ${m.say}`; yes.textContent = "Show it"; yes.type = "button"; yes.onclick = () => say(boss, at, boss.id, "show", { comment: c.id }); p.append(yes); return p })); if (!w.length) box.textContent = "Nothing waiting. A newcomer’s first comment lands here." }
club.ears.add({ write: () => setTimeout(() => { tags.forEach(t => t.refresh?.()); queue() }) }); queue()
