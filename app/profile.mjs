// Stage trusted, locally authored source changes. There is deliberately no build,
// install, shell or network operation in the profile format.
import { execFileSync } from "node:child_process"
import { createHash } from "node:crypto"
import { mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join, resolve } from "node:path"
import { isDeepStrictEqual } from "node:util"

const commit = s => typeof s === "string" && /^[a-f0-9]{40}$/.test(s)
const id = s => typeof s === "string" && /^[a-z][a-z0-9.-]{0,63}$/.test(s)
const text = s => typeof s === "string" && s.trim() && s.length <= 1024
function requireThat(ok,message) { if (!ok) throw Error(message) }
function fields(value,names) {
  requireThat(value && typeof value === "object" && !Array.isArray(value) &&
    isDeepStrictEqual(Object.keys(value).sort(),names.split(" ").sort()),"Check the profile fields")
}
function list(value,valid) {
  requireThat(Array.isArray(value) && value.length <= 64 && value.every(valid) &&
    new Set(value).size === value.length,"Check list values and remove duplicates")
}

function validate(profile) {
  fields(profile,"version base changes")
  requireThat(profile.version === 1 && commit(profile.base),"Expected profile 1 and a full upstream commit")
  requireThat(Array.isArray(profile.changes) && profile.changes.length <= 64,"Use at most 64 changes")
  const known = new Set()
  for (const change of profile.changes) {
    fields(change,"id base tip intent author license origin upstream requires conflicts permissions checks")
    requireThat(id(change.id) && !known.has(change.id),"Each change needs a different stable ID")
    known.add(change.id)
    requireThat(commit(change.base) && commit(change.tip) && change.base !== change.tip,"Pin the original base and tip")
    requireThat([change.intent,change.author,change.license,change.origin].every(text),"Describe each change and its origin")
    requireThat(["local","proposed","accepted"].includes(change.upstream),"Unknown upstream status")
    list(change.requires,id)
    list(change.conflicts,id)
    list(change.permissions,id)
    requireThat(Array.isArray(change.checks) && change.checks.length > 0 && change.checks.length <= 64,"Include intent checks")
    for (const check of change.checks) {
      fields(check,"file contains")
      requireThat(text(check.file) && check.file.split("/").every(part=>/^[a-zA-Z0-9_][.a-zA-Z0-9_-]*$/.test(part)) &&
        text(check.contains),"Choose tracked files and literal expected text")
    }
  }
}

function order(changes,without) {
  const chosen = new Map(changes.map(c=>[c.id,c]))
  if (without !== undefined) requireThat(chosen.delete(without),"No such change to remove")
  const ordered = [], done = new Set(), pending = new Set()
  function visit(key) {
    if (done.has(key)) return
    requireThat(!pending.has(key),"Dependency cycle involving " + key)
    pending.add(key)
    const change = chosen.get(key)
    requireThat(change,"Missing dependency " + key)
    for (const other of change.conflicts) requireThat(!chosen.has(other),"Conflict between " + key + " and " + other)
    change.requires.forEach(visit)
    pending.delete(key)
    done.add(key)
    ordered.push(change)
  }
  for (const key of chosen.keys()) visit(key)
  return ordered
}

function isolated(repo,dir) {
  // Read existing objects. Synthetic merge commits, indexes and refs stay in the disposable directory.
  const env = {
    PATH:process.env.PATH, HOME:dir, GIT_CONFIG_NOSYSTEM:"1", GIT_CONFIG_GLOBAL:"/dev/null",
    GIT_NO_LAZY_FETCH:"1", GIT_TERMINAL_PROMPT:"0", GIT_ALLOW_PROTOCOL:"", LC_ALL:"C",
    GIT_AUTHOR_NAME:"Ferry", GIT_COMMITTER_NAME:"Ferry",
    GIT_AUTHOR_EMAIL:"fixture@example.invalid", GIT_COMMITTER_EMAIL:"fixture@example.invalid",
    GIT_AUTHOR_DATE:"2000-01-01T00:00:00Z", GIT_COMMITTER_DATE:"2000-01-01T00:00:00Z",
  }
  const run = (cwd,...args)=>execFileSync("git",args,{cwd,env,maxBuffer:32*1024*1024,timeout:30000,stdio:["ignore","pipe","pipe"]})
  const objects = run(repo,"rev-parse","--path-format=absolute","--git-path","objects").toString().trimEnd()
  requireThat(!/[\r\n]/.test(objects),"Choose a repository path without line breaks")
  run(dir,"init","--quiet","--bare","--template=")
  writeFileSync(join(dir,"objects/info/alternates"),objects+"\n")
  return (...args)=>run(dir,...args)
}

export function replay(repo,profile,{onto,without}={}) {
  validate(profile)
  if (onto === undefined) onto=profile.base
  requireThat(commit(onto),"Pin the target commit")
  const changes = order(profile.changes,without)
  const dir = mkdtempSync(join(tmpdir(),"ferry-profile-"))
  try {
    const git = isolated(repo,dir)
    const line = (...args)=>git(...args).toString().trim()
    const check = (ref,c)=>{
      for (const {file,contains} of c.checks) {
        requireThat(line("ls-tree",ref,"--",file).startsWith("100") &&
          git("cat-file","blob",ref+":"+file).includes(Buffer.from(contains)),
          "Intent check failed for " + c.id + " in " + file)
      }
    }
    requireThat(line("cat-file","-t",onto)==="commit","Expected an upstream commit")
    let current=onto, tree=line("rev-parse",onto+"^{tree}")
    for (const c of changes) {
      requireThat(line("cat-file","-t",c.base)==="commit" && line("cat-file","-t",c.tip)==="commit",
        "Expected change commits for " + c.id)
      git("merge-base","--is-ancestor",c.base,c.tip)
      check(c.tip,c)
      try { tree=line("merge-tree","--write-tree","--no-messages","--merge-base="+c.base,current,c.tip) }
      catch (e) {
        if (e.status === 1) throw Error("Merge conflict in " + c.id + ". Keep the working version and review the change.")
        throw e
      }
      requireThat(commit(tree),"Expected a clean merge tree")
      current=line("commit-tree",tree,"-p",current,"-m",c.id)
      check(current,c)
    }
    // A later change can invalidate an earlier one even when Git reports no conflict.
    for (const c of changes) check(current,c)
    const patch=git("diff","--binary","--full-index","--no-renames","--no-ext-diff","--no-textconv",onto,current,"--")
    // Replay the exported patch against the upstream index, independently of the merge.
    git("read-tree",onto)
    if (patch.length) {
      writeFileSync(join(dir,"changes.patch"),patch)
      git("apply","--cached","--whitespace=nowarn","changes.patch")
    }
    requireThat(line("write-tree")===tree,"The staged patch did not reproduce the merged source")
    const pinned={version:1,base:onto,changes,tree}
    const lock={...pinned,sha256:createHash("sha256").update(JSON.stringify(pinned)).update("\0").update(patch).digest("hex")}
    return {lock,patch}
  } finally { rmSync(dir,{recursive:true,force:true}) }
}

export function stage(repo,input,output,options={}) {
  const source=statSync(input)
  requireThat(source.isFile() && source.size<=524288,"Choose a profile up to 512 KiB")
  const raw = new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(readFileSync(input))
  const data = JSON.parse(raw)
  // Use a single spelling to reject ambiguous files, including repeated JSON keys.
  requireThat(raw===JSON.stringify(data,null,2)+"\n","Use two-space JSON with a final newline")
  let profile=data, previous
  if (data && Object.hasOwn(data,"tree")) {
    const {tree,sha256,...original}=data
    previous=replay(repo,original)
    requireThat(isDeepStrictEqual(previous.lock,data),"The original lock no longer reproduces")
    profile=original
  }
  const {lock,patch}=previous && Object.keys(options).length===0 ? previous : replay(repo,profile,options)
  const encoded = JSON.stringify(lock,null,2)+"\n"
  requireThat(Buffer.byteLength(encoded)<=524288,"Reduce the profile to fit the 512 KiB lock limit")
  mkdirSync(output,{mode:0o700})
  try {
    writeFileSync(join(output,"changes.patch"),patch,{flag:"wx",mode:0o600})
    writeFileSync(join(output,"profile.lock.json"),encoded,{flag:"wx",mode:0o600})
  } catch (e) { rmSync(output,{recursive:true,force:true});throw e }
  return {tree:lock.tree,changes:lock.changes.map(c=>({id:c.id,permissions:c.permissions})),bytes:patch.length}
}

if (import.meta.main) {
  const [input,output,...flags]=process.argv.slice(2)
  const options={}
  requireThat(input && output,"Use node app/profile.mjs PROFILE NEW_DIRECTORY [--onto COMMIT] [--without ID]")
  for (let i=0;i<flags.length;i+=2) {
    const key=flags[i].slice(2)
    requireThat(["--onto","--without"].includes(flags[i]) && flags[i+1] && !Object.hasOwn(options,key),"Check profile options")
    options[key]=flags[i+1]
  }
  try { console.log(JSON.stringify(stage(process.cwd(),resolve(input),resolve(output),options))) }
  catch (error) {
    const reason = error instanceof SyntaxError ? "Invalid JSON" :
      error.code === "EEXIST" ? "Choose a new output folder" :
      error.status !== undefined ? "Check Git support and that all commits are available locally" : error.message
    console.error("Could not stage profile. " + reason)
    process.exitCode = 1
  }
}
