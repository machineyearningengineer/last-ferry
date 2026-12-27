// Personal builds only. The recipe is evidence to compare, never a source of commands or environment values.
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { chmodSync, copyFileSync, createReadStream, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, resolve, sep } from "node:path"

async function sha256(path) {
  const hash = createHash("sha256")
  for await (const bytes of createReadStream(path)) hash.update(bytes)
  return hash.digest("hex")
}

export async function prepare({ mode, path, here, exact, sdk, door, mac, deployment }) {
  const ferry = resolve(here, "..")
  const fixed = { ...deployment, LANG: "C", LC_ALL: "C", TZ: "UTC", CARGO_INCREMENTAL: "0" }
  const env = { ...fixed, EXACT: exact, FERRY_SOURCE_ROOT: ferry }
  // Keep machine-local paths out of the recipe. Drop inherited compiler flags and wrappers.
  for (const key of ["HOME", "PATH", "TMPDIR", "USER", "LOGNAME", "CARGO_HOME", "RUSTUP_HOME", "DEVELOPER_DIR"]) {
    if (process.env[key]) env[key] = process.env[key]
  }
  const run = (cwd, tool, ...args) => execFileSync(tool, args, { cwd, env, encoding: "utf8" }).trim()
  async function checkout(name, cwd, files) {
    if (run(cwd, "git", "rev-parse", "--show-prefix") || run(cwd, "git", "status", "--porcelain", "--untracked-files=normal"))
      throw Error(`Use a clean ${name} checkout at its Git root. Keep the recipe outside it.`)
    const source = run(cwd, "git", "rev-parse", "HEAD")
    const tree = run(cwd, "git", "rev-parse", "HEAD^{tree}")
    const hashes = {}
    for (const file of ["Cargo.lock", "rust-toolchain.toml", ...files]) hashes[file] = await sha256(resolve(cwd, file))
    return { source, tree, hashes, rust: run(cwd, "rustc", "-vV"), cargo: run(cwd, "cargo", "--version") }
  }

  async function inputs() {
    return {
      format: "ferry-personal-mac-v1",
      ferry: await checkout("Ferry", ferry, ["app/build.mjs", "app/recipe.mjs", "app/recipe-xcrun.sh", "app/app.json", "app/icon.swift"]),
      exact: await checkout("Exact", exact, ["target/release/exact"]),
      node: process.version, arch: process.arch, xcode: run(here, "xcodebuild", "-version"),
      swift: run(here, "swift", "--version"), sdk, sdkBuild: run(here, "xcrun", "--sdk", sdk, "--show-sdk-build-version"),
      door, mac, fixed,
    }
  }

  // Require the exact generated file, including its field order. Duplicate or unknown keys cannot pass.
  if (mode === "--record-recipe") {
    const parent = realpathSync(dirname(path)) + sep
    if ([ferry, exact].some(root => parent.startsWith(realpathSync(root) + sep)))
      throw Error("Save the Mac recipe outside both checkouts")
    writeFileSync(path, JSON.stringify(await inputs(), null, 2) + "\n", { flag: "wx", mode: 0o600 })
    return
  }
  const expected = readFileSync(path)
  async function recheck() {
    const current = await inputs()
    if (expected.equals(Buffer.from(JSON.stringify(current, null, 2) + "\n"))) return
    // Report the changed section without printing any supplied values or private paths.
    let recorded
    try { recorded = JSON.parse(expected) } catch { throw Error("Unreadable Mac recipe") }
    const changed = Object.keys(current).filter(key => JSON.stringify(current[key]) !== JSON.stringify(recorded?.[key]))
    throw Error("Mac recipe mismatch in " + (changed.join(", ") || "file format"))
  }
  await recheck()
  async function checkOutput() {
    await recheck()
    const binary = readFileSync(resolve(here, ".exact/build/macos/Ferry.app/Contents/MacOS/Ferry"))
    if (binary.includes(Buffer.from(realpathSync(ferry) + sep)))
      throw Error("The Mac executable still contains its checkout path. Check the Swift build inputs.")
  }
  return { env, recheck: checkOutput }
}

export function macToolPath(here, path) {
  // Supply only the reviewed wrapper to Exact, never put the checkout on PATH.
  const tools = mkdtempSync(resolve(tmpdir(), "ferry-mac-"))
  process.once("exit", () => rmSync(tools, { recursive: true, force: true }))
  const wrapper = resolve(tools, "xcrun")
  copyFileSync(resolve(here, "recipe-xcrun.sh"), wrapper)
  chmodSync(wrapper, 0o700)
  return tools + ":" + path
}
