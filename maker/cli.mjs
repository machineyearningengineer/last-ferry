import { constants, openSync, closeSync, fstatSync, readSync } from "node:fs"
import { tools } from "./operations.mjs"
import { run, sample } from "./preset.mjs"

function file(path,field) {
  let fd
  try {
    fd = openSync(path,constants.O_RDONLY | constants.O_NONBLOCK | constants.O_NOFOLLOW)
    if (!fstatSync(fd).isFile()) throw new Error()
    const bytes = Buffer.alloc(65537)
    let used = 0
    while (used < bytes.length) {
      const n = readSync(fd,bytes,used,bytes.length-used,null)
      if (!n) break
      used += n
    }
    if (used === bytes.length) throw new Error()
    return new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(bytes.subarray(0,used))
  } catch {
    throw Object.assign(new Error("Choose a regular UTF-8 file up to 64 KiB."),{field,code:"file"})
  } finally { if (fd !== undefined) closeSync(fd) }
}
const [op,...paths] = process.argv.slice(2)
const inputs = new Map(tools.map(t=>[t.name,t.inputSchema.required]))
inputs.set("init",[])
inputs.set("lock",["manifest"])
try {
  const fields = inputs.get(op)
  if (!fields || fields.length !== paths.length)
    throw Object.assign(new Error("Use init, undo, check FILE, preview FILE, test FILE, diff NEW OLD, pack FILE, lock FILE or verify FILE LOCK."),
      {code:"usage",field:"operation"})
  if (op === "init") process.stdout.write(sample)
  else {
    const args = Object.fromEntries(fields.map((field,i)=>[field,file(paths[i],field)]))
    console.log(JSON.stringify(op === "lock" ? run("pack",args).lock : run(op,args)))
  }
} catch (error) {
  const {code,field,message} = error
  console.error(JSON.stringify({api:1,code,field,message}))
  process.exitCode = 1
}
