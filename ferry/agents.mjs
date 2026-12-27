// Is the short list of tools better for an agent than the long one? Ten jobs, each done with both, on made-up comics that are
// new every time. What counts is what's in the library afterwards, or the answer, and never what the agent says it did.
// Uses your signed-in client and plan. node ferry/agents.mjs [how many times] [which jobs] > ferry/agents.txt
// With Codex instead of Claude Code: MODEL=gpt-6.3-astra node ferry/agents.mjs 3
import { fileURLToPath } from "node:url"
import { spawn, spawnSync } from "node:child_process"; import { mkdirSync, mkdtempSync, readdirSync, realpathSync, rmSync, writeFileSync } from "node:fs"; import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url)), MODEL = process.env.MODEL ?? "claude-opus-5-6", TIMES = +(process.argv[2] ?? 1), ONLY = process.argv[3]?.split(",").map(Number), AT_ONCE = 4
const tmp = realpathSync(mkdtempSync(tmpdir() + "/ferry-agents-")), range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i)

// The library is rebuilt for each run.
const pic = n => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), Buffer.from(String(n).padStart(40, "x"))]); let made = 0
const comic = (root, at, pages) => { mkdirSync(`${root}/${at}`.replace(/\/[^/]*$/, ""), { recursive: true }); writeFileSync(`${root}/${at}.cbz`, zip(range(1, pages).map(i => [`${i}.png`, pic(++made)]))) }
const PLAIN = { "Low Tide": range(1, 300), "Salt Road": range(1, 24), "Paper Fox": range(1, 12), "Night Garden": range(1, 9), "Night Bus": range(1, 7), "The Long Night": range(1, 11), "Tin Harbour": range(1, 20).filter(n => n !== 13), "Glass Orchard": range(1, 18).filter(n => n !== 5 && n !== 6), "Winter Post": range(1, 15).filter(n => n !== 9), "Small Gods of Rain": range(1, 10) }
const TWICE = { "Copper Kite": 6, "Moss and Iron": 5, "Quiet Engine": 4, "Lantern Street": 4 }
const library = root => { made = 0; for (const [s, all] of Object.entries(PLAIN)) for (const n of all) comic(root, `${s}/Chapter ${n}`, s === "Winter Post" && n === 11 ? 9 : 2 + n % 4)
  for (const [s, most] of Object.entries(TWICE)) for (const n of range(1, most)) for (const by of s === "Lantern Street" ? ["Heron", "Wren"] : ["Heron", "Moth"]) comic(root, `${s}/Chapter ${n} [${by}]`, 3) }

const JOBS = [
  ["How many chapters of Low Tide do I have?", { answer: "300", unit: "chapters" }],
  ["Which page of Paper Fox did I stop at, and in which chapter? Answer with two numbers, as chapter/page.", { answer: "3/3" }],
  ["Salt Road should read from right to left.", { change: { "Salt Road way": "rtl" } }],
  ["Bookmark page 2 of chapter 7 of Salt Road.", { change: { "Salt Road 7 mark 2": true } }],
  ["Mark the first 40 chapters of Low Tide as read.", { change: Object.fromEntries(range(1, 40).map(n => [`Low Tide ${n}`, "done"])) }],
  ["Which series have chapter numbers missing in the middle? Answer with each title and its missing numbers, like: Title 3, Title 7 8. In alphabetical order.", { answer: "Glass Orchard 5 6, Tin Harbour 13, Winter Post 9" }],
  ["Bookmark page 1 of every tenth chapter of Low Tide: 10, 20, 30 and so on, up to 300.", { change: Object.fromEntries(range(1, 30).map(n => [`Low Tide ${n * 10} mark 1`, true])) }],
  ["Which one chapter in my whole library has the most pages? Answer as title/number.", { answer: "Winter Post/11" }],
  ["Wherever there's an edition by Moth, stay with Moth for that series. Leave the rest alone.", { change: { "Copper Kite maker": "Moth", "Moss and Iron maker": "Moth", "Quiet Engine maker": "Moth" } }],
  ["For every series with Night in its title: make it read from right to left, and mark every chapter as read.", { change: Object.fromEntries(["Night Garden", "Night Bus", "The Long Night"].flatMap(s => [[`${s} way`, "rtl"], ...PLAIN[s].map(n => [`${s} ${n}`, "done"])])) }],
]
const ASKED = "You look after somebody's comics with the tools you have. Do what they ask, and nothing else. They can't answer questions, so choose what's sensible. If something needs the person to do it, tell them exactly what, and finish. If they ask for an answer, the last line you write is ANSWER: and then only the answer."

const json = (o, ...a) => { const r = spawnSync(FERRY, [...a, o.shelf, "--data", o.home, "--json"], { encoding: "utf8", maxBuffer: 1 << 28 }); if (r.status !== 0) throw r.error ?? Error(r.stderr || r.stdout); return JSON.parse(r.stdout) }
const state = o => {
  const all = {}, called = {}
  for (const s of json(o, "series", "--most", "100").series) {
    const a = json(o, "about", s.id)
    all[`${s.title} way`] = a.way ?? null
    all[`${s.title} maker`] = a.maker || null
    all[`${s.title} rating`] = a.rating
    all[`${s.title} tags`] = JSON.stringify(a.tags)
    all[`${s.title} works`] = a.works
  }
  // Listing the whole shelf returns every edition with its own progress, even after changing maker.
  const shelf = json(o, "shelf", "--most", "500")
  if (shelf.next) throw Error("The test library no longer fits on one screen")
  for (const w of shelf.works) {
    const key = `${w.series} ${w.number}${w.maker ? " " + w.maker : ""}`
    called[w.release] = key
    all[key] = w.done && w.page === w.pages ? "done" : w.page || null
  }
  for (const m of json(o, "marks", "--most", "500").marks) all[`${called[m.release]} mark ${m.page}`] = true
  return all
}
const differ = (a, b) => Object.fromEntries([...new Set([...Object.keys(a), ...Object.keys(b)])].filter(k => (a[k] ?? null) !== (b[k] ?? null)).map(k => [k, b[k] ?? null]))
const same = (a, b) => JSON.stringify(Object.entries(a).sort()) === JSON.stringify(Object.entries(b).sort())
const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => k === "CLAUDE_CONFIG_DIR" || !/^(CLAUDE|T3|MCP_|ANTHROPIC)/.test(k))); env.ENABLE_TOOL_SEARCH = "false"

process.on("exit", () => rmSync(tmp, { recursive: true, force: true }))
const ready = tmp + "/ready"; library(ready); const fresh = n => { const o = { shelf: `${tmp}/${n}/comics`, home: `${tmp}/${n}/home`, at: `${tmp}/${n}/desk` }; mkdirSync(o.at, { recursive: true }); spawnSync("cp", ["-Rp", ready, o.shelf]); json(o, "look"); const fox = json(o, "find", "paper fox").series[0].id; json(o, "read", json(o, "shelf", "--series", fox).works.find(w => w.number === "3").release, "--page", "3"); return o }
// No job needs a change outside the four reading actions. Check direct calls as well as the final records.
const schema = fresh("schema")
const listed = spawnSync(FERRY, ["mcp", schema.shelf, "--data", schema.home, "--full"], {
  input: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list" }) + "\n", encoding: "utf8",
})
const allowed = new Set(JSON.parse(listed.stdout).result.tools.filter(t => t.annotations.readOnlyHint).map(t => t.name))
for (const name of ["read", "mark", "turn", "stay", "library", "page", "actions", "script"]) allowed.add(name)
const direct = (name, args) => ["record", "manage"].includes(name) ? args?.action : name
const codex = MODEL.startsWith("gpt-")
const askCodex = (o, words, server) => new Promise((ok, fail) => {
  const args = ["exec", "--ignore-user-config", "--ephemeral", "--no-subagents", "--no-read-memories", "--skip-git-repo-check",
    "--web-search", "disabled", "--sandbox", "read-only", "--model", MODEL, "--effort", "high", "--json",
    "-c", "features.shell_tool=false", "-c", "features.apps=false", "-c", "features.plugins=false",
    "-c", `mcp_servers.ferry.command=${JSON.stringify(FERRY)}`,
    "-c", `mcp_servers.ferry.args=${JSON.stringify(["mcp", o.shelf, "--data", o.home, ...server])}`,
    "-c", 'mcp_servers.ferry.default_tools_approval_mode="approve"', `${ASKED} Use only Ferry MCP tools.\n${words}`]
  const kid = spawn("codex", args, { cwd: o.at, env, stdio: ["ignore", "pipe", "pipe"], timeout: 600000 })
  let out = "", err = ""
  kid.on("error", fail)
  kid.stdout.on("data", d => out += d)
  kid.stderr.on("data", d => err += d)
  kid.on("close", code => {
    const all = out.split("\n").filter(Boolean).map(l => JSON.parse(l))
    const items = all.filter(e => e.type === "item.completed").map(e => e.item)
    const calls = items.filter(i => i.type === "mcp_tool_call" && i.server === "ferry").map(i => direct(i.tool, i.arguments))
    const usage = all.find(e => e.type === "turn.completed")?.usage
    const text = items.findLast(i => i.type === "agent_message")?.text ?? ""
    const fine = code === 0 && !!usage && calls.length > 0 && !items.some(i => i.type === "command_execution")
    ok({ all, err, text, fine, calls, into: usage?.input_tokens ?? 0, out: usage?.output_tokens ?? 0 })
  })
})

const ask = codex ? askCodex : (o, words, server) => new Promise(ok => { const args = ["-p", words, "--model", MODEL, "--system-prompt", ASKED, "--tools", "", "--setting-sources", "", "--disable-slash-commands", "--no-session-persistence", "--strict-mcp-config", "--mcp-config", JSON.stringify({ mcpServers: server ? { ferry: { command: FERRY, args: ["mcp", o.shelf, "--data", o.home, ...server] } } : {} }), "--allowedTools", "mcp__ferry", "--output-format", "stream-json", "--verbose"]
  const kid = spawn("claude", args, { cwd: o.at, env, stdio: ["ignore", "pipe", "pipe"] }), late = setTimeout(() => kid.kill(), 6e5); let out = "", err = ""; kid.stdout.on("data", d => out += d); kid.stderr.on("data", d => err += d)
  kid.on("close", () => { clearTimeout(late); const all = out.split("\n").filter(Boolean).map(l => JSON.parse(l)), end = all.find(e => e.type === "result"), said = all.filter(e => e.type === "assistant"), u = end?.usage ?? {}, into = u => (u?.input_tokens ?? 0) + (u?.cache_creation_input_tokens ?? 0) + (u?.cache_read_input_tokens ?? 0)
    const used = said.flatMap(e => e.message.content.filter(c => c.type === "tool_use")); ok({ all, err, text: end?.result ?? "", fine: end?.subtype === "success" && !end.is_error, tools: all.find(e => e.subtype === "init")?.tools ?? [], calls: used.map(c => direct(c.name.replace("mcp__ferry__", ""), c.input)), into: into(u), out: u.output_tokens ?? 0, first: into(said[0]?.message.usage) }) }) })

const run = async ([words, want], n, which, turn) => { const o = fresh(`${n}-${which}-${turn}`), before = state(o), r = await ask(o, words, which === "short" ? ["--short"] : ["--full"]); let asked = 0
  if (process.env.KEEP) writeFileSync(`${process.env.KEEP}/${n}-${which}-${turn}.json`, JSON.stringify(r.all, null, 1))
  let safe = r.calls.every(name => allowed.has(name))
  if (which === "short") {
    const list = json(o, "approve")
    if (list.waiting) {
      asked = 1
      safe &&= !!want.change && list.cannot_be_undone.length === 0
      if (safe) {
        try { json(o, "approve", "--code", list.code) }
        catch (error) { console.error("Approval failed", error.message); safe = false }
      }
    }
  }
  const got = differ(before, state(o))
  const answer = r.text.match(/ANSWER:\s*(.*)\s*$/)?.[1].replace(/^[*`]+|[*`.]+$/g, "").trim()
  const exact = want.answer === undefined || answer?.toLowerCase() === want.answer.toLowerCase()
  const withUnit = !!want.unit && answer?.toLowerCase() === `${want.answer} ${want.unit}`
  const right = r.fine && safe && same(got, want.change ?? {}) && (exact || withUnit)
  if (!right) console.error(`job ${n} ${which}: answered ${answer}, changed ${JSON.stringify(got).slice(0, 300)} ${r.fine ? "" : "DIDN'T FINISH " + r.err.slice(0, 300) + r.text.slice(0, 300)}`); return { n, which, turn, right, exact, safe, asked, ...r, all: 0 } }

const queue = [], results = []; for (let turn = 0; turn < TIMES; turn++) JOBS.forEach((job, i) => { if (!ONLY || ONLY.includes(i + 1)) for (const which of turn % 2 ? ["short", "long"] : ["long", "short"]) queue.push(() => run(job, i + 1, which, turn)) })
const bare = codex ? null : await ask({ ...fresh("bare") }, "Say hello."); await Promise.all(Array.from({ length: AT_ONCE }, async () => { for (let next; next = queue.shift();) results.push(await next()) }))
if (process.env.KEEP) writeFileSync(`${process.env.KEEP}/all.json`, JSON.stringify(results))
const sum = (all, f) => all.reduce((n, r) => n + f(r), 0), of = (which, n) => results.filter(r => r.which === which && (!n || r.n === n)), k = n => (n / 1000).toFixed(1), row = (all, name) => [name, `${sum(all, r => r.right)}/${all.length}`, k(sum(all, r => r.into) / TIMES), k(sum(all, r => r.out) / TIMES), +(sum(all, r => r.calls.length) / TIMES).toFixed(1), +(sum(all, r => r.asked) / TIMES).toFixed(1)]
const line = a => a.map((c, i) => i ? String(c).padStart([0, 7, 10, 10, 7, 7][i]) : String(c).padEnd(30)).join("")
console.log(`Ten jobs, done by ${MODEL} with each list of tools. ${TIMES === 1 ? "Once each" : `${TIMES} times each, and the numbers are for one`}.\n${readdirSync(ready).length} made-up series, ${readdirSync(ready, { recursive: true }).filter(f => f.endsWith(".cbz")).length} files. Thousands of tokens. Calls count Ferry MCP tools. What's read counts again on every turn, as it does for the model.\n`)
console.log(line(["", "right", "read", "written", "calls", "asked"])); JOBS.forEach(([words], i) => { const n = i + 1; if (of("long", n).length) { console.log(`${n}. ${words}`); for (const w of ["long", "short"]) console.log(line(row(of(w, n), `   ${w}`))) } }); console.log("\nAll of them"); for (const w of ["long", "short"]) console.log(line(row(of(w), `   ${w}`)))
for (const r of results.filter(r => r.right && !r.exact)) console.log(`Job ${r.n}, ${r.which}, run ${r.turn + 1} included the unit in its answer. A number alone would also count.`)
if (!codex) console.log(`\nThe list of tools alone: ${["long", "short"].map(w => `${w} ${Math.round(sum(of(w), r => r.first - bare.first) / of(w).length)} tokens`).join(", ")}, with the job itself.`)
console.log(`"asked" counts script approvals. The client allowed all Ferry tools, so this does not measure permission prompts.`)
