// Keep the two recorded source revisions offline. Create fresh shallow repositories
// so the source archives contain no local Git settings, other branches or build files.
import { execFileSync } from "node:child_process"
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { resolve } from "node:path"
import { fileURLToPath } from "node:url"

export function snapshot(repo, revision, output) {
  if (!/^[a-f0-9]{40}$/.test(revision)) throw Error("Expected a full Git commit")
  const origin = resolve(repo)
  const git = (...args) => execFileSync("git", args, {cwd:output, encoding:"utf8", stdio:["ignore","pipe","pipe"]}).trim()
  mkdirSync(output)
  git("init", "--quiet", "--bare", "--template=", "--initial-branch=source")
  git("-c", "core.logAllRefUpdates=false", "fetch", "--quiet", "--no-tags", "--depth=1", "--no-write-fetch-head",
    "--no-auto-maintenance", "--no-recurse-submodules", origin, revision + ":refs/heads/source")
  if (git("rev-parse","HEAD") !== revision || git("rev-list","--count","--all") !== "1")
    throw Error("The snapshot must have exactly the requested commit")
  git("fsck","--no-dangling")
}

if (import.meta.main) {
  if (process.argv.length !== 4 || !process.env.EXACT)
    throw Error("Set EXACT and run node app/mac-sources.mjs RECIPE NEW_DIRECTORY")
  const recipe = resolve(process.argv[2]), output = resolve(process.argv[3])
  const here = fileURLToPath(new URL(".",import.meta.url))
  const bytes = readFileSync(recipe)
  const verify = () => {
    execFileSync(process.execPath,[resolve(here,"build.mjs"),"mac","--check-recipe",recipe],{stdio:"inherit"})
    if (!readFileSync(recipe).equals(bytes)) throw Error("The recipe changed during export")
  }
  verify()
  const { ferry, exact } = JSON.parse(bytes)
  mkdirSync(output)
  try {
    snapshot(resolve(here,".."),ferry.source,resolve(output,"Ferry.git"))
    snapshot(process.env.EXACT,exact.source,resolve(output,"Exact.git"))
    verify()
    writeFileSync(resolve(output,"ferry-mac.json"),bytes,{flag:"wx"})
  } catch (error) {
    rmSync(output,{recursive:true,force:true})
    throw error
  }
}
