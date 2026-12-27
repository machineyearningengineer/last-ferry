// Exercise the real driver on Linux and Mac without Xcode, a network connection or a real app.
import { test } from "node:test"
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"

function setup(t) {
  const root = mkdtempSync(join(tmpdir(), "Ferry 100% #海-"))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  const file = (name, data) => {
    const path = join(root, name)
    mkdirSync(dirname(path), { recursive: true })
    writeFileSync(path, data, { mode: 0o700 })
  }
  const tool = (name, script) => file("bin/" + name, "#!/bin/sh\nset -eu\n" + script + "\n")
  file("trace", "")
  for (const repo of ["Ferry", "Exact"]) {
    file(repo + "/Cargo.lock", repo)
    file(repo + "/rust-toolchain.toml", repo)
  }
  for (const name of ["recipe.mjs", "build.mjs", "recipe-xcrun.sh"])
    file("Ferry/app/" + name, readFileSync(new URL("../" + name, import.meta.url)))
  for (const name of ["icon.swift", "app.json", "door/ferry.h", "door/ComicArchive.h", "door/module.modulemap"])
    file("Ferry/app/" + name, name)
  file("Ferry/target/aarch64-apple-darwin/release/libferry_door.a", "fixture")
  file("Exact/target/release/exact", '#!/bin/sh\necho "$*" >> "$HOME/trace"\n')
  tool("git", 'case "$2" in HEAD*) echo "$2";; esac')
  tool("cargo", `if [ "$1" = "--version" ]; then echo cargo-1; exit; fi
echo "$*" >> "$HOME/trace"
if [ -n "\${RUSTFLAGS:-}" ]; then exit 47; fi`)
  for (const name of ["swift", "xcodebuild", "xcrun", "rustc"]) tool(name, 'echo "$*"')
  for (const name of ["iconutil", "plutil", "codesign"]) tool(name, ":")
  const read = name => readFileSync(join(root, name), "utf8")
  const cli = (...args) => spawnSync(process.execPath, ["Ferry/app/build.mjs", ...args], {
    cwd: root, encoding: "utf8", env: { EXACT: "Exact", PATH: join(root, "bin"), HOME: root, RUSTFLAGS: "private flag" },
  })
  const run = mode => cli("mac", mode, "recipe")
  const record = () => {
    const r = run("--record-recipe")
    assert.equal(r.status, 0, r.stderr)
    return read("recipe")
  }
  return { cli, root, run, read, record, tool, file }
}

test("record and check never build, overwrite or expose private paths or flags", t => {
  const { root, read, run, record } = setup(t)
  const recipe = record()
  assert.ok(!recipe.includes(root) && !recipe.includes("private flag"))
  assert.equal(JSON.parse(recipe).sdk, "macosx")
  assert.notEqual(run("--record-recipe").status, 0)
  assert.equal(run("--check-recipe").status, 0)
  assert.equal(read("recipe"), recipe)
  assert.equal(read("trace"), "")
  const result = run("--recipe")
  assert.equal(result.status, 0, result.stderr)
  assert.equal(read("trace"), "build --release --locked -p ferry-door --target aarch64-apple-darwin\nbuild macos\n")
})

test("refuse changed inputs, extra keys and dirty sources before building", t => {
  const { run, record, file, read, tool } = setup(t)
  const recipe = record()
  file("recipe", recipe.replace('"macosx"', '"macosx", "extra":true'))
  assert.match(run("--recipe").stderr, /mismatch in file format/)
  file("recipe", recipe)
  file("Ferry/Cargo.lock", "changed")
  file("Exact/target/release/exact", "changed")
  tool("xcrun", "echo newer")
  assert.match(run("--recipe").stderr, /mismatch in ferry, exact, sdkBuild/)
  tool("git", "echo dirty")
  assert.match(run("--recipe").stderr, /clean Ferry checkout/)
  assert.equal(read("trace"), "")
})

test("recheck the original inputs after signing", t => {
  const { run, record, tool } = setup(t)
  record()
  tool("codesign", 'echo change >> "$HOME/Ferry/Cargo.lock"')
  assert.match(run("--recipe").stderr, /mismatch in ferry/)
})

test("ordinary Mac, simulator and device builds also lock Cargo and propagate failures", t => {
  const { cli, read } = setup(t)
  for (const target of ["mac", "device", "simulator"]) assert.equal(cli(target).status, 47)
  assert.equal(read("trace").match(/--locked/g).length, 3)
  assert.notEqual(cli("device", "--recipe", "missing").status, 0)
  assert.notEqual(cli("mac", "--recipe").status, 0)
  assert.match(cli("mac", "--record-recipe", "Ferry/app/recipe").stderr, /outside both checkouts/)
})
