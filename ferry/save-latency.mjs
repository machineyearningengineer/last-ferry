// Run separately on a quiet machine. Build the release example first. No network or existing shelf.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { existsSync, mkdtempSync, rmSync } from "node:fs"
import { cpus, tmpdir } from "node:os"
import { join, resolve } from "node:path"

const repo = resolve(import.meta.dirname, "..")
const bench = resolve(repo, process.env.CARGO_TARGET_DIR ?? "target", "release/examples/large_shelf" +
  (process.platform === "win32" ? ".exe" : ""))
assert.ok(existsSync(bench), "Build with cargo build --release -p ferry-engine --example large_shelf")
const root = mkdtempSync(join(tmpdir(), "ferry-save-"))
function run(command, args) {
  const result = spawnSync(command, args, {
    cwd: repo, encoding: "utf8", env: { ...process.env, HOME: root, USERPROFILE: root, LC_ALL: "C" }
  })
  if (result.error) throw result.error
  if (result.stdout) process.stdout.write(result.stdout)
  if (result.status !== 0) throw Error(result.stderr || "Benchmark interrupted")
  return result
}

function limits(output) {
  assert.match(output, /^First readable chapter in /m)
  assert.match(output, /^Verified 1000 series, 100000 chapters$/m)
  assert.match(output, /^Verified the saved page after reopening$/m)
  const row = /^Save during scan: (\d+) samples, ms p50 ([\d.]+) p95 ([\d.]+) p99 ([\d.]+) worst ([\d.]+)$/m.exec(output)
  assert.ok(row, "No save latency report")
  const [samples, median, p95, p99, worst] = row.slice(1).map(Number)
  assert.ok(samples >= 100, "Need at least 100 saves while the import is still running")
  assert.ok(0 <= median && median <= p95 && p95 <= p99 && p99 <= worst, "Invalid percentiles")
  assert.ok(p95 <= 50, "At least 95% of saves should finish within 50 ms")
  assert.ok(p99 <= 200, "At least 99% of saves should finish within 200 ms")
  assert.ok(worst < 1000, "A save waited a second or longer")
}

try {
  console.log(process.platform, process.arch, cpus()[0]?.model, process.version)
  console.log("Generating 100,000 synthetic chapters in temporary storage")
  run(process.execPath, ["research/large-shelf.mjs", join(root, "books"), "1000"])
  console.log("Importing and alternating between two pages, then reopening the shelf")
  const mac = process.platform === "darwin"
  const timed = (mac || process.platform === "linux") && existsSync("/usr/bin/time")
  const result = timed ? run("/usr/bin/time", [mac ? "-l" : "-v", bench, root]) : run(bench, [root])
  const peak = mac ? /(\d+)\s+maximum resident set size/.exec(result.stderr)
    : /Maximum resident set size \(kbytes\):\s+(\d+)/.exec(result.stderr)
  if (peak) console.log("Peak resident bytes:", Number(peak[1]) * (mac ? 1 : 1024))
  limits(result.stdout)
  console.log("ok  Save latency during import and final position after reopen")
} finally {
  rmSync(root, { recursive: true, force: true })
}
