import MetalKit
import simd

/// A book lifting off the shelf and opening at your page. Everything here is worked out from the time and nothing is
/// remembered, so any moment of it can be drawn on its own.
struct Riffle {
  /// What's printed on one side of a sheet: which picture, which part of it, and how wide that part is for its height.
  /// Without a picture it's plain paper.
  struct Face {
    var picture: Int?
    var part = CGRect(x: 0, y: 0, width: 1, height: 1)
    var shape: CGFloat = 1
  }
  /// Where the live page goes on the screen, and what's on it.
  struct Landing {
    var frame: CGRect
    var face: Face
  }
  /// How long each part takes, in seconds. `fade` is the live page taking over at the end.
  static let lift = 0.5, open = 1.05, fade = 0.12

  var room = CGSize.zero
  /// Where the cover was, how round its corners are, and what to put in the gap it leaves.
  var slot = CGRect.zero, corner: CGFloat = 0, hole = SIMD4<Float>(0, 0, 0, 0)
  var rtl = false
  /// The brightness of the paper round the page in the reader.
  var paper: Float = 0
  var cover = Face()
  /// The side you read next, and the side that's been turned over. A narrow screen has only the first.
  var near: Landing?, far: Landing?
  /// Front and back of each sheet that turns, not counting the last one's back: that's the page you land on.
  var turning: [(front: Face, back: Face)] = []

  /// Everything for one moment. `opened` is nothing until the pages are ready.
  func scene(lifted: Double, opened: Double?) -> (air: Air, sheets: [Sheet]) {
    let up = Self.ease(lifted / Self.lift), u = (opened ?? 0) / Self.open, grow = CGFloat(Self.ease((u - 0.2) / 0.8)), way: CGFloat = rtl ? -1 : 1
    // A closed book is the shape its cover has on the shelf. Its pages change to their own shape as it opens.
    let land = near?.frame ?? CGRect(x: 0, y: 0, width: room.height * 0.66, height: room.height)
    let closed = CGSize(width: land.height * slot.width / max(slot.height, 1), height: land.height)
    func size(_ to: CGRect?) -> CGSize { Self.mix(closed, to?.size ?? land.size, grow) }

    let rest = min(room.height * 0.56, room.width * 0.6 * slot.height / max(slot.width, 1)) / closed.height
    let lying = slot.height / closed.height
    let held = lying + (rest - lying) * CGFloat(up), scale = held + (1 - held) * grow
    let tilt = 0.5 * CGFloat(up) * (1 - grow)
    // Where the spine is. A closed book is centred on its cover, and an open one on its spine.
    let swing = CGFloat(Self.ease(u / 0.5)), lean = far == nil ? 0.5 : 0.5 * (1 - swing)
    let middle = CGPoint(x: slot.midX + (room.width / 2 - slot.midX) * CGFloat(up), y: slot.midY + (room.height / 2 - slot.midY) * CGFloat(up))
    let spine = CGPoint(x: middle.x - way * closed.width * scale * lean, y: middle.y)
    let end = CGPoint(x: rtl ? land.maxX : land.minX, y: land.midY)
    let at = CGPoint(x: spine.x + (end.x - spine.x) * grow, y: spine.y + (end.y - spine.y) * grow)

    let night = Float(up) * 0.62, day = Float(Self.ease((u - 0.72) / 0.28))
    var air = Air()
    air.room = SIMD2(Float(room.width), Float(room.height))
    air.spine = SIMD2(Float(at.x - room.width / 2), Float(at.y - room.height / 2))
    (air.scale, air.tilt, air.way) = (Float(scale), Float(tilt), Float(way))
    air.far = Float(max(room.width, room.height)) * 2.1
    air.flat = Float(grow)
    // It gets dark round the book, and then turns into the paper you read on.
    air.dark = SIMD4(SIMD3(repeating: paper * day), night + (1 - night) * day)

    var all: [Sheet] = []
    if hole.w > 0 {
      var gap = Sheet(.gap)
      gap.size = SIMD4(Float(slot.minX), Float(slot.minY), Float(slot.width), Float(slot.height))
      (gap.corner, gap.tint) = (Float(corner), hole)
      all.append(gap)
    }

    // The cover leads, and the sheets follow it one after another.
    let count = turning.count
    let turns = [Self.turn(u / 0.52)] + (0..<count).map { Self.turn((u - 0.2 - 0.3 * Double($0) / Double(max(count - 1, 1))) / 0.46) }
    let thick = Float(closed.width) * 0.045 * Float(up) * Float(1 - grow)
    let page = size(near?.frame)

    var shadow = Sheet(.shadow)
    shadow.size = SIMD4(Float(page.width), Float(page.height), Float(page.width) * max(0, -cos(turns[0])), 0)
    (shadow.height, shadow.fade) = (-thick, Float(up) * Float(1 - grow))
    all.append(shadow)

    var base = Sheet(.paper)
    if opened != nil {
      if thick > 0.5 {
        for kind in [Sheet.Kind.foot, .edge] {
          var side = Sheet(kind)
          (side.size, side.height) = (SIMD4(Float(page.width), Float(page.height), 0, 0), thick)
          all.append(side)
        }
      }
      base.print(near?.face ?? Face(), Face(), page, page)
      base.above = SIMD2(turns.last ?? 0, .pi)
      all.append(base)
      for i in stride(from: count, through: 1, by: -1) {
        var sheet = Sheet(.paper)
        let last = i == count
        let back = last ? far?.face ?? Face() : turning[i - 1].back
        sheet.print(turning[i - 1].front, back, page, size(far?.frame))
        sheet.angle = turns[i]
        sheet.bend = 0.85
        sheet.above = SIMD2(turns[i - 1], last ? 0 : turns[i + 1])
        sheet.height = 0.06 * (Float(count + 1 - i) * (1 - turns[i] / .pi) + (Float(i) + 0.5) * turns[i] / .pi)
        all.append(sheet)
      }
    }
    var board = Sheet(.paper)
    board.print(cover, count == 0 ? far?.face ?? Face() : Face(), Self.mix(closed, page, grow), size(far?.frame))
    board.angle = turns[0]
    board.bend = 0.05
    board.above = SIMD2(.pi, count > 0 ? turns[1] : 0)
    board.height = 0.06 * (Float(count + 1) * (1 - turns[0] / .pi) + 0.5 * turns[0] / .pi)
    // As round as it was on the shelf when it leaves, then the corners of a real book.
    board.corner = Float((corner / max(lying, 0.001)) * CGFloat(1 - up) + closed.width * 0.012 * CGFloat(up) * (1 - grow))
    // The inside of a cover is pale, and there's no print on it.
    board.tint = SIMD4(0.93, 0.92, 0.89, count == 0 ? Float(1 - grow) : 1)
    if count > 0 { board.tint = SIMD4(simd_mix(SIMD3(0.93, 0.92, 0.89), SIMD3(repeating: paper), SIMD3(repeating: day)), 1) }
    all.append(board)

    // On a narrow screen the pages you've turned have nowhere to lie, so they go.
    if far == nil { for i in all.indices where all[i].angle > 1.6 { all[i].fade = 1 - Float(Self.ease((u - 0.62) / 0.3)) } }
    for i in all.indices { all[i].blank = paper }
    return (air, all)
  }

  private static func mix(_ a: CGSize, _ b: CGSize, _ t: CGFloat) -> CGSize { CGSize(width: a.width + (b.width - a.width) * t, height: a.height + (b.height - a.height) * t) }
  static func ease(_ t: Double) -> Double {
    let t = min(max(t, 0), 1)
    return t * t * t * (t * (t * 6 - 15) + 10)
  }
  /// How far over a sheet is: 0 is lying unread, and π is turned.
  private static func turn(_ t: Double) -> Float {
    let t = min(max(t, 0), 1)
    return Float(t * t * (3 - 2 * t)) * .pi
  }

  /// What the shader needs to know about the whole picture. The same order as `Air` in the shader.
  struct Air {
    var room = SIMD2<Float>.zero, spine = SIMD2<Float>.zero
    var dark = SIMD4<Float>.zero
    var scale: Float = 1, tilt: Float = 0, way: Float = 1, far: Float = 1
    var flat: Float = 0
    var spare = SIMD3<Float>.zero
  }
  /// One thing in the picture. The same order as `Sheet` in the shader.
  struct Sheet {
    enum Kind: Int32 { case paper, foot, edge, shadow, gap }
    /// Width and height at the front, then at the back.
    var size = SIMD4<Float>.zero
    var front = SIMD4<Float>.zero, back = SIMD4<Float>.zero
    /// The colour of a back with nothing on it, and how much it hides what is.
    var tint = SIMD4<Float>.zero
    /// How far over the sheets on top of its front and its back are, for the shade they throw.
    var above = SIMD2<Float>(.pi, 0)
    var pictures = SIMD2<Int32>(-1, -1)
    var angle: Float = 0, bend: Float = 0, height: Float = 0, corner: Float = 0
    var fade: Float = 1, blank: Float = 0
    var kind: Int32
    var spare: Int32 = 0
    init(_ kind: Kind) { self.kind = kind.rawValue }

    mutating func print(_ front: Face, _ back: Face, _ a: CGSize, _ b: CGSize) {
      size = SIMD4(Float(a.width), Float(a.height), Float(b.width), Float(b.height))
      (self.front, self.back) = (Self.fill(front, a), Self.fill(back, b))
      pictures = SIMD2(Int32(front.picture ?? -1), Int32(back.picture ?? -1))
    }
    /// The part of the picture that fills the paper without stretching it.
    private static func fill(_ face: Face, _ size: CGSize) -> SIMD4<Float> {
      let much = size.width / max(size.height, 1) / max(face.shape, 0.001)
      let wide = min(1, much), tall = min(1, 1 / much), part = face.part
      return SIMD4(
        Float(part.minX + part.width * (1 - wide) / 2), Float(part.minY + part.height * (1 - tall) / 2), Float(part.width * wide), Float(part.height * tall))
    }
  }
}

/// Draws a `Riffle` on the graphics chip, over whatever is behind it. Nothing in it changes once it's made.
final class Press: @unchecked Sendable {
  static let pictures = 10
  static let steps = 28
  let chip: MTLDevice
  private let queue: MTLCommandQueue
  private let ink: MTLRenderPipelineState, wash: MTLRenderPipelineState
  private let deep: MTLDepthStencilState, shallow: MTLDepthStencilState
  private let none: MTLTexture

  init?(samples: Int) {
    guard let chip = MTLCreateSystemDefaultDevice(), let queue = chip.makeCommandQueue(), let code = try? chip.makeLibrary(source: Self.code, options: nil) else { return nil }
    func make(_ start: String, _ end: String) -> MTLRenderPipelineState? {
      let plan = MTLRenderPipelineDescriptor()
      (plan.vertexFunction, plan.fragmentFunction, plan.rasterSampleCount) = (code.makeFunction(name: start), code.makeFunction(name: end), samples)
      plan.depthAttachmentPixelFormat = .depth32Float
      guard let out = plan.colorAttachments[0] else { return nil }
      (out.pixelFormat, out.isBlendingEnabled) = (.bgra8Unorm, true)
      (out.sourceRGBBlendFactor, out.sourceAlphaBlendFactor) = (.one, .one)
      (out.destinationRGBBlendFactor, out.destinationAlphaBlendFactor) = (.oneMinusSourceAlpha, .oneMinusSourceAlpha)
      return try? chip.makeRenderPipelineState(descriptor: plan)
    }
    func depth(_ on: Bool) -> MTLDepthStencilState? {
      let how = MTLDepthStencilDescriptor()
      (how.depthCompareFunction, how.isDepthWriteEnabled) = (on ? .less : .always, on)
      return chip.makeDepthStencilState(descriptor: how)
    }
    guard let ink = make("sheet", "ink"), let wash = make("whole", "wash"), let deep = depth(true), let shallow = depth(false),
      let none = chip.makeTexture(descriptor: .texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 1, height: 1, mipmapped: false))
    else { return nil }
    (self.chip, self.queue, self.ink, self.wash, self.deep, self.shallow, self.none) = (chip, queue, ink, wash, deep, shallow, none)
  }

  /// `finish` is handed the work before it's sent off, to put the picture on the screen or wait for it.
  func draw(_ scene: (air: Riffle.Air, sheets: [Riffle.Sheet]), _ pictures: [MTLTexture?], into pass: MTLRenderPassDescriptor, finish: (MTLCommandBuffer) -> Void) {
    guard let work = queue.makeCommandBuffer(), let e = work.makeRenderCommandEncoder(descriptor: pass) else { return }
    var air = scene.air
    e.setVertexBytes(&air, length: MemoryLayout<Riffle.Air>.stride, index: 1)
    e.setFragmentBytes(&air, length: MemoryLayout<Riffle.Air>.stride, index: 1)
    e.setFragmentTextures((0..<Self.pictures).map { pictures.indices.contains($0) ? pictures[$0] ?? none : none }, range: 0..<Self.pictures)
    let gaps = scene.sheets.filter { $0.kind == Riffle.Sheet.Kind.gap.rawValue }
    let shades = scene.sheets.filter { $0.kind == Riffle.Sheet.Kind.shadow.rawValue }
    let solid = scene.sheets.filter { $0.kind < Riffle.Sheet.Kind.shadow.rawValue }
    func all(_ list: [Riffle.Sheet]) {
      e.setRenderPipelineState(ink)
      for sheet in list {
        var sheet = sheet
        e.setVertexBytes(&sheet, length: MemoryLayout<Riffle.Sheet>.stride, index: 0)
        e.setFragmentBytes(&sheet, length: MemoryLayout<Riffle.Sheet>.stride, index: 0)
        e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 2 * (Self.steps + 1))
      }
    }
    e.setDepthStencilState(shallow)
    all(gaps)
    e.setRenderPipelineState(wash)
    e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    all(shades)
    e.setDepthStencilState(deep)
    all(solid)
    e.endEncoding()
    finish(work)
    work.commit()
  }

  private static let code = """
    #include <metal_stdlib>
    using namespace metal;
    struct Air { float2 room, spine; float4 dark; float scale, tilt, way, far, flat_; float3 spare; };
    struct Sheet { float4 size, front, back, tint; float2 above; int2 pictures; float angle, bend, height, corner, fade, blank; int kind, spare; };
    struct Out { float4 at [[position]]; float3 p, n; float2 uv; float2 size; };

    vertex float4 whole(uint i [[vertex_id]]) { return float4(i == 1 ? 3 : -1, i == 2 ? 3 : -1, 0, 1); }
    fragment float4 wash(constant Air &air [[buffer(1)]]) { return float4(air.dark.rgb * air.dark.a, air.dark.a); }

    // From the book's own space, where the spine is at 0, to the room. A point at height 0 on a flat book lands exactly.
    float3 place(float3 p, constant Air &air) {
      float c = cos(air.tilt), s = sin(air.tilt);
      p = float3(p.x * air.way, p.y * c - p.z * s, p.y * s + p.z * c) * air.scale;
      return p + float3(air.spine, 0);
    }
    float4 seen(float3 p, constant Air &air) {
      float w = 1 - p.z / air.far;
      return float4(p.x / air.room.x * 2, -p.y / air.room.y * 2, (.5 - p.z / air.far * .4) * w, w);
    }
    vertex Out sheet(uint i [[vertex_id]], constant Sheet &m [[buffer(0)]], constant Air &air [[buffer(1)]]) {
      float along = float(i / 2) / \(steps), down = i & 1; Out o; o.uv = float2(along, down); o.size = m.size.xy;
      if (m.kind == 4) {
        float2 p = m.size.xy - 1 + (m.size.zw + 2) * o.uv; o.size = m.size.zw + 2; o.p = o.n = 0;
        o.at = float4(p.x / air.room.x * 2 - 1, 1 - p.y / air.room.y * 2, 0, 1);
        return o;
      }
      float3 p, n; float w = m.size.x, h = m.size.y;
      if (m.kind == 3) {
        float2 low = float2(-m.size.z, -h / 2), high = float2(w, h / 2), room = float2(h * .16);
        p = float3(mix(low - room, high + room, o.uv), m.height); n = float3(0, 0, 1);
        p.y += h * .03; o.size = high - low;
      } else if (m.kind == 1) {
        p = float3(along * w, h / 2, -down * m.height); n = float3(0, 1, 0);
      } else if (m.kind == 2) {
        p = float3(w, (along - .5) * h, -down * m.height); n = float3(1, 0, 0);
      } else {
        // The edge of a page trails behind its spine, so the paper bends as it goes over.
        float over = m.angle / M_PI_F, bend = m.bend * sin(m.angle);
        w = mix(m.size.x, m.size.z, over); h = mix(m.size.y, m.size.w, over); o.size = float2(w, h);
        float a = m.angle - bend * along;
        float2 q = bend < .001 ? along * float2(cos(m.angle), sin(m.angle)) : float2(sin(m.angle) - sin(a), cos(a) - cos(m.angle)) / bend;
        p = float3(q.x * w, (down - .5) * h, q.y * w + m.height); n = float3(-sin(a), 0, cos(a));
      }
      o.p = place(p, air); o.n = place(n, air) - float3(air.spine, 0); o.at = seen(o.p, air);
      return o;
    }
    float box(float2 p, float2 half_, float r) { float2 q = abs(p) - half_ + r; return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r; }
    // How much light gets under a sheet that's part of the way over.
    float under(float along, float angle) {
      if (angle > 3.1) return 1;
      float reach = max(cos(angle), 0.0) + .12, low = 1 - angle / M_PI_F;
      return 1 - .42 * low * (1 - smoothstep(reach * .55, reach * 1.15, along)) * smoothstep(0.0, .06, angle);
    }
    fragment float4 ink(Out in [[stage_in]], constant Sheet &m [[buffer(0)]], constant Air &air [[buffer(1)]], array<texture2d<float>, \(pictures)> pictures [[texture(0)]]) {
      constexpr sampler s(filter::linear, mip_filter::linear, max_anisotropy(8), address::clamp_to_edge);
      if (m.kind == 4) {
        float d = box((in.uv - .5) * in.size, in.size / 2, m.corner + 1), a = m.tint.a * (1 - smoothstep(-.5, .5, d));
        return float4(m.tint.rgb * a, a);
      }
      if (m.kind == 3) {
        float soft = m.size.y * .16; float2 p = (in.uv - .5) * (in.size + soft * 2);
        float a = .55 * m.fade * (1 - smoothstep(-soft * .7, soft, box(p, in.size / 2, soft * .5)));
        return float4(0, 0, 0, a * a * 1.6);
      }
      float3 n = normalize(in.n), look = normalize(float3(0, 0, air.far) - in.p);
      if (m.kind < 3 && m.kind > 0) {
        // The edges of all the pages under it.
        float line = .86 + .1 * sin(in.uv.y * 40);
        return float4(float3(.86, .84, .79) * line * (m.kind == 1 ? .82 : .7), 1);
      }
      bool front = dot(n, look) > 0;
      if (!front) n = -n;
      float along = in.uv.x, across = (front == (air.way > 0)) ? along : 1 - along;
      float4 part = front ? m.front : m.back; int which = front ? m.pictures.x : m.pictures.y;
      // Plain paper turns into whatever is round the page in the reader.
      float3 c = mix(float3(.95, .94, .91), float3(m.blank), smoothstep(.3, .95, air.flat_));
      if (which >= 0) c = pictures[clamp(which, 0, \(pictures - 1))].sample(s, part.xy + part.zw * float2(across, in.uv.y)).rgb;
      if (!front) c = mix(c, m.tint.rgb, m.tint.a);
      // A page facing you is exactly the colour it is. The light comes from above and a little to one side.
      float3 sun = normalize(float3(-.25 * air.way, -.35, 1)); float lit = clamp(.42 + .58 * dot(n, sun) / sun.z, .3, 1.06);
      float shade = lit * under(along, front ? m.above.x : M_PI_F - m.above.y);
      shade *= 1 - .3 * exp(-along * 14) * step(.02, 3.1416 - m.angle + (front ? 1 : 0)) * (m.angle > 0 || !front ? 1 : .6);
      c *= mix(shade, 1.0, smoothstep(.8, 1.0, air.flat_));
      float a = m.fade;
      if (m.corner > 0) a *= 1 - smoothstep(-fwidth(in.uv.y) * in.size.y, 0.0, box((in.uv - .5) * in.size, in.size / 2, m.corner));
      if (a < .01) discard_fragment();
      return float4(c * a, a);
    }
    """
}
