// Only this temporary shelf has sample books. The installed reader starts empty.
function makeBooks() {
  const cream = "#fff6dd", ink = "#142638", gold = "#ffd062", coral = "#f66546", mint = "#8fd5c8"
  const svg = body => "data:image/svg+xml;charset=utf-8," + encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="880" viewBox="0 0 600 880">' + body + '</svg>')
  const group = (x, y, body, scale = 1) => `<g transform="translate(${x} ${y}) scale(${scale})">${body}</g>`
  const rect = (x, y, w, h, fill) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${fill}"/>`
  const dot = (cx, cy, r, fill) => `<circle cx="${cx}" cy="${cy}" r="${r}" fill="${fill}"/>`
  const path = (d, fill, stroke = "none", width = 0) => `<path d="${d}" fill="${fill}" stroke="${stroke}" stroke-width="${width}"/>`
  const text = (x, y, size, fill, words) => `<text x="${x}" y="${y}" font-family="Helvetica,Arial,sans-serif" font-weight="700" font-size="${size}" fill="${fill}">${words}</text>`
  const repeat = (n, draw) => Array.from({length:n}, (_, i) => draw(i)).join("")
  const stars = repeat(38, i => dot((i * 89 + 35) % 548, (i * 47 + 20) % 219, 1 + i % 3, cream))
  const water = (y, fill, lines) => rect(0,y,552,320-y,fill) + repeat(Math.floor((310-y)/23),
    i => path(`M-20 ${y+12+i*23} q16 -13 32 0` + " t32 0".repeat(18), "none", lines, 4))
  const ship = group(-100,-70,
    rect(98,0,23,56,coral) + rect(98,11,23,12,cream) + rect(60,33,90,34,cream) + rect(26,63,148,35,cream)
    + repeat(5,i => rect(37+27*i,71,17,17,ink) + rect(40+27*i,74,11,11,gold))
    + repeat(3,i => rect(70+26*i,42,17,15,ink))
    + path("M0 98H200L174 138H26Z",coral) + path("M6 107H194L189 115H11Z",cream))
  const fox = path("M-116 -100 L-42 -64H42L116 -100L95 18L0 110L-95 18Z",coral)
    + path("M-116 -100L-42 -64L-85 -39ZM116 -100L42 -64L85 -39Z","#a73531")
    + path("M-95 18L-26 30L0 110ZM95 18L26 30L0 110Z",cream)
    + path("M0 -64L26 30L0 105L-26 30Z","#c5412c")
    + dot(-46,-10,8,ink) + dot(46,-10,8,ink) + path("M-13 96H13L0 111Z",ink)
  const boat = path("M-150 -25H150L84 40H-84Z", cream) + path("M-90 -25L0 -105L90 -25Z",gold)
    + path("M-80 40L-16 -25H150L84 40Z",coral) + path("M0 -105V-25H-90Z",cream)
  const shell = path("M-32 78L-113 -13Q-117 -101 -7 -107Q109 -107 113 -13L32 78Z",cream)
    + repeat(7,i => `<g transform="rotate(${(i-3)*15} 0 75)">${path("M0 75L0 -77","none","#ee956b",5)}</g>`)
    + path("M-32 74H32L46 96H-46Z",cream)
  const bloom = repeat(10,i => `<ellipse transform="rotate(${i*36})" cy="-49" rx="19" ry="50" fill="${i%2 ? "#f09ab4" : cream}"/>`)
    + dot(0,0,27,gold) + repeat(7,i => dot(Math.cos(i*0.9)*17, Math.sin(i*0.9)*17,3,ink))
  const leaf = path("M0 0Q-4 -100 -101 -80Q-96 -5 0 0M0 38Q6 -60 105 -51Q94 38 0 38",mint)
  function cover(title, bg, fg, motif, n) {
    const bands = repeat(6,i => rect(0,757+i*14,600,4,fg))
    return svg(rect(0,0,600,880,bg) + text(46,102, title.length > 12 ? 56 : 76,fg,title)
      + text(49,151,22,fg,`F E R R Y     /     0${n}`) + group(0,226,motif)
      + rect(0,750,600,130,bg) + bands + '<rect width="16" height="880" opacity=".12"/>')
  }
  // Each panel has the same aspect ratio as the other stories, with live alt text for the whole page.
  const panel = (y, bg, art, line) => group(24,y,
    `<svg width="552" height="320" overflow="hidden">${rect(0,0,552,320,bg)}${art}</svg>`
    + rect(0,320,552,84,cream) + text(18,372,29,ink,line) + rect(0,320,552,4,ink))
  const page = (a,b,alt) => ({
    src:svg(rect(0,0,600,880,ink) + panel(24,...a) + panel(452,...b)),
    alt:`${alt} ${a[2]} ${b[2]}`
  })
  const book = (id,title,description,cover,pages) => ({id,title,author:"Ferry",description,cover,pages})
  const night = "#1c2451", forest = "#143e3c", sand = "#ffd7ab", blue = "#22647b", dusk = "#46235c"
  const rain = repeat(12,i => path(`M${i*52} 0l-60 180m35 12l-45 135`,"none","#4a7578",4))
  const lights = repeat(9,i => dot(56+i*55,110+Math.sin(i)*25,7,gold))
  const sprout = (x,y,size) => group(x,y,rect(-4,0,8,300,mint) + group(0,103,leaf) + bloom,size)
  return [
    book("crossing","The Last Crossing","A question on a rainy dock, and a light that crosses the sea.",
      cover("The Last Crossing",night,cream,stars + dot(426,95,77,gold) + water(260,night,"#586ca0")
        + group(300,221,ship,1.86) + group(0,221,water(99,night,"#586ca0")),1),
      [
        "A child in a red coat waits by a moonlit ferry. “Is it still running?” A lantern answers, “While someone has the light.”",
        "“What if your boat stops?” The sailor holds up a lantern. “Then the next one already has the cargo.”",
        "A dotted line of light links four ferries across the dark sea. And the light went on."
      ].map((alt,i) => ({ src:"data:image/webp;base64," + SAMPLE[i], alt }))),
    book("fox","Paper Fox","A paper fox has to change shape to get home.",
      cover("Paper Fox",forest,cream,repeat(11,i => path(`M0 ${i*43}L300 ${100+i*43}L600 ${i*43}`,"none","#28635c",6))
        + group(300,255,fox,1.8),2),[
        page([forest, stars + group(272,154,fox), "I learnt one fold at a time."],
          [forest, rain + water(241,blue,mint) + group(147,147,fox,0.84), "Then the rain took the bridge."],
          "A folded fox looks across rising water."),
        page([blue, water(166,blue,mint) + path("M116 160L275 28L436 160L275 292Z",cream)
          + path("M116 160L275 28V160L436 160L275 292Z",coral), "I unfolded my ears."],
          [forest, rain + water(180,blue,mint) + group(270,164,boat), "And folded a sail."],
          "The fox becomes a square of paper, then a boat."),
        page([blue, dot(417,112,80,gold) + water(177,blue,mint) + group(105,173,boat,0.58)
            + path("M310 320Q389 220 552 217V320Z",sand), "Across the river, I heard a bark."],
          [sand, group(172,156,fox,0.87) + group(397,172,fox,0.65), "I knew the way back to fox."],
          "The boat reaches a sandy shore. Two paper foxes meet.")
      ]),
    book("tide","Low Tide","At dawn the beach has a message for a sleepy harbour.",
      cover("Low Tide",sand,ink,dot(300,218,192,coral) + repeat(11,i => rect(0,218+i*25,600,5+i,sand))
        + group(300,297,shell,1.34),3),[
        page([night, stars + dot(102,90,55,cream) + water(161,blue,mint), "All night, the sea whispered."],
          [sand, water(264,blue,mint) + group(289,155,shell), "At dawn it left a message."],
          "The sea recedes in the moonlight, leaving a scallop shell."),
        page([coral, group(124,152,shell,0.78) + repeat(4,i => path(`M${238+i*65} 86q64 64 0 128`,"none",cream,9)), "I put it to my ear."],
          [sand, repeat(4,i => group(75+i*136,161,shell,0.5)), "“Wake up. Wake up. Wake up.”"],
          "Sound ripples out of one shell. A chorus of shells answers."),
        page([sand, dot(275,189,90,coral) + water(197,blue,mint) + group(385,180,ship,0.7), "A boat blew its horn."],
          [sand, dot(270,117,100,coral) + water(230,blue,mint) + lights + group(95,188,shell,0.46), "The sun finally got up."],
          "A ferry passes the sunrise. A bright sun floats above the waves.")
      ]),
    book("garden","Night Garden","A gardener stays up late to meet a shy flower.",
      cover("Night Garden",dusk,cream,stars + repeat(5,i => sprout(26+i*137,i%2 ? 276 : 392,0.83))
          + sprout(300,166,1.48),4),[
        page([sand, dot(434,79,51,coral) + rect(272,104,8,214,forest) + group(276,199,leaf) + dot(276,98,41,forest), "No flower by breakfast."],
          [coral, dot(98,251,94,gold) + rect(272,104,8,214,forest) + group(276,199,leaf) + dot(276,98,41,forest), "None by tea."],
          "The green bud remains closed from morning to sunset."),
        page([dusk, stars + dot(416,88,57,cream) + rect(272,104,8,214,mint) + group(276,199,leaf)
            + dot(276,98,41,mint) + dot(276,83,23,cream), "At midnight, one white petal."],
          [dusk, stars + sprout(276,124,1.08), "Then nine more."],
          "A white petal peeks out under the moon. The flower opens."),
        page([night, stars + repeat(4,i => sprout(70+137*i,96+45*(i%2),0.7)), "I ran to wake the garden."],
          [dusk, stars + repeat(5,i => sprout(55+111*i,98+59*(i%2),0.58)) + sprout(276,196,1.05), "It was already awake."],
          "Rows of flowers open at once under the stars.")
      ])
  ]
}

// Check dimensions before handing any pixels to the decoder. The browser still
// has to decode each page successfully. Never use the user-supplied MIME type.
function imageSize(bytes) {
  const v = new DataView(bytes), byte = i => v.getUint8(i), word = i => v.getUint16(i), size = bytes.byteLength
  if (size >= 33 && v.getUint32(0) === 0x89504e47 && v.getUint32(4) === 0x0d0a1a0a &&
      v.getUint32(8) === 13 && v.getUint32(12) === 0x49484452) {
    for (let at = 8; at + 12 <= size;) {
      const type = v.getUint32(at+4)
      if (type === 0x6163544c) throw Error("Choose a still PNG instead of an animation.")
      at += v.getUint32(at) + 12
      if (type === 0x49454e44 && at === size) return ["image/png", v.getUint32(16), v.getUint32(20)]
    }
  }
  if (size >= 4 && word(0) === 0xffd8) {
    for (let at = 2; at + 4 <= size && byte(at) === 255;) {
      while (at < size && byte(at) === 255) at++
      if (at + 3 > size) break
      const code = byte(at++), length = word(at)
      if (length < 2 || at + length > size || code === 0xda) break
      if ([0xc0, 0xc1, 0xc2].includes(code) && length >= 8) return ["image/jpeg", word(at+5), word(at+3)]
      at += length
    }
  }
  throw Error("Choose complete JPEG or still PNG images.")
}

async function importBook(files, signal) {
  if (!files.length || files.length > 12) throw Error("Choose 1 to 12 images.")
  const ordered = Array.from(files), compare = new Intl.Collator(undefined, { numeric:true }).compare
  if (ordered.reduce((n,f) => n + f.size,0) > 16 * 1024 * 1024) throw Error("Choose up to 16 MiB of images in total.")
  ordered.sort((a,b) => compare(a.name,b.name))
  const pages = []
  let pixels = 0
  for (const file of ordered) {
    signal?.throwIfAborted()
    const bytes = await file.arrayBuffer()
    signal?.throwIfAborted()
    const [type,w,h] = imageSize(bytes)
    if (!w || !h || w > 8192 || h > 8192 || w*h > 8000000)
      throw Error("Use images up to 8 megapixels and 8,192 pixels on either side.")
    pixels += w*h
    if (pixels > 24000000) throw Error("Choose fewer images, up to 24 megapixels in total.")
    const blob = new Blob([bytes], {type})
    const bitmap = await createImageBitmap(blob).catch(() => { throw Error("A page could not be read. Try another image.") })
    try {
      signal?.throwIfAborted()
      if (bitmap.width * bitmap.height !== w*h) throw Error("The page dimensions changed. Try another image.")
    } finally { bitmap.close() }
    const src = await new Promise((resolve,reject) => {
      const reader = new FileReader(), abort = () => reader.abort()
      reader.onload = () => resolve(reader.result)
      reader.onerror = () => reject(Error("A page could not be opened."))
      reader.onabort = () => reject(signal.reason)
      reader.onloadend = () => signal?.removeEventListener("abort",abort)
      signal?.addEventListener("abort",abort,{once:true})
      reader.readAsDataURL(blob)
    })
    signal?.throwIfAborted()
    pages.push({src, alt:"Local image, page " + (pages.length + 1)})
  }
  return {id:"local", title:"My pages", author:"This device", description:"Temporary images in file name order.", cover:pages[0].src, pages}
}
