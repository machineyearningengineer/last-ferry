// Run the same work limits as the regular Rust and web suites, without a release build.
// Save several files during a build and we run once more, never two builds at once.
import { spawn } from "node:child_process"
import { watch } from "node:fs"

const run = (command, args) => new Promise(resolve => {
  const child = spawn(command, args, { stdio: "inherit" })
  child.on("error", e => console.error(e.message))
  child.on("close", code => resolve(code === 0))
})
let running = false, again = false, timer
async function check() {
  if (running) { again = true; return }
  running = true
  do {
    again = false
    const rust = await run("cargo", ["test", "-p", "ferry-engine", "--lib", "--", "--nocapture",
      "db::performance::", "waiting_lists_skip_whats_here", "even_tiny_files_leave_room", "lists_are_asked_together",
      "rereading_a_comic_keeps_only_matching_rows", "a_wide_folder_is_divided_once", "only_temporary_work_stays_in_memory"])
    const web = await run(process.execPath, ["prototype/budget.test.mjs"])
    process.exitCode = rust && web ? 0 : 1
    console.log(rust && web ? "Performance checks passed" : "Performance checks failed")
  } while (again)
  running = false
}

if (process.argv.includes("--watch")) {
  for (const path of ["core/src", "engine/src", "brand/src", "prototype", "spec"]) {
    watch(path, { recursive: true }, (_, file) => {
      if (file && !/\.(rs|sql|js|mjs|json)$/.test(file)) return
      clearTimeout(timer)
      timer = setTimeout(check, 200)
    })
  }
}
await check()
