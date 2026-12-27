// Exercise the real driver on Linux and Mac without Xcode, a network connection or a real app.
import { test } from "node:test"
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs"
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
  file("Ferry/app/.exact/build/macos/Ferry.app/Contents/MacOS/Ferry", "synthetic app")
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

test("pin the Swift adapter and expose it only to Exact", t => {
  const { run, file, record, read, tool } = setup(t)
  const script = read("Ferry/app/recipe-xcrun.sh")
  file("Exact/target/release/exact", '#!/bin/sh\ncommand -v xcrun > "$HOME/selected"\n')
  tool("codesign", 'command -v xcrun > "$HOME/signing"')
  record()
  file("Ferry/app/recipe-xcrun.sh", script + "\n")
  assert.match(run("--recipe").stderr, /mismatch in ferry/)
  file("Ferry/app/recipe-xcrun.sh", script)
  const r = run("--recipe")
  assert.equal(r.status, 0, r.stderr)
  assert.match(read("selected"), /ferry-mac-[^/]+\/xcrun/)
  assert.match(read("signing"), /\/bin\/xcrun/)
  assert.throws(() => readFileSync(read("selected").trim()), { code: "ENOENT" })
})

test("two clean Swift hosts keep paths out of both source locations and linker records",
  { skip: process.platform !== "darwin" }, t => {
    const { root, file } = setup(t)
    const wrapper = join(root, "Ferry/app/recipe-xcrun.sh")
    const build = (name, module) => {
      const cwd = join(root, name)
      const source = join(cwd, "Source.swift")
      const object = join(cwd, module + ".o")
      const binary = join(cwd, "Ferry")
      file(name + "/Source.swift", "@main struct App { static func main() { print(#filePath) } }")
      function swift(...args) {
        const driver = module === "LocalFerry" ? ["swiftc"] : ["--sdk", "macosx", "swiftc"]
        const r = spawnSync("/bin/bash", [wrapper, ...driver, ...args], { cwd:root, env:{...process.env,FERRY_SOURCE_ROOT:cwd}, encoding: "utf8" })
        assert.equal(r.status, 0, r.stderr)
      }
      swift("-parse-as-library", "-swift-version", "5", "-module-name", module, source, "-emit-object", "-o", object)
      swift(object, "-Xlinker", "-dead_strip", "-o", binary)
      const result = spawnSync(binary, [], { cwd, encoding: "utf8" })
      assert.equal(result.status, 0, result.stderr)
      assert.match(result.stdout.trim(), /^(?:\.\/)?Source\.swift$/)
      const bytes = readFileSync(binary)
      assert.equal(bytes.includes(Buffer.from(root)), false)
      return bytes
    }
    for (const module of ["ExactHost", "LocalFerry"]) {
      assert.ok(build("one", module).equals(build("second copy", module)), module + " changed with checkout path")
    }
  })

test("compare signed Mac bundles on copies and catch changed resources and invalid signatures",
  { skip: process.platform !== "darwin" }, async t => {
    const { compare } = await import("../compare-mac.mjs")
    const { root, file } = setup(t)
    function build(name, content) {
      const bundle = join(root, name)
      file(name + "/Contents/Info.plist", `<?xml version="1.0" encoding="UTF-8"?>
        <plist version="1.0"><dict>
        <key>CFBundleIdentifier</key><string>org.example.fixture</string>
        <key>CFBundleExecutable</key><string>Ferry</string>
        <key>CFBundlePackageType</key><string>APPL</string>
        </dict></plist>`)
      file(name + "/Contents/MacOS/Ferry", readFileSync("/usr/bin/true"))
      file(name + "/Contents/Resources/plan.bin", content)
      const signed = spawnSync("/usr/bin/codesign", ["--force", "--sign", "-", bundle], { encoding:"utf8" })
      assert.equal(signed.status, 0, signed.stderr)
      return bundle
    }
    const left = build("First.app","A"), right = build("Second.app","B")
    const saved = readFileSync(join(left,"Contents/MacOS/Ferry"))
    const result = await compare(left,right)
    assert.deepEqual(result.payloadDifferences,["Contents/Resources/plan.bin"])
    assert.ok(result.signedDifferences.includes("Contents/_CodeSignature/CodeResources"))
    assert.deepEqual(await compare(left,left),{signedDifferences:[],payloadDifferences:[]})
    assert.ok(saved.equals(readFileSync(join(left,"Contents/MacOS/Ferry"))))
    file("Second.app/Contents/Resources/plan.bin","C")
    await assert.rejects(compare(left,right),/codesign/)
  })

test("offline source snapshot restores one exact revision without other refs or local files", async t => {
  const { snapshot } = await import("../mac-sources.mjs")
  const { execFileSync } = await import("node:child_process")
  const { existsSync } = await import("node:fs")
  const { root, file, read } = setup(t)
  const repo = join(root,"source")
  const git = (cwd,...args) => execFileSync("git",["-C",cwd,...args],{encoding:"utf8"}).trim()
  file("source/work","a")
  git(repo,"init","--quiet","--template=")
  const commit = () => {
    git(repo,"add","work")
    git(repo,"-c","user.name=Ferry","-c","user.email=test@example.org","-c","commit.gpgSign=false","commit","--quiet","-m","fixture")
    return git(repo,"rev-parse","HEAD")
  }
  const old = commit()
  git(repo,"tag","other")
  file("source/work","b")
  const revision = commit()
  file("source/untracked","local")
  file("source/work","unsaved")
  git(repo,"config","ferry.local","private")
  const output = join(root,"Ferry.git")
  snapshot(repo,revision,output)
  assert.throws(()=>snapshot(repo,revision,output),{code:"EEXIST"})
  assert.throws(()=>snapshot(repo,"HEAD",join(root,"other")),/full Git commit/)
  assert.equal(git(output,"rev-parse","HEAD"),revision)
  assert.equal(git(output,"tag"),"")
  assert.equal(git(output,"remote"),"")
  assert.equal(git(output,"show","HEAD:work"),"b")
  assert.notEqual(spawnSync("git",["-C",output,"cat-file","-e",old]).status,0)
  assert.ok(!read("Ferry.git/config").includes("private"))
  assert.ok(!existsSync(join(output,"FETCH_HEAD")))
  git(root,"clone","--quiet","--no-local",output,"copy")
  assert.equal(read("copy/work"),"b")
  assert.ok(!existsSync(join(root,"copy/untracked")))
  assert.equal(git(join(root,"copy"),"rev-parse","HEAD"),revision)
})

test("refuse the build if a compiler change brings absolute source paths back", t => {
  const { run, record, root, file } = setup(t)
  record()
  file("Ferry/app/.exact/build/macos/Ferry.app/Contents/MacOS/Ferry", join(realpathSync(root),"Ferry/app/Local.swift"))
  assert.match(run("--recipe").stderr,/still contains its checkout path/)
})

test("Mac outlined controls get circular strokes without changing fills or the Exact checkout",
  { skip: process.platform !== "darwin" }, t => {
    const { root, file, read } = setup(t)
    const input = "Exact/host/macos/swift/Borders.swift"
    const source = `import QuartzCore
func paint(_ target: CALayer, radius: CGFloat, width: CGFloat, curve: CALayerCornerCurve = .continuous) {
    if radius > 0 && target.cornerCurve != curve { target.cornerCurve = curve }
}
@main struct Check {
  static func main() {
    let layer = CALayer()
    paint(layer, radius: 27, width: 2)
    precondition(layer.cornerCurve == .circular)
    paint(layer, radius: 27, width: 0)
    precondition(layer.cornerCurve == .continuous)
  }
}
`
    file(input, source)
    const wrapper = join(root, "Ferry/app/recipe-xcrun.sh")
    for (const recipe of [false, true]) {
      const env = { ...process.env, FERRY_SOURCE_ROOT: recipe ? join(root, "Ferry") : "" }
      const output = join(root, "check")
      const result = spawnSync("/bin/bash", [wrapper, "--sdk", "macosx", "swiftc", "-parse-as-library",
        "-module-name", "ExactHost", join(root, input), "-o", output], { cwd: root, env, encoding: "utf8" })
      assert.equal(result.status, 0, result.stderr)
      assert.equal(spawnSync(output, []).status, 0)
      assert.equal(read(input), source)
    }
  })

test("Mac note editors move between controls in both directions without intercepting composition",
  { skip: process.platform !== "darwin" }, t => {
    const { root, file, read } = setup(t)
    const input = "Exact/host/macos/swift/Field.swift"
    const source = `
class Window {
  var steps: [Int] = []
  func selectKeyView(following: NSTextView) { steps.append(1) }
  func selectKeyView(preceding: NSTextView) { steps.append(-1) }
}
class NSTextView {
  var window: Window? = Window()
  var composing = false
  var native = 0
  func hasMarkedText() -> Bool { composing }
  func insertTab(_ sender: Any?) { native += 1 }
  func insertBacktab(_ sender: Any?) { native += 1 }
}
class SceneTextAreaView: NSTextView {
}
@main struct Check {
  static func main() {
    let note = SceneTextAreaView()
    note.insertTab(nil)
    note.insertBacktab(nil)
    note.composing = true
    note.insertTab(nil)
    note.insertBacktab(nil)
    precondition(note.window?.steps == [1, -1] && note.native == 2)
    note.window = nil
    note.composing = false
    note.insertTab(nil)
    precondition(note.native == 3)
  }
}
`
    file(input, source)
    const output = join(root, "check")
    const wrapper = join(root, "Ferry/app/recipe-xcrun.sh")
    const compile = () => spawnSync("/bin/bash", [wrapper, "swiftc", "-parse-as-library",
      "-module-name", "ExactHost", join(root, input), "-o", output], { cwd: root, encoding: "utf8" })
    const built = compile()
    assert.equal(built.status, 0, built.stderr)
    assert.equal(spawnSync(output, []).status, 0)
    assert.equal(read(input), source)
    file(input, source.replace("SceneTextAreaView:", "ChangedEditor:"))
    assert.match(compile().stderr, /Check Exact’s Mac note editor/)
  })
