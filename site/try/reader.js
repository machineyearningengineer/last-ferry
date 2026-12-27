// Temporary shelf. All user text passes through textContent or esc before insertion.
const $ = s => document.querySelector(s), main = $("#main"), modal = $("dialog"), guide = $("#guide")
const esc = s => String(s).replaceAll("&","&amp;").replaceAll("<","&lt;").replaceAll(">","&gt;").replaceAll('"',"&quot;")
const button = (act,label,style="",attr="") => `<button data-act="${act}" class="${style}" ${attr}>${esc(label)}</button>`
const focus = id => (document.getElementById(id) || main).focus()
const announce = s => { $("#status").textContent = s }
const fresh = b => ({...b,index:0,opened:false,marks:new Set(),notes:new Map(),tags:[],rating:""})
let books, book, view, pile, query, spines, spread, rtl, theme, stats, importing, last, step, undoTheme
let presets, presetReview, beforeTour
const themes = THEMES.flatMap(t => t.name === "Ferry" ? [t,{name:"Night",light:t.dark}] : [t])
function paint(n) {
  for (const [k,v] of Object.entries(themes[n].light)) document.documentElement.style.setProperty("--"+k,v)
}
function reset() {
  importing?.abort()
  importing = null
  presets = createPresetHost()
  stats?.dispose()
  stats = new ReadingStats()
  books = makeBooks().map(fresh)
  book = last = beforeTour = null
  query = ""
  pile = spread = rtl = spines = false
  step = -1
  hint()
  theme = 0
  paint(theme)
  dismiss()
  shelf()
}
function dismiss() {
  presetReview = null
  importing?.abort();importing=null
  if (modal.open) modal.close()
  if (undoTheme) paint(theme)
  undoTheme = false
  $("#body").replaceChildren()
  $("#heading").textContent = ""
}
function dialog(title,html) {
  stats.reading(null)
  $("#heading").textContent = title
  $("#body").innerHTML = html
  modal.showModal()
}
function close() {
  dismiss()
  if (view === "reader" && step<0) stats.reading(book,spread)
}
function screen(name,html,target) {
  view = name
  document.body.classList.toggle("reading",name==="reader")
  announce("")
  main.innerHTML = html
  stats.reading(name === "reader" && step<0 ? book : null,spread)
  window.scrollTo(0,0)
  focus(target)
}
const cover = b => `<img class="cover" src="${esc(b.cover)}" alt="">`
function shelf(target) {
  screen("shelf",`<div class="row"><h1>Your shelf</h1><div class="actions">${step<0?button("tour","Take a tour","","id=tour"):""}${button("import","Add to shelf","primary")}</div></div>
    <div class="row"><input id="search" type="search" aria-label="Search your shelf" placeholder="Title or tag" autocomplete="off" value="${esc(query)}">
    <div class="actions">${button("layout",spines?"Covers":"Spines","","id=layout")}${pile?button("fold","Close pile","","id=fold"):""}</div></div>
    <div id="resume"></div><div id="books" role="group" aria-label="Books"></div><div id="preview"></div>`)
  if (last) $("#resume").innerHTML = button("resume",`Carry on · ${last.title} · Page ${last.index+1}`,"primary","id=resume-book")
  $("#search").oninput = e => { query=e.target.value; list() }
  list()
  if (target) focus(target)
}
function list() {
  const q = query.trim().toLocaleLowerCase(), area = $("#books")
  area.className = spines ? "spines" : "cards"
  const group = !pile && (!q || "night journeys".includes(q))
  const matches = books.filter((b,i) => (!group || i>1) && [b.title,b.author,...b.tags].some(s=>s.toLocaleLowerCase().includes(q)))
  const cards = [...(group?[null]:[]),...matches]
  area.innerHTML = cards.map((b,i)=>{
    const title = b?.title ?? "Night journeys", sub = !b ? "Pile · 2 books" : b.opened ? `Page ${b.index+1} of ${b.pages.length}` : `${b.pages.length} pages`
    return button(b?"open":"unfold","","book",`id="book-${b?.id??"pile"}" data-id="${b?.id??"pile"}" tabindex="${i?-1:0}" aria-label="${esc(title)}, ${sub}"`)
      .replace("</button>",`${b?cover(b):`<span class="stack">${cover(books[0])}<i>2</i></span>`}<b>${esc(title)}</b>${spines?"":`<small>${sub}</small>`}</button>`)
  }).join("") || '<p>No titles or tags match. Try another search.</p>'
  const highlight = el => {
    for (const item of area.children) item.tabIndex = item===el ? 0 : -1
    const b=books.find(b=>b.id===el.dataset.id)
    $("#preview").innerHTML = spines ? `${cover(b||books[0])}<div><h2>${esc(b?.title??"Night journeys")}</h2><p>${esc(b?.description??"Two short stories. Open this pile to see both.")}</p></div>` : ""
  }
  $("#preview").replaceChildren()
  if (cards.length) highlight(area.firstElementChild)
  area.onfocusin = e=>highlight(e.target)
  area.onkeydown = e=>{
    if (!["ArrowRight","ArrowLeft","ArrowUp","ArrowDown","Home","End"].includes(e.key)) return
    e.preventDefault()
    const items = [...area.children], i=items.indexOf(e.target)
    const cols=items.filter(el=>el.offsetTop===items[0].offsetTop).length
    const j={ArrowRight:i+1,ArrowLeft:i-1,ArrowUp:i-cols,ArrowDown:i+cols,Home:0,End:items.length-1}[e.key]
    items[Math.max(0,Math.min(j,items.length-1))].focus()
  }
}
function details(target) {
  screen("details",`${button("back","‹ Shelf")}
    <div class="hero">${cover(book)}<div class="details"><h1>${esc(book.title)}</h1><small>${esc(book.author)} · ${book.pages.length} pages</small>
    <p>${esc(book.description)}</p>${button("read",book.opened?"Carry on":"Start reading","primary","id=read")}
    <div class="actions">${button("rate",book.rating||"Rate ⌄","","id=rate")}${button("tag","+ Tag","","id=tag")}</div></div></div>
    <div id="tags" class="actions">${book.tags.map((t,i)=>button("remove-tag",t+" ×","",`data-i="${i}" aria-label="Remove ${esc(t)}"`)).join("")}</div>
    <div class="row"><h2>Chapter 1</h2>${button("contents","Pages and bookmarks")}</div>
    <div class="actions">${[...book.marks].map(i=>button("jump","Bookmark · "+(i+1),"",`data-i="${i}"`)).join("")}</div>`,target)
}
function read(i,target) {
  book.index = Math.min(book.pages.length-1,Math.max(0,i))
  book.opened = true
  last=book
  const n=book.index, count=book.pages.length, shown=book.pages.slice(n,n+(spread?2:1))
  const label=shown.length===2?`Pages ${n+1}–${n+2}`:`Page ${n+1}`
  screen("reader",`<div class="row">${button("back","‹ Details","","id=back")}<div class="actions">
    ${button("mark",book.marks.has(n)?"Bookmarked":"Bookmark","","id=mark aria-pressed="+book.marks.has(n))}
    ${button("note",book.notes.has(n)?"Edit note":"Note","","id=note")}${button("settings","Aa","","id=settings aria-label='Reading settings'")}</div></div>
    <div id="pages" dir="${rtl?"rtl":"ltr"}" class="${shown.length===2?"pair":""}">${shown.map((p,j)=>`<img src="${esc(p.src)}" alt="Page ${n+j+1}. ${esc(p.alt)}">`).join("")}</div>
    <div class="row controls" dir="${rtl?"rtl":"ltr"}">${button("prev",rtl?"→":"←","","aria-label=Previous id=prev "+(n===0?"disabled":""))}
    <div class="track"><input type="range" min="1" max="${count}" value="${n+1}" id="page" aria-label="Page" style="--done:${100*n/Math.max(1,count-1)}%"></div>
    ${button("next",rtl?"←":"→","","aria-label=Next id=next "+(n+shown.length>=count?"disabled":""))}</div>
    <div class="row">${button("contents","Chapter 1 ⌄","","id=contents")}${button("goto",label+" of "+count,"","id=goto")}${button("home","Shelf","","id=home")}</div>`,target)
  $("#page").onchange=e=>read(Number(e.target.value)-1,"page")
  announce(label+" of "+count)
}
function move(delta) {
  if (delta>0 && $("#next").disabled || delta<0 && $("#prev").disabled) return
  const n=book.index+delta*(spread?2:1)
  const control=document.activeElement.id
  read(n,control)
  if (document.activeElement===document.body && (control==="prev" || control==="next")) {
    focus(control==="prev"?"next":"prev")
  }
}
function back() {
  if (modal.open) return close()
  if (view==="reader") return details("read")
  if (view==="details") return shelf("book-"+book.id)
  if (view==="stats") return shelf("stats")
  if (query) { query="";shelf("search") }
  else if (pile) {pile=false;shelf("book-pile")}
}
const tour = [
  ["unfold","Open the Night journeys pile.","book-pile"],
  ["open","Choose The Last Crossing.","book-crossing"],
  ["read","Open the first chapter.","read"],
  ["mark","Bookmark the current page.","mark"],
  ["home","Choose Shelf to leave the reader.","home"],
  ["resume","Choose Carry on to return to your saved page.","resume-book"]
]
function hint() {
  guide.hidden=step<0
  guide.innerHTML=step<0?"":`<span id="tour-hint" role="status">${step+1} / ${tour.length} · ${tour[step][1]}</span>${step?button("prior","Back"):""}${button("skip","Skip")}`
  // Keep the regular tab order and page controls intact outside the guide.
  main.querySelector('[aria-describedby="tour-hint"]')?.removeAttribute("aria-describedby")
  for (const el of document.querySelectorAll("[data-tour-disabled]")) {
    el.disabled=false
    delete el.dataset.tourDisabled
  }
  if (step<0) return
  const target=document.getElementById(tour[step][2])
  target?.setAttribute("aria-describedby","tour-hint")
  for (const el of document.querySelectorAll("main button:enabled,main input:enabled,#stats")) {
    if (el===target) continue
    el.dataset.tourDisabled=""
    el.disabled=true
  }
}
function tourAt(n) {
  step=n
  book=books[0]
  query=""
  pile=n>0
  if(n<2||n===5) shelf()
  else if(n===2) details()
  else read(book.index)
  hint()
  focus(tour[n][2])
}
function startTour() {
  dismiss()
  if (beforeTour) return
  // Keep the original controls, including typed text and the selected stats period.
  // Only the first sample can change during the tour. Stage its bookmark separately.
  beforeTour = {book, last, view, query, pile, books, focus:document.activeElement,
    scroll:window.scrollY, nodes:[...main.childNodes]}
  books = [...books]
  books[0] = {...books[0], marks:new Set(books[0].marks)}
  books[0].marks.delete(books[0].index)
  tourAt(0)
}
function stopTour() {
  const saved = beforeTour
  if (!saved) return
  beforeTour=null
  step=-1
  book=saved.book
  last=saved.last
  books=saved.books
  view=saved.view
  query=saved.query
  pile=saved.pile
  hint()
  main.replaceChildren(...saved.nodes)
  document.body.classList.toggle("reading",view==="reader")
  stats.reading(view==="reader"?book:null,spread)
  window.scrollTo(0,saved.scroll)
  const target=saved.focus.isConnected && saved.focus!==document.body ? saved.focus : main
  target.focus({preventScroll:true})
  announce("Tour ended. You’re back where you started.")
}
function downloadNotes() {
  const rows = [...book.notes].sort(([a],[b])=>a-b).map(([i,n])=>`## Page ${i+1}\n\n${n}\n`)
  const a=document.createElement("a")
  a.download="ferry-notes.md"
  a.href="data:text/markdown;charset=utf-8,"+encodeURIComponent("# "+book.title+"\n\n"+rows.join("\n"))
  a.click()
}
function readingChoices() {
  return {layout:spines?"spines":"covers",direction:rtl?"rtl":"ltr",pages:spread?"two":"one"}
}
function setChoices(settings,message) {
  spines=settings.layout==="spines"
  rtl=settings.direction==="rtl"
  spread=settings.pages==="two"
  dismiss();shelf("layout");announce(message)
}
function reviewPreset(review) {
  const labels={layout:"Shelf",direction:"Reading direction",pages:"Page view",spines:"Spines",covers:"Covers",rtl:"Right to left",ltr:"Left to right",one:"One page",two:"Two pages"}
  const rows=review.changes.map(({field,before,after})=>
    `<li><strong>${esc(labels[field])}</strong> · ${esc(labels[before])} → ${esc(labels[after])}</li>`).join("")
  dismiss()
  presetReview=review
  dialog("Review reading preset",`<p>${esc(review.id)} · Version ${esc(review.version)}</p>
    ${review.replacing?`<p>Replaces ${esc(review.replacing)}.</p>`:""}
    ${rows?`<ul>${rows}</ul>`:"<p>Your settings will stay the same.</p>"}
    ${review.skipped.length?`<p>Skipped · ${review.skipped.map(esc).join(", ")}</p>`:""}
    <p>Only this temporary shelf changes. Remove the preset in Help to go back. You’ll keep any settings you change yourself.</p>
    ${button("applyPreset","Apply preset","primary")}<p role="alert"></p>`)
  $("#heading").tabIndex=-1
  focus("heading")
}
const actions = {
  unfold(){pile=true;query="";shelf("book-crossing")},
  fold(){pile=false;query="";shelf("book-pile")},
  layout(){presets.edited("layout");spines=!spines;shelf("layout")},
  open(el){book=books.find(b=>b.id===el.dataset.id);details("read")},
  read(){read(book.index)},
  home(){shelf(view==="stats"?"stats":"resume-book")},
  resume(){book=last;read(last.index)},
  back, close, prev(){move(-1)},next(){move(1)},
  mark(){
    const n=book.index
    if(book.marks.has(n)&&step!==3) book.marks.delete(n)
    else book.marks.add(n)
    read(n,"mark")
    announce(book.marks.has(n)?"Bookmark added":"Bookmark removed")
  },
  settings(){
    dialog("Reading settings",button("spread","Two pages","","aria-pressed="+spread)+button("rtl","Right to left","","aria-pressed="+rtl)+"<p>Bookmarks and notes apply to the first page of a spread.</p>")
  },
  spread(){presets.edited("pages");spread=!spread;dismiss();read(book.index,"settings")},
  rtl(){presets.edited("direction");rtl=!rtl;dismiss();read(book.index,"settings")},
  contents(){
    dialog(book.title,`<p>Chapter 1</p>`+book.pages.map((p,i)=>button("jump",`Page ${i+1}${book.marks.has(i)?" · Bookmarked":""}${book.notes.has(i)?" · Note":""}`,"",`data-i="${i}"`)).join(""))
  },
  jump(el){dismiss();read(Number(el.dataset.i),"contents")},
  goto(){
    dialog("Go to page",`<form><label>Page 1 to ${book.pages.length} <input required type="number" min="1" max="${book.pages.length}" value="${book.index+1}"></label><button class="primary">Go</button></form>`)
    $("#body form").onsubmit=e=>{e.preventDefault();const n=$("#body input").valueAsNumber;dismiss();read(n-1,"goto")}
    $("#body input").select()
  },
  note(){
    dialog("Note on page "+(book.index+1),`<textarea maxlength="2000" rows="5" aria-label="Page note" autocomplete="off" spellcheck="false"></textarea>${button("save","Save note","primary")}${book.notes.size?button("export","Download saved notes (.md)"):""}<p>Save an empty note to remove it. Downloads stay on your device.</p>`)
    $("textarea").value=book.notes.get(book.index)||""
    $("textarea").focus()
  },
  save(){
    const value=$("textarea").value.trim()
    if(value) book.notes.set(book.index,value)
    else book.notes.delete(book.index)
    dismiss();read(book.index,"note");announce(value?"Note saved":"Note removed")
  },
  export:downloadNotes,
  rate(){dialog("Rate this book",["Loved it","Liked it","Not for me"].map(s=>button("rating",s,"","aria-pressed="+(s===book.rating))).join("")+"<p>Choose the same rating to clear it.</p>")},
  rating(el){book.rating=book.rating===el.textContent?"":el.textContent;dismiss();details("rate")},
  tag(){
    const area=$("#tags")
    if(!$("#tag-name")){
      area.insertAdjacentHTML("afterbegin",'<form class="actions"><input id="tag-name" aria-label="New tag" placeholder="New tag" maxlength="32" required autocomplete="off"><button>Add</button></form>')
      $("#tags form").onsubmit=e=>{
        e.preventDefault()
        const name=$("#tag-name").value.trim()
        if(!name||book.tags.includes(name)) return announce("Use a new tag name.")
        if(book.tags.length>=20) return announce("This sample holds up to 20 tags per book.")
        book.tags.push(name);details();actions.tag()
      }
    }
    focus("tag-name")
  },
  "remove-tag"(el){book.tags.splice(+el.dataset.i,1);details("tag")},
  theme(){
    undoTheme=true
    dialog("Choose a theme",'<p>Use the arrows to preview. Enter keeps the theme. Escape cancels.</p>'+themes.map((t,i)=>button("paint",t.name,"",`data-i="${i}" aria-pressed="${i===theme}"`)).join(""))
    const items=[...modal.querySelectorAll("[data-act=paint]")]
    items.forEach((el,i)=>{
      el.onfocus=()=>paint(i)
      el.onkeydown=e=>{
        if(["ArrowUp","ArrowDown","ArrowLeft","ArrowRight"].includes(e.key)){
          e.preventDefault();items[(i+themes.length+(["ArrowUp","ArrowLeft"].includes(e.key)?-1:1))%themes.length].focus()
        }
      }
    })
    items[theme].focus()
  },
  paint(el){theme=+el.dataset.i;paint(theme);close()},
  stats(){screen("stats",button("home","‹ Shelf")+'<div id="report"></div>');stats.panel($("#report"))},
  import(){
    if(books.some(b=>b.id==="local")) return dialog("Local sample","<p>Reset this temporary shelf to choose a different book. Save any exports you want first.</p>")
    dialog("Add to shelf",'<p>Choose 1–12 JPEG or PNG pages up to 16 MiB combined. Pages are sorted by file name, with 2 before 10. Files stay in this tab. Reloading clears them.</p><input type="file" aria-label="Choose page images" multiple accept="image/jpeg,image/png"><p role="alert"></p>')
    $("#body input").onchange=async e=>{
      if(!e.target.files.length) return
      const pending=importing=new AbortController()
      e.target.disabled=true
      try {
        const b=await importBook([...e.target.files], pending.signal)
        if(pending.signal.aborted) return
        book=fresh(b);books.push(book);query="";dismiss();details("read")
      } catch(err) {
        if(!pending.signal.aborted){$("#body [role=alert]").textContent=err.message;e.target.disabled=false;e.target.value=""}
      } finally {if(importing===pending) importing=null}
    }
  },
  reset(){dialog("Reset this shelf?",'<p>Clear imported pages, notes, bookmarks, stats and settings in this tab. Downloaded files stay on your device.</p>'+button("clear","Reset shelf","primary"))},
  clear(){reset();announce("Sample shelf restored.")},
  samplePreset(){
    const a=document.createElement("a")
    a.download="ferry-preset.json"
    a.href="data:application/json;charset=utf-8,"+encodeURIComponent(PRESET_SAMPLE)
    a.click()
  },
  preset(){
    dismiss()
    dialog("Choose a reading preset",`<p>Choose a JSON file up to 64 KiB. It stays in this tab. You can review the settings before applying them.</p>
      <input type="file" aria-label="Choose reading preset" accept=".json,application/json"><p role="alert"></p>
      ${button("samplePreset","Save example preset")}`)
    const input=$("#body input"), error=$("#body [role=alert]")
    input.onchange=async()=>{
      const file=input.files[0]
      if(!file) return
      const pending=importing=new AbortController()
      input.disabled=true
      error.textContent=""
      try {
        if(file.size>65536) throw new Error("Choose a file up to 64 KiB.")
        const bytes=await file.arrayBuffer()
        if(pending.signal.aborted || !input.isConnected) return
        const raw=new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(bytes)
        reviewPreset(presets.review(raw,readingChoices()))
      } catch(err) {
        if(pending.signal.aborted) return
        error.textContent=err instanceof TypeError || err instanceof DOMException ? "Choose a readable UTF-8 JSON file." : err.message
        input.disabled=false
        input.value=""
      } finally {if(importing===pending) importing=null}
    }
  },
  applyPreset(){
    try {setChoices(presets.apply(presetReview,readingChoices()),"Reading preset applied.")}
    catch(err) {$("#body [role=alert]").textContent=err.message}
  },
  removePreset(){setChoices(presets.undo(readingChoices()),"Reading preset removed.")},
  help(){
    const active=presets.active()
    dialog("Try Ferry",`<p>Open Night journeys, choose a book, start reading and bookmark a page. Return to Shelf and choose Carry on.</p>
      ${step<0?button("tour","Take a tour","primary"):"<p>Close Help to continue. Skip returns to where you started.</p>"}
      <p>Tab moves between controls. Use arrows within the shelf or to turn pages. Enter opens a book. Escape goes back or leaves the tour. Press ? for help or ⌘ / Ctrl + K to search.</p>
      <h3>In this tab</h3><p>Try the sample books or open your own images. Notes, bookmarks and reading time disappear when you leave or reload. Downloads and screenshots stay on your device.</p>
      ${view==="shelf" && step<0?`<div class="actions">${button("preset",active?"Replace reading preset":"Choose reading preset")}
        ${active?button("removePreset","Remove preset · "+active):""}</div>`:""}
      <details><summary>What changes on Mac?</summary>
        <p>Open folders and archives, keep your place and save bookmarks between visits. You can add notes to piles. Page notes and the reading review are experiments in this tab.</p>
        <p>Pairing and sharing use a running Ferry server on your computer. This sample stays offline and can’t change your library.</p></details>`)
  },
  tour:startTour,
  prior(){tourAt(step-1)},
  skip:stopTour
}
document.addEventListener("click",e=>{
  const el=e.target.closest("[data-act]")
  if(!el) return
  const action=el.dataset.act, before=step
  if(step>=0 && !modal.open && !["prior","skip","help","reset","theme",tour[step][0]].includes(action)){
    announce(tour[step][1]+" Or choose Skip.");return
  }
  if(step===1 && action==="open" && el.dataset.id!=="crossing") return announce("Choose The Last Crossing or skip the tour.")
  actions[action](el)
  if(step>=0 && before===step && tour[step][0]===action){
    if (++step===tour.length) {
      beforeTour=null
      step=-1
      hint()
      stats.reading(book,spread)
      focus("mark")
      announce("Tour complete. You’re back on your saved page.")
    } else {
      hint()
      focus(tour[step][2])
    }
  }
})
modal.oncancel=e=>{e.preventDefault();close()}
document.addEventListener("keydown",e=>{
  if(e.defaultPrevented||e.isComposing||modal.open) return
  if(e.key==="Escape"){
    if($("#tag-name")) {$("#tags form").remove();focus("tag");return}
    if(step>=0) return stopTour()
    e.preventDefault();back();return
  }
  if(e.target.matches("input,textarea,select,[contenteditable]")) return
  if(e.key==="?" && !e.metaKey && !e.ctrlKey) return actions.help()
  if(step>=0) return
  if((e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==="k"){e.preventDefault();shelf("search");return}
  if(view==="reader"&&!e.metaKey&&!e.ctrlKey&&!e.altKey&&["ArrowLeft","ArrowRight"].includes(e.key)){
    e.preventDefault();move((e.key==="ArrowRight")!==rtl?1:-1)
  }
})
window.addEventListener("pagehide",reset)
window.addEventListener("pageshow",e=>{if(e.persisted)reset()})
reset()
