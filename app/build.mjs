// Builds the engine for a phone or a Mac, then the app around it. node app/build.mjs [simulator|device|mac]
// Exact is built from its own source, so say where that is: EXACT=~/dev/exact
import { resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { spawnSync } from "node:child_process"; import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync } from "node:fs"
const here = fileURLToPath(new URL(".", import.meta.url)), where = process.argv[2] ?? "simulator", exact = process.env.EXACT && resolve(process.env.EXACT)
if (!exact) throw Error("Set EXACT to a checkout of github.com/expo/exact")
const [target, sdk, host] = { device: ["aarch64-apple-ios", "iphoneos", "ios"], simulator: ["aarch64-apple-ios-sim", "iphonesimulator", "ios"], mac: ["aarch64-apple-darwin", "macosx", "macos"] }[where] ?? []
if (!target) throw Error("Say simulator, device or mac")
// This version of Exact closes the app when the pointer enters some views. Ours is fixed by a patch until theirs is.
const input = `${exact}/host/macos/swift/Input.swift`
if (where === "mac" && existsSync(input) && readFileSync(input, "utf8").includes("if device && event.subtype"))
  throw Error(`This Exact can crash Ferry when the pointer moves. Fix it first: git -C "${exact}" apply "${here}patches/exact-hover.patch", then build Exact again`)
// It also stops a sheet growing with what's in it once its height ends in half a point, so the bottom is cut off.
const height = `${exact}/host/macos/swift/RouteHeight.swift`
if (where === "mac" && existsSync(height) && readFileSync(height, "utf8").includes("let next = PixelGrid("))
  throw Error(`This Exact can cut off the bottom of a sheet. Fix it first: git -C "${exact}" apply "${here}patches/exact-sheet.patch", then build Exact again`)
const door = ["build", "--release", "--locked", "-p", "ferry-door", ...(where === "mac" ? ["-p", "ferry-renew"] : []), "--target", target]
const mac = ["build", "macos"]
const deployment = { IPHONEOS_DEPLOYMENT_TARGET: "17.0", MACOSX_DEPLOYMENT_TARGET: "14.0" }
let env = { ...process.env, ...deployment }, recheck
if (process.argv.length > 3) {
  const [mode, path] = process.argv.slice(3)
  if (where !== "mac" || !["--record-recipe", "--check-recipe", "--recipe"].includes(mode) || !path || process.argv.length !== 5)
    throw Error("Use mac followed by --record-recipe, --check-recipe or --recipe and a filename")
  const { prepare } = await import("./recipe.mjs")
  const verified = await prepare({ mode, path, here, exact, sdk, door, mac, deployment })
  if (mode !== "--recipe") process.exit(0)
  env = verified.env
  recheck = verified.recheck
}
const run = (cwd, cmd, ...args) => { const r = spawnSync(cmd, args, { cwd, stdio: ["ignore", "inherit", "inherit"], env }); if (r.error) throw r.error; if (r.status !== 0) process.exit(r.status ?? 1) }

// What a Mac app knows about updates. Its signature covers all three. The key belongs to whoever publishes Ferry, and there
// isn't one yet: until it's here, the app can look for a new version and won't install one. See docs/releases.md.
const updates = () => ({
  FerryVersion: process.env.FERRY_VERSION || JSON.parse(readFileSync(here + "app.json", "utf8")).app.version + "-dev",
  FerryUpdateKey: "",
  FerryUpdateFeed: "https://api.github.com/repos/machineyearningengineer/last-ferry/releases?per_page=100",
})
function helper(app) {
  const keeper = `${app}/Contents/Helpers/ferry-keeper`
  mkdirSync(`${app}/Contents/Helpers`, { recursive: true })
  copyFileSync(`${here}../target/${target}/release/ferry-keeper`, keeper)
  run(here, "codesign", "--force", "--sign", "-", "--identifier", "page.lastferry.keeper", keeper)
  for (const [key, value] of Object.entries(updates())) run(here, "plutil", "-replace", key, "-string", value, `${app}/Contents/Info.plist`)
}

// Exact's builder leaves a Mac app with no icon. A Mac's sits in a rounded square with room round it, so ours is cut to that.
function icon(app) {
  const set = `${here}.exact/Ferry.iconset`
  rmSync(set, { recursive: true, force: true }); mkdirSync(set, { recursive: true })
  run(here, "swift", "icon.swift", "assets/app/icon.png", set)
  run(here, "iconutil", "-c", "icns", set, "-o", `${app}/Contents/Resources/Ferry.icns`)
  run(here, "plutil", "-replace", "CFBundleIconFile", "-string", "Ferry", `${app}/Contents/Info.plist`)
  run(here, "codesign", "--force", "--sign", "-", "--preserve-metadata=entitlements,flags,runtime", app)
}

run(here + "..", "cargo", ...door)
const kit = `${here}modules/ferry/${host}/Frameworks/${sdk}/FerryDoor.framework`
rmSync(kit, { recursive: true, force: true }); for (const d of ["Headers", "Modules"]) mkdirSync(`${kit}/${d}`, { recursive: true })
copyFileSync(`${here}../target/${target}/release/libferry_door.a`, `${kit}/FerryDoor`); copyFileSync(`${here}door/ferry.h`, `${kit}/Headers/FerryDoor.h`)
copyFileSync(`${here}door/ComicArchive.h`, `${kit}/Headers/ComicArchive.h`)
copyFileSync(`${here}door/module.modulemap`, `${kit}/Modules/module.modulemap`)
if (where === "mac") {
  const path = env.PATH
  const { macToolPath } = await import("./recipe.mjs")
  env.PATH = macToolPath(here, path)
  run(here, `${exact}/target/release/exact`, ...mac)
  env.PATH = path
  helper(`${here}.exact/build/macos/Ferry.app`)
  icon(`${here}.exact/build/macos/Ferry.app`)
  await recheck?.()
  process.exit()
}
run(exact, "cargo", "run", "--locked", "-q", "-p", "exact-apple-tool", "--", "build", where, "--app", here + "app.contract")

// Exact's builder leaves three things out: why the app asks to use your network, why it asks to add to your photos, and Apple's privacy form.
const app = `${exact}/target/skelios/${where}-app-core-release/Ferry.app`, why = JSON.parse(readFileSync(here + "app.json", "utf8")).host.ios.localNetworking
run(here, "plutil", "-replace", "NSLocalNetworkUsageDescription", "-string", why, `${app}/Info.plist`)
run(here, "plutil", "-replace", "NSPhotoLibraryAddUsageDescription", "-string", "Ferry adds a page to your photos when you choose Save Image.", `${app}/Info.plist`)
copyFileSync(here + "PrivacyInfo.xcprivacy", `${app}/PrivacyInfo.xcprivacy`)
if (where === "simulator") run(here, "codesign", "--force", "--sign", "-", app)
