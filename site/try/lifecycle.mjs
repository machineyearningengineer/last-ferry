import assert from "node:assert/strict"

// Exercise the built document, including work that can finish after the user leaves.
export async function lifecycle(page, act, clean) {
  const selected = "app/assets/app/icon.png"
  const start = () => page.evaluate(() => {
    const objects = new Set()
    const create = URL.createObjectURL.bind(URL), revoke = URL.revokeObjectURL.bind(URL)
    URL.createObjectURL = blob => {
      const url = create(blob)
      objects.add(url)
      return url
    }
    URL.revokeObjectURL = url => { objects.delete(url); revoke(url) }
    window.liveObjects = () => objects.size
  })
  const fresh = async () => {
    await page.locator("#book-pile").waitFor()
    assert.equal(await page.locator("#book-local,#resume-book,textarea,dialog[open],#guide:not([hidden])").count(),0)
    assert.equal(await page.locator("#search").inputValue(),"")
    assert.equal(await page.locator("#layout").innerText(),"Spines")
    await act("stats")
    await page.getByRole("button",{name:"Count reading time"}).waitFor()
    assert.equal(await page.locator(".poster").count(),0)
    await act("home")
    await clean(page)
  }

  await start()
  await act("stats")
  await page.getByRole("button",{name:"Count reading time"}).click()
  await act("home")
  await act("import")
  await page.locator("dialog input").setInputFiles(selected)
  await page.locator("#read").waitFor()
  await act("read")
  await act("mark")
  await act("note")
  await page.locator("textarea").fill("A temporary note")
  await act("save")
  await act("home")
  await act("stats")
  const ready=page.waitForEvent("download")
  await page.getByRole("button",{name:"Save text"}).click()
  await ready
  assert.equal(await page.evaluate(()=>window.liveObjects()),1)
  await act("home")
  await act("tour")
  await act("reset")
  await act("clear")
  assert.equal(await page.evaluate(()=>window.liveObjects()),0)
  await fresh()

  // Hold the decode after opening the real image. Reset must close that bitmap
  // even if it resolves after its dialog and temporary shelf have gone.
  await page.evaluate(()=>{
    const decode=window.createImageBitmap.bind(window)
    window.createImageBitmap=async blob=>{
      const bitmap=await decode(blob)
      return new Promise(resolve=>{
        window.finishImage=()=>{resolve(bitmap);window.bitmapWidth=()=>bitmap.width}
      })
    }
  })
  await act("import")
  await page.locator("dialog input").setInputFiles(selected)
  await page.waitForFunction(()=>!!window.finishImage)
  await page.keyboard.press("Escape")
  await act("reset");await act("clear")
  await page.evaluate(()=>window.finishImage())
  await page.waitForFunction(()=>window.bitmapWidth()===0)
  await fresh()

  await act("unfold")
  await page.locator("#book-fox").click()
  await act("read")
  await act("note")
  await page.locator("textarea").fill("Unsaved draft")
  await page.reload()
  await fresh()
  console.log("Reset released the download URL and pending bitmap. Reload removed the draft, timer and resume target.")
}

// The headless shell reloads on Back. A full Chromium session can restore the
// actual document, including any form contents the page forgot to clear.
export async function cachedReturn(chromium,base,away,routeDocument,clean) {
  const browser = await chromium.launch({channel:"chromium",ignoreDefaultArgs:["--disable-back-forward-cache"]})
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(4000)
    await page.context().route("**/*",routeDocument)
    await page.goto(base)
    for (const id of ["book-pile","book-fox","read","note"]) await page.locator("#"+id).click()
    await page.locator("textarea").fill("Draft before navigating away")
    await page.evaluate(()=>{
      window.addEventListener("pageshow",e=>{window.restoredFromCache=e.persisted})
    })
    await page.goto(away)
    await page.goBack({waitUntil:"commit"})
    await page.locator("#book-pile").waitFor()
    assert.equal(await page.evaluate(()=>window.restoredFromCache),true,"Expected a cached page, got a reload")
    assert.equal(await page.locator("#resume-book,dialog[open],textarea").count(),0)
    await clean(page)
    console.log("Restored from browser back/forward cache with a fresh shelf")
  } finally {await browser.close()}
}
