// A new version takes over while people are being served, checked from outside. node ferry/update.test.mjs
import { fileURLToPath } from "node:url"
import { spawn, spawnSync } from "node:child_process"
import { createHash, randomBytes } from "node:crypto"
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs"
import { get } from "node:http"
import { connect } from "node:net"
import { tmpdir } from "node:os"
import { zip } from "../prototype/onefile.mjs"
import { own } from "./invited.mjs"

const FERRY = process.env.FERRY ?? fileURLToPath(new URL("../target/release/ferry", import.meta.url)), SH = fileURLToPath(new URL("../site/online/install.sh", import.meta.url))
const tmp = mkdtempSync(tmpdir() + "/ferry-update-"), nap = ms => new Promise(ok => setTimeout(ok, ms)); let bad = 0, p, why = ""
process.on("exit", () => { p?.kill("SIGKILL"); rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }) })
const T = (name, ok, more = "") => { bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${name}${more ? ` (${more})` : ""}`) }
const until = async (ok, ms = 25000) => { for (const end = Date.now() + ms; Date.now() < end; await nap(50)) if (await ok()) return true; return false }
const picture = n => Buffer.concat([Buffer.from("\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x03\x20\0\0\x04\xb0", "latin1"), randomBytes(n)]), BIG = 12e6

/* Taking over. */
mkdirSync(`${tmp}/bin`); mkdirSync(`${tmp}/ann`); writeFileSync(`${tmp}/ann/Low Tide.cbz`, zip([["1.png", picture(BIG)], ["2.png", picture(20000)]]))
const me = `${tmp}/bin/ferry`, swap = make => { make(`${me}-new`); chmodSync(`${me}-new`, 0o755); renameSync(`${me}-new`, me) }
if (!process.argv.includes("--installer-only")) {
swap(at => copyFileSync(FERRY, at)); let said = "", moaned = ""
p = spawn(me, ["share", `${tmp}/ann`, "--port", "0", "--data", `${tmp}/data`]); p.stdout.on("data", d => said += d); p.stderr.on("data", d => moaned += d)
await until(() => own(said)); const page = own(said), { port, pathname: way } = new URL(page), times = () => said.split("Now ferry").length - 1
const ask = (path, agent) => new Promise(ok => get({ host: "127.0.0.1", port, path: way + path, agent }, r => { const all = []; r.on("data", d => all.push(d)); r.on("end", () => { if (r.statusCode !== 200) why = `it said ${r.statusCode}`; ok(r.statusCode === 200 && Buffer.concat(all)) }); r.on("error", e => { why = e.code; ok(false) }) }).on("error", e => { why = e.code; ok(false) }))
const print = JSON.parse(await ask("/works")).works[0].cover
{ const again = spawnSync(FERRY, ["share", `${tmp}/ann`, "--port", String(port), "--data", `${tmp}/data`], { encoding: "utf8" }); T("sharing it twice says where it already is", again.status === 2 && again.stderr.includes(`${page}/`), again.stderr.trim()) }
let on = true, asked = 0, failed = 0, longest = 0
const crowd = Array.from({ length: 8 }, async () => { while (on) { const at = Date.now(), ok = await ask("/works", false); asked++; failed += !ok; longest = Math.max(longest, Date.now() - at) } })
// Somebody on a slow line, who's halfway through a page when it happens.
const slow = new Promise(ok => { let n = 0; const s = connect(port, "127.0.0.1", () => s.write(`GET ${way}/f/${print} HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\nConnection: close\r\n\r\n`)); s.on("data", d => { n += d.length; s.pause(); setTimeout(() => s.resume(), 8) }); s.on("close", () => ok(n)); s.on("error", () => ok(-1)) })
await nap(300); swap(at => copyFileSync(FERRY, at))
T("a new version takes over by itself", await until(() => times() === 1), `${asked} asked meanwhile`); T("and says where your page is, in case the old one had none", said.split("Now ferry")[1].includes(`${page}/`))
await nap(500); T("it's the same process, on the same port", p.exitCode === null && !!await ask("/works"), why)
const got = await slow; T("somebody halfway through a page gets all of it", got > BIG, `${got} bytes`)
const attempts = `${tmp}/attempts`
swap(at => writeFileSync(at, `#!/bin/sh\necho tried >> "${attempts}"\necho no; exit 3\n`))
T("one that can't open your folder never takes over, and it says so", await until(() => /can't open this folder/.test(moaned)) && times() === 1 && !!await ask("/works"))
const count = () => existsSync(attempts) ? readFileSync(attempts, "utf8").trim().split("\n").length : 0
T("the same failed build is retried while the old one still serves", await until(() => count() >= 2, 7000) && times() === 1 && !!await ask("/works"))
T("three failed starts stop retries and explain how to recover", await until(() => /replace the file to try again/i.test(moaned), 8000) && count() === 3 && times() === 1 && !!await ask("/works"))
// A stuck check must not block a replacement that arrives while it is running.
const checking = `${tmp}/checking`
swap(at => writeFileSync(at, `#!/bin/sh\necho $$ > "${checking}"\nexec sleep 20\n`))
T("a stalled check leaves the old server available", await until(() => existsSync(checking) && readFileSync(checking, "utf8").trim(), 5000) && times() === 1 && !!await ask("/works"))
// A replacement gets a fresh budget. This one recovers on its second try without another file change.
const transient = `${tmp}/first-start`
swap(at => writeFileSync(at, `#!/bin/sh\nif [ ! -e "${transient}" ]; then touch "${transient}"; exit 3; fi\nexec "${FERRY}" "$@"\n`))
T("replacing a stalled check reaps it promptly", await until(() => {
  if (!existsSync(checking)) return false
  const pid = Number(readFileSync(checking, "utf8"))
  if (!Number.isSafeInteger(pid) || pid < 1) return false
  try { process.kill(pid, 0); return false } catch (error) { return error.code === "ESRCH" }
}, 5000))
T("a replacement can recover from a transient failure on the same port", await until(() => times() === 2, 12000) && existsSync(transient) && count() === 3 && !!await ask("/works"))
await nap(300); on = false; await Promise.all(crowd)
T("nobody who called while it happened was turned away", failed === 0 && asked > 100, `${asked} calls, ${failed} failed, the longest took ${longest} ms`)
p.kill("SIGTERM"); T("it stops when it's told to", await until(() => p.exitCode !== null || p.signalCode !== null, 3000))

}

/* Choosing a build. A pretend curl says what's out there. GitHub once put the older of two builds from one day first, and what somebody writes about a build is only words. */
const listed = builds => builds.map(([tag_name, published_at]) => ({ tag_name, created_at: "2028-01-01T00:00:00Z", assets: [{ created_at: "2028-01-01T00:00:00Z" }], published_at, body: '"tag_name": "v9.9.9", "published_at": "2029-01-01T00:00:00Z"' }))
const EDGE = [["v0.2.0-edge.20270102.gfff0000", "2027-01-02T08:00:00Z"], ["v0.2.0-edge.20270102.gabc1234", "2027-01-02T19:00:00Z"]], out = (...builds) => writeFileSync(`${tmp}/list`, JSON.stringify(listed(builds), null, 2)), last = "2027-01-03T00:00:00Z"
out(...EDGE, ["v0.1.1", "2027-01-01T00:00:00Z"])
writeFileSync(`${tmp}/bin/curl`, `#!/bin/sh\ncase "$*" in *releases/latest*) echo "https://x/releases/tag/$LATEST" ;; *per_page*) cat "${tmp}/list" ;; *) echo "$*" >>"$LOG"; exit 22 ;; esac\n`, { mode: 0o755 })
const pick = (have, latest, more = {}) => { const log = `${tmp}/log`; rmSync(log, { force: true }); const r = spawnSync("sh", [SH], { encoding: "utf8", env: { PATH: `${tmp}/bin:${process.env.PATH}`, HOME: tmp, LATEST: latest, LOG: log, FERRY_HAVE: have, ...more } }); const kept = existsSync(log) ? "fetched anyway" : /newest/.test(r.stdout) ? "says it's the newest" : r.status === 0 && (r.stdout === `You already have ${have}\n` ? "same" : r.stdout.startsWith(`Staying on ${have}. `) && "stays"); return /   (\d\S+)\n/.exec(r.stdout)?.[1] ?? (kept || `stopped: ${r.stderr.trim()}`) }
const P = (name, ...picks) => T(name, picks.every(([got, want]) => got === want), picks.filter(([got, want]) => got !== want).map(([got, want]) => `${got}, not ${want}`).join("; "))
P("stale metadata cannot replace a later Edge build of the same version",
  [pick("0.2.0-edge.202701031200.gaaa0000", "", { FERRY_EDGE:"1" }), "stays"])
P("an update goes to the newest release", [pick("0.1.0", "v0.1.1"), "0.1.1"], [pick("0.9.0", "v0.10.0"), "0.10.0"])
P("an edge build goes on to its own release", [pick("0.1.0-edge.20261223.g36ea060", "v0.1.0"), "0.1.0"], [pick("0.1.0-edge.202612231405.g36ea060", "v0.1.0"), "0.1.0"])
P("if you have it, it does nothing and doesn’t say it’s the newest", [pick("0.1.1", "v0.1.1"), "same"], [pick("0.1.0", "v0.1.1", { FERRY_TAG: "v0.1.0" }), "same"])
P("it never goes back to an older one by itself", [pick("0.2.0-edge.20270101.gabc0000", "v0.1.1"), "0.2.0-edge.20270102.gabc1234"])
P("you can choose last night’s, or any one", [pick("0.1.0", "v0.1.1", { FERRY_EDGE: "1" }), "0.2.0-edge.20270102.gabc1234"], [pick("0.1.1", "v0.1.1", { FERRY_TAG: "v0.1.0" }), "0.1.0"])
writeFileSync(`${tmp}/list`, JSON.stringify(listed(EDGE))); P("of two with one number it takes the one published last, however GitHub lists them", [pick("0.2.0-edge.20270102.gfff0000", ""), "0.2.0-edge.20270102.gabc1234"])
// A fix for an older version comes out after a newer one.
for (const fix of ["v0.1.2", "v0.1.2-edge.202701030000.gfed4321"]) {
  const latest = fix.includes("-") ? "v0.1.1" : fix
  out([fix, last], ...EDGE); P(`${fix} published last doesn’t hide a newer build`, [pick("0.2.0-edge.20270101.gabc0000", latest), "0.2.0-edge.20270102.gabc1234"], [pick("0.2.0-edge.20270102.gabc1234", latest), "same"], [pick("0.1.1", latest, { FERRY_EDGE: "1" }), "0.2.0-edge.20270102.gabc1234"], [pick("", ""), "0.2.0-edge.20270102.gabc1234"])
  out([fix, last]); P(`nor does ${fix} replace one, if it’s all there is`, [pick("0.2.0-edge.20270102.gabc1234", latest), "stays"], [pick("0.2.0", latest, { FERRY_EDGE: "1" }), "stays"])
}
out(["v0.9.1", last], ["v0.10.0-edge.202701021900.gabc1234", "2027-01-02T19:00:00Z"]); P("ten comes after nine", [pick("0.10.0-edge.202701010000.gabc0000", "v0.9.1"), "0.10.0-edge.202701021900.gabc1234"], [pick("0.9.0", "v0.9.1", { FERRY_EDGE: "1" }), "0.10.0-edge.202701021900.gabc1234"])
out(["v0.2.0", last], ...EDGE); P("a release comes after its own edge builds", [pick("0.2.0", "v0.2.0", { FERRY_EDGE: "1" }), "same"], [pick("0.2.0-edge.20270102.gabc1234", "v0.2.0", { FERRY_EDGE: "1" }), "0.2.0"])
out(...EDGE); P("and never goes back to one", [pick("0.2.0", "v0.2.0", { FERRY_EDGE: "1" }), "stays"])
out(["v0.1.2", last], ["v0.3.0-edge.202701021900.gabc1234", "2027-01-02T19:00:00Z"], ["v0.2.0", "2027-01-02T00:00:00Z"]); P("somebody on a release only gets an edge build by asking", [pick("0.2.0", "v0.1.2"), "same"], [pick("0.2.0", ""), "same"], [pick("0.1.9", ""), "0.2.0"], [pick("0.2.0", "v0.1.2", { FERRY_EDGE: "1" }), "0.3.0-edge.202701021900.gabc1234"])
// Recovery runs wholly offline. A waiting replacement holds the same lock an online install needs.
{
  const bin = tmp + "/recovery folder", live = bin + "/ferry", saved = bin + "/.ferry-previous", stage = bin + "/.ferry-update"
  mkdirSync(bin)
  const executable = (path, body) => { writeFileSync(path, "#!/bin/sh\n" + body + "\n"); chmodSync(path, 0o755) }
  const current = "0.2.0-edge.20270102.gabc1234"
  const reader = (version, onVersion = "") => `if [ "$1" = version ]; then
${onVersion}
echo ferry ${version}
exit 0
fi
[ "$HOME" = "$(pwd -P)" ] && [ "$HOME" = "$TMPDIR" ] && [ "$HOME" = "$XDG_DATA_HOME" ] || exit 3
case "$HOME" in */.ferry-update/test) ;; *) exit 4 ;; esac
[ -z "$LOG" ] || exit 5
exec "${FERRY}" "$@"`
  executable(live, reader(current))
  const initial = readFileSync(live, "utf8")
  const log = tmp + "/restore-requests"
  const env = { HOME: tmp, PATH: tmp + "/bin:" + process.env.PATH, FERRY_DIR: bin, FERRY_RUNNING: current, FERRY_HAVE: current, FERRY_RESTORE: "1", LOG: log }
  const run = more => spawnSync("sh", [SH], { encoding:"utf8", timeout:5000, env:{...env, ...more} })
  const intact = () => readFileSync(live, "utf8") === initial && !existsSync(stage)
  T("no recovery copy leaves the install alone", run().status !== 0 && intact())
  executable(saved, "exit 2")
  T("a failed startup leaves the install alone", run().status !== 0 && intact())
  executable(saved, reader("0.1.0"))
  T("another writer finishing first invalidates the old version", run({FERRY_RUNNING:"0.1.0"}).status !== 0 && intact())
  executable(tmp + "/bin/cp", "exit 1")
  const low = run()
  rmSync(tmp + "/bin/cp")
  T("a failed staging copy explains disk space and keeps both programs", low.status !== 0 && /free space/.test(low.stderr) && intact() && existsSync(saved))
  const broken = why => {
    executable(saved, 'if [ "$1" = version ]; then echo ferry 0.1.0; exit 0; fi\n' + why)
    const before = readFileSync(saved)
    const failed = run()
    const safe = failed.status === 1 && /test shelf/.test(failed.stderr) && intact() && readFileSync(saved).equals(before)
    executable(live, reader(current))
    return safe
  }
  T("a saved program that starts but refuses the test shelf cannot replace the reader", broken("exit 3"))
  T("a successful exit with lost progress cannot replace the reader", broken(`echo '{"works":[]}'`))
  T("a reader that loses a bookmark fails even when the chapter is intact", broken(`if [ "$1" = pages ]; then
  "${FERRY}" "$@" | jq '.marks = []'
else
  exec "${FERRY}" "$@"
fi`))
  for (const [edit, condition] of [
    ["moving back a page", '[ "$1" = read ]'],
    ["removing a bookmark", '[ "$1" = mark ] && [ "$5" = --off ]'],
    ["saving a new bookmark", '[ "$1" = mark ] && [ "$5" != --off ]'],
  ]) {
    T("recovery refuses a reader that silently skips " + edit, broken(`if ${condition}; then echo '{}'; exit 0; fi
exec "${FERRY}" "$@"`))
  }
  T("a saved reader must reopen its own edits", broken(`case "$1" in
  read) touch "$HOME/changed" ;;
  pages) if [ -f "$HOME/changed" ]; then exit 3; fi ;;
esac
exec "${FERRY}" "$@"`))
  // This candidate reports the expected post-edit state to itself while the
  // installed reader still has the original place and bookmark.
  T("both readers must see edits made after recovery", broken(`case "$1" in
  read|mark) touch "$HOME/changed"; echo '{}'; exit 0 ;;
  pages) if [ -f "$HOME/changed" ]; then
    "${FERRY}" "$@" | jq '.page = 1 | .marks = [2]'; exit $?
  fi ;;
esac
exec "${FERRY}" "$@"`))
  executable(saved, reader("0.1.0", 'echo ready >"$HOME/ready"; n=0; while [ ! -f "$HOME/go" ]; do n=$((n+1)); [ "$n" -lt 160 ] || exit 2; sleep 0.05; done'))
  const a = spawn("sh", [SH], {env, stdio:"ignore"})
  const done = new Promise(resolve => a.once("exit", resolve))
  const ready = await until(() => existsSync(tmp + "/ready"), 5000)
  const other = ready && run()
  writeFileSync(tmp + "/go", "")
  const result = await done
  T("only one recovery publishes and the other leaves its lock alone", ready && other.status !== 0 && /another update/.test(other.stderr) && result === 0 && !existsSync(stage))
  T("offline recovery uses an isolated home and restores only the saved bytes", !existsSync(log) && readFileSync(live).equals(readFileSync(saved)))
  executable(live, reader(current))
  executable(saved, reader("0.1.0"))
  executable(tmp + "/bin/mv", "exit 1")
  const refusedMove = run()
  rmSync(tmp + "/bin/mv")
  T("a failed final rename leaves the installed command and recovery copy usable", refusedMove.status !== 0 && intact() && existsSync(saved))
  // Stop only this installer while it is checking the staged program.
  executable(saved, 'kill -KILL "$PPID"; exit 1')
  const interrupted = run()
  const blocked = run()
  T("a hard stop leaves the original intact and a later writer reports the lock", interrupted.signal === "SIGKILL" && existsSync(stage) && readFileSync(live,"utf8") === initial && /interrupted install/.test(blocked.stderr))
  renameSync(stage, bin + "/abandoned")
  executable(saved, reader("0.1.0"))
  T("moving the abandoned stage aside permits recovery", run().status === 0 && readFileSync(live).equals(readFileSync(saved)))
  const check = more => run({FERRY_RESTORE:"", FERRY_CHECK:"1", LATEST:"v0.1.1", ...more})
  writeFileSync(tmp + "/list", JSON.stringify([{ published_at:last, tag_name:"v8.0.0", draft:true },
    { published_at:last, tag_name:"v9.0.0-beta" }, ...listed(EDGE).map(({published_at,tag_name}) => ({published_at,tag_name}))]))
  const stable = check({FERRY_STABLE:"1"}), preview = check({FERRY_EDGE:"1"})
  T("check shows both versions, downgrade policy and channel without an archive", stable.status === 0 && /Installed: Edge/.test(stable.stdout) && /Offered: Stable 0.1.1/.test(stable.stdout) && /older/.test(stable.stdout) && /Offered: Edge 0.2.0/.test(preview.stdout) && !existsSync(log))
  out(...EDGE)
  const none = check({LATEST:"", FERRY_STABLE:"1"})
  T("Stable never silently switches to Edge", none.status !== 0 && /no Stable/.test(none.stderr) && !existsSync(log))
}
// A whole install, first the one that was published and then one that isn't.
const [os, cpu] = spawnSync("uname", ["-sm"], { encoding: "utf8" }).stdout.trim().split(" "), kind = `${/arm64|aarch64/.test(cpu) ? "aarch64" : "x86_64"}-${os === "Darwin" ? "apple-darwin" : "unknown-linux-musl"}`, name = `ferry-0.1.1-${kind}`
mkdirSync(`${tmp}/out/${name}`, { recursive: true }); copyFileSync(FERRY, `${tmp}/out/${name}/ferry`); spawnSync("tar", ["-czf", `${tmp}/out/${name}.tar.gz`, "-C", `${tmp}/out`, name])
{
// The archive and checksum both come from the release. Only the simulated verifier knows which
// digest, repository, workflow and source GitHub actually attested. No GitHub login or network.
const repo = "machineyearningengineer/last-ferry"
const workflow = repo + "/.github/workflows/ship.yml"
const digest = path => createHash("sha256").update(readFileSync(path)).digest("hex")
const edge = "v0.2.0-edge.202701021900.gabc1234", commit = "abc1234" + "8".repeat(33)
const edgeName = `ferry-${edge.slice(1)}-${kind}`
const out = tmp + "/out", timeline = tmp + "/steps"
mkdirSync(`${out}/${edgeName}`)
copyFileSync(FERRY, `${out}/${edgeName}/ferry`)
spawnSync("tar", ["-czf", `${out}/${edgeName}.tar.gz`, "-C", out, edgeName])
const archive = `${out}/${name}.tar.gz`
const trusted = digest(archive), edgeDigest = digest(`${out}/${edgeName}.tar.gz`)
const sums = () => writeFileSync(out + "/SHA256SUMS", [name, edgeName].map(n => digest(`${out}/${n}.tar.gz`) + "  ./" + n + ".tar.gz\n").join(""))
sums()
const stub = (cmd, code) => writeFileSync(tmp + "/bin/" + cmd, `#!${process.execPath}\n${code}`, { mode: 0o755 })
stub("curl", `
const fs = require("node:fs"), a = process.argv.slice(2), url = a.at(-1)
const dest = a[a.indexOf("-o") + 1], air = process.env.SCENARIO
const put = value => fs.writeFileSync(dest, JSON.stringify(value))
if (url.endsWith("/latest")) console.log("https://x/releases/tag/v0.1.1")
else if (url.includes("/git/ref/tags/")) put({ object: { type:"commit", sha:air === "wrong-edge" ? "a".repeat(40) : "${commit}" } })
else if (url.includes("/attestations/sha256:")) {
  if (!url.startsWith("https://api.github.com/repos/${repo}/attestations/sha256:")) process.exit(22)
  if (air === "offline") process.exit(22)
  const edge = url.includes("${edgeDigest}")
  const b = { repo:air === "repo" ? "other/fork" : "${repo}", workflow:air === "workflow" ? "other.yml" : "${workflow}",
    digest:edge ? "${edgeDigest}" : "${trusted}", ref:air === "tag" ? "refs/tags/v0.1.0" : "refs/tags/v0.1.1", commit:"${commit}" }
  fs.writeFileSync("${tmp}/proof", JSON.stringify(b))
  put({ attestations:air === "missing" ? [] : air === "inline" ? [{bundle:b}] : [{bundle_url:"https://fixture.invalid/proof?sig=temporary"}] })
} else if (a.includes("--config")) {
  const config = a[a.indexOf("--config")+1]
  if (!fs.readFileSync(config === "-" ? 0 : config, "utf8").includes("https://fixture.invalid/proof?sig=temporary")) process.exit(22)
  fs.copyFileSync("${tmp}/proof", dest)
} else fs.copyFileSync("${out}/" + url.split("/").at(-1), dest)
`)
stub("gh", `
const fs = require("node:fs"), a = process.argv.slice(2), flag = k => a.includes(k) ? a[a.indexOf(k)+1] : ""
fs.appendFileSync("${timeline}", "verify ")
if (a[0] !== "attestation" || a[1] !== "verify" || !flag("--bundle") || process.env.SCENARIO === "unavailable") process.exit(1)
// gh requires a supported filename extension even if the contents are valid JSON.
if (![".json", ".jsonl"].includes(require("node:path").extname(flag("--bundle")))) process.exit(1)
const b = JSON.parse(fs.readFileSync(flag("--bundle")))
const actual = require("node:crypto").createHash("sha256").update(fs.readFileSync(a[2])).digest("hex")
if (actual !== b.digest || flag("--repo") !== b.repo || flag("--signer-workflow") !== b.workflow ||
  flag("--cert-oidc-issuer") !== "https://token.actions.githubusercontent.com" || !a.includes("--deny-self-hosted-runners") ||
  flag("--predicate-type") !== "https://slsa.dev/provenance/v1" || process.env.GH_PROMPT_DISABLED !== "1" ||
  (actual === "${edgeDigest}" ? flag("--source-digest") !== b.commit : flag("--source-ref") !== b.ref)) process.exit(1)
`)
writeFileSync(tmp + "/bin/tar", `#!/bin/sh\nprintf 'extract ' >> "${timeline}"\nexec /usr/bin/tar "$@"\n`, {mode:0o755})
const jq = spawnSync("sh", ["-c", "command -v jq"], { encoding: "utf8" }).stdout.trim()
if (!jq) throw new Error("The installer fixtures need jq")
const install = (more = {}) => {
  writeFileSync(timeline, "")
  return spawnSync("sh", [SH], { encoding: "utf8", env: { PATH: `${tmp}/bin:/usr/bin:/bin:/usr/sbin:/sbin:${jq.slice(0, jq.lastIndexOf("/"))}`, HOME: `${tmp}/new`, SHELL: "/bin/zsh", ...more } })
}
const put = `${tmp}/new/.local/bin/ferry`
const steps = () => readFileSync(timeline, "utf8")
const once = install(), firstSteps = steps(), again = install({ FERRY_HAVE: "0.1.0", SCENARIO: "inline" })
T("a first install and an update check provenance before extraction", once.status === 0 && firstSteps === "verify extract " && /It's aboard: one file, [\d.]+ MB, at ~\/\.local\/bin\/ferry/.test(once.stdout) && !/You had/.test(once.stdout) && /You had 0\.1\.0\./.test(again.stdout) && existsSync(put) && steps() === "verify extract ", once.stderr + again.stderr)
T("the last program stays available beside the new one", digest(tmp + "/new/.local/bin/.ferry-previous") === digest(FERRY))
const nightly = install({ FERRY_TAG: edge })
T("Edge checks the source commit of its generated tag", nightly.status === 0 && steps() === "verify extract ", nightly.stderr)
// A pinned older release also needs to read a shelf from the installed build.
const pin = { FERRY_TAG: "v0.1.1", FERRY_HAVE: edge.slice(1) }
const previous = tmp + "/new/.local/bin/.ferry-previous", beforePin = digest(previous)
const installed = readFileSync(put)
writeFileSync(put, "#!/bin/sh\nexit 3\n")
const refusedPin = install(pin)
T("a downgrade stops before touching either executable if the test shelf cannot be made",
  refusedPin.status === 1 && /test shelf/.test(refusedPin.stderr) && readFileSync(put, "utf8") === "#!/bin/sh\nexit 3\n" && digest(previous) === beforePin)
writeFileSync(put, installed)
const compatiblePin = install(pin)
T("a compatible downgrade can read the generated shelf", compatiblePin.status === 0 && digest(put) === digest(FERRY), compatiblePin.stderr)
// Exercise refusal even if the first install failed before creating its directory.
mkdirSync(tmp + "/new/.local/bin", { recursive: true })
const refused = (scenario, tag = "v0.1.1") => {
  writeFileSync(put, "previous")
  const r = install({ FERRY_TAG: tag, FERRY_HAVE: "0.1.0", SCENARIO: scenario })
  T("stops before extraction and preserves the current program for " + scenario, r.status !== 0 && !steps().includes("extract") && readFileSync(put, "utf8") === "previous", r.stderr.trim())
}
for (const scenario of ["repo", "workflow", "tag", "missing", "unavailable", "offline"]) refused(scenario)
refused("wrong-edge", edge)
writeFileSync(archive, Buffer.concat([readFileSync(archive), Buffer.from([0])]))
sums()
refused("changed archive and matching checksum")
rmSync(put); writeFileSync(`${tmp}/out/SHA256SUMS`, `${"0".repeat(64)}  ./${name}.tar.gz\n`); const wrong = install(); T("one that isn't what was published is never installed", wrong.status === 1 && /isn't what was published/.test(wrong.stderr) && !existsSync(put) && steps() === "")
}
// With the pretend curl first and on a copy, so it can't fetch a real build or replace this one.
swap(at => copyFileSync(FERRY, at)); const mine = spawnSync(me, ["update"], { encoding: "utf8", env: { ...process.env, PATH: `${tmp}/bin:${process.env.PATH}` } }); T("one you built yourself is left alone", !/-dev/.test(spawnSync(FERRY, ["version"], { encoding: "utf8" }).stdout) || mine.status === 2 && /git pull/.test(mine.stderr))
console.log(bad ? `${bad} failed` : "Every update went through"); process.exit(bad ? 1 : 0)
