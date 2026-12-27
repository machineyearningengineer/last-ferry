import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { replay, stage } from "../profile.mjs"

const encode = value => JSON.stringify(value,null,2)+"\n"
function setup(t) {
  const repo = mkdtempSync(join(tmpdir(),"personal shelf "))
  t.after(()=>rmSync(repo,{recursive:true,force:true}))
  const git = (...args)=>execFileSync("git",args,{cwd:repo,encoding:"utf8"}).trim()
  const save = (file,data)=>writeFileSync(join(repo,file),data)
  git("init","-q","--template=")
  git("config","user.name","Example")
  git("config","user.email","reader@example.invalid")
  git("config","commit.gpgSign","false")
  const commit = (file,data)=>{
    save(file,data)
    git("add",file)
    git("commit","-q","-m","fixture")
    return git("rev-parse","HEAD")
  }
  const base = commit("shelf","Covers\n")
  const a = commit("shelf","Spines\n")
  git("checkout","-q","--detach",base)
  const b = commit("order","Right to left\n")
  git("checkout","-q","--detach",base)
  const update = commit("pages","Two pages\n")
  const change = (id,tip,file,contains)=>({
    id,base,tip,intent:"Choose "+contains,author:"Reader",origin:"Local test",license:"Apache-2.0",
    upstream:"local",requires:[],conflicts:[],permissions:[],checks:[{file,contains}],
  })
  const layout=change("layout",a,"shelf","Spines")
  const order=change("order",b,"order","Right to left")
  const profile={version:1,base,changes:[layout,order]}
  const input=join(repo,"input.json"), out=join(repo,"review")
  save("input.json",encode(profile))
  return {repo,git,save,commit,profile,layout,order,update,input,out}
}

test("a lock rebuilds byte for byte, replays on an update and removes only the requested change",t=>{
  const {repo,git,save,input,out,update}=setup(t)
  save("shelf","Later personal edit")
  const before=git("status","--porcelain")
  const first=stage(repo,input,out)
  const lock=join(out,"profile.lock.json")
  const patch=dir=>readFileSync(join(dir,"changes.patch"),"utf8")
  const repeat=join(repo,"repeat")
  assert.deepEqual(stage(repo,lock,repeat),first)
  assert.equal(patch(repeat),patch(out))
  assert.equal(readFileSync(join(repeat,"profile.lock.json"),"utf8"),readFileSync(lock,"utf8"))
  const removed=join(repo,"removed")
  const next=stage(repo,lock,removed,{onto:update,without:"layout"})
  assert.deepEqual(next.changes,[{id:"order",permissions:[]}])
  assert.match(patch(removed),/Right to left/)
  assert.doesNotMatch(patch(removed),/Spines|Two pages/)
  assert.equal(git("rev-parse","HEAD"),update)
  assert.equal(readFileSync(join(repo,"shelf"),"utf8"),"Later personal edit")
  assert.equal(git("status","--porcelain","--untracked-files=no"),before.split("\n")[0])
  assert.throws(()=>stage(repo,input,out),{code:"EEXIST"})
  assert.deepEqual(stage(repo,lock,join(repo,"restored")),first)
})

test("topological order, dependencies and mutual exclusions survive profile edits",t=>{
  const {repo,profile,layout,order}=setup(t)
  layout.requires=["order"]
  assert.deepEqual(replay(repo,profile).lock.changes.map(c=>c.id),["order","layout"])
  assert.throws(()=>replay(repo,profile,{without:"order"}),/Missing dependency/)
  order.requires=["layout"]
  assert.throws(()=>replay(repo,profile),/cycle/)
  order.requires=[]
  order.conflicts=["layout"]
  assert.throws(()=>replay(repo,profile),/Conflict/)
  order.id="layout"
  assert.throws(()=>replay(repo,profile),/stable ID/)
})

test("refuse incompatible updates and silently lost intent without writing a candidate",t=>{
  const {repo,git,commit,profile,layout,order,input,out}=setup(t)
  const conflict=commit("shelf","Neither\n")
  assert.throws(()=>stage(repo,input,out,{onto:conflict}),/Merge conflict/)
  assert.ok(!existsSync(out))
  git("checkout","-q","--detach",layout.tip)
  const overwrite=commit("shelf","Other\n")
  Object.assign(order,{base:layout.tip,tip:overwrite,requires:["layout"],checks:[{file:"shelf",contains:"Other"}]})
  assert.throws(()=>replay(repo,profile),/Intent check failed for layout/)
  assert.equal(git("rev-parse","HEAD"),overwrite)
})

test("reject extra operations, ambiguous keys, changed permissions and stale hashes",t=>{
  const {repo,profile,input,out,save}=setup(t)
  stage(repo,input,out)
  const lock=JSON.parse(readFileSync(join(out,"profile.lock.json")))
  const dest=join(repo,"new")
  for (const edit of [v=>v.changes[0].permissions.push("share"),v=>v.sha256="0".repeat(64)]) {
    const value=structuredClone(lock)
    edit(value)
    save("input.json",encode(value))
    assert.throws(()=>stage(repo,input,dest),/no longer reproduces/)
  }
  save("input.json",encode(profile).replace('"version":','"version": 2, "version":'))
  assert.throws(()=>stage(repo,input,dest),/two-space JSON/)
  profile.changes[0].run="command"
  assert.throws(()=>replay(repo,profile),/profile fields/)
  assert.ok(!existsSync(dest))
})
