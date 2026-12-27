// Run the same work limits as the regular Rust and web suites, without a release build.
// Save several files during a build and we run once more, never two builds at once.
import { spawn } from "node:child_process"
import { watch } from "node:fs"

// A filter matching no tests still exits successfully. Require evidence for every law on main.
const required = [
  "given::tests::head_reads_no_packed_bytes",
  "shelf::db::performance::opening_a_chapter_costs_the_same_in_a_long_series",
  "shelf::db::performance::unrelated_series_cannot_multiply_the_cost_of_reading",
  "shelf::db::performance::remembered_skips_chapters_that_cannot_change_the_match",
  "shelf::db::performance::an_unplugged_folder_skips_the_reading_history",
  "shelf::db::performance::adding_one_chapter_reads_one_and_leaves_old_pages_in_place",
  "shelf::db::performance::a_skipped_tree_costs_no_queries_and_recovers_in_two_looks",
  "watch::tests::failed_looks_pay_only_on_their_own_clock",
  "scan::walk::tests::a_wide_folder_is_divided_once_and_every_file_keeps_its_turn",
]
const budgets = [
  "requests before the first page shows",
  "lists for a 40-page chapter",
  "the web client, compressed",
  "ML-DSA for browsers without it, compressed and kept after the first visit",
  "nothing is asked for twice",
]
const run = (command, args, verify) => new Promise(resolve => {
  let output = ""
  const child = spawn(command, args, { stdio: ["ignore", "pipe", "inherit"] })
  child.stdout.setEncoding("utf8").on("data", chunk => { output += chunk; process.stdout.write(chunk) })
  child.on("error", e => console.error(e.message))
  child.on("close", code => {
    if (code !== 0) return resolve(false)
    const missing = verify(output.split(/\r?\n/))
    for (const name of missing) console.error("Performance check did not pass or did not run:", name)
    resolve(!missing.length)
  })
})
let running = false, again = false, timer
async function check() {
  if (running) { again = true; return }
  running = true
  do {
    again = false
    const rust = await run("cargo", ["test", "-p", "ferry-engine", "--lib", "--", "--show-output", "--format=pretty", "--color=never",
      ...required, "waiting_lists_skip_whats_here", "even_tiny_files_leave_room", "lists_are_asked_together",
      "rereading_a_comic_keeps_only_matching_rows", "only_temporary_work_stays_in_memory"],
      lines => required.filter(name => !lines.includes(`test ${name} ... ok`)))
    const web = await run(process.execPath, ["prototype/budget.test.mjs"],
      lines => budgets.filter(name => !lines.some(line => line.startsWith(`ok   ${name}:`))))
    const app = await run(process.execPath, ["app/tests/series.mjs"],
      lines => ["ok   series screen reads"].filter(name => !lines.includes(name)))
    process.exitCode = rust && web && app ? 0 : 1
    console.log(rust && web && app ? "Performance checks passed" : "Performance checks failed")
  } while (again)
  running = false
}

if (process.argv.includes("--watch")) {
  for (const path of ["core/src", "engine/src", "brand/src", "prototype", "spec", "app/app.ts", "app/tests/series.mjs"]) {
    watch(path, { recursive: true }, (_, file) => {
      if (file && !/\.(rs|sql|js|mjs|ts|json)$/.test(file)) return
      clearTimeout(timer)
      timer = setTimeout(check, 200)
    })
  }
}
await check()
