import MetalKit

/// One thing in the picture: four corners, a colour, and how to fill it.
struct Mark {
  enum Fill: Float { case flat, pill, glow, cover, mirror }
  // Two along the top and two along the bottom.
  var a: SIMD2<Float>, b: SIMD2<Float>, c: SIMD2<Float>, d: SIMD2<Float>
  var colour: SIMD4<Float>
  var fill: Float
  /// For a pill, how many times longer it is than it is thick. For a glow, how tightly it's gathered in the middle. For a
  /// boat, how big one of its own numbers is. For a mirror, which part of the cover it starts at.
  var more: Float = 0
  var cover: Int32 = -1
  /// For a boat, how far down the water covers it from. For a mirror, which part of the cover it ends at.
  var spare: Float = 0
  /// Where the lamp that's lighting it is, how far that reaches, and how strongly. No reach is no light.
  var lit: SIMD4<Float> = .zero

  init(_ corners: [SIMD2<Float>], _ colour: SIMD4<Float>, _ fill: Fill = .flat, more: Float = 0, cover: Int = -1) {
    (a, b, c, d) = (corners[0], corners[1], corners[2], corners[3])
    (self.colour, self.fill, self.more, self.cover) = (colour, fill.rawValue, more, Int32(cover))
  }
  /// A line with round ends.
  init(from: SIMD2<Float>, to: SIMD2<Float>, thick: Float, _ colour: SIMD4<Float>) {
    let way = to - from, long = max(simd_length(way), 0.001), r = thick / 2
    let on = way / long * r, up = SIMD2(-on.y, on.x)
    self.init([from - on - up, to + on - up, from - on + up, to + on + up], colour, .pill, more: long / thick)
  }
  /// Light round a point.
  init(glow at: SIMD2<Float>, _ size: SIMD2<Float>, _ much: Float, hard: Float) {
    self.init([at + SIMD2(-size.x, -size.y), at + SIMD2(size.x, -size.y), at + SIMD2(-size.x, size.y), at + size], SIMD4(1, 1, 1, much), .glow, more: hard)
  }
}

/// What the sky and fog need to know. The same order as `Air` in the shader.
struct Air {
  var size: SIMD2<Float>
  var lamp: SIMD2<Float>
  /// Left, top, right and bottom of the words.
  var quiet: SIMD4<Float>
  var time: Float, horizon: Float, spread: Float, warm: Float, reach: Float
  var spare: SIMD3<Float> = .zero
}

/// Draws a picture on the graphics chip. It knows nothing about boats.
@MainActor final class Light {
  nonisolated static let covers = 12
  private let queue: MTLCommandQueue
  private let dusk: MTLRenderPipelineState, sky: MTLRenderPipelineState, marks: MTLRenderPipelineState, fog: MTLRenderPipelineState
  private let grain: MTLRenderPipelineState, thick: MTLRenderPipelineState
  private let small: MTLTexture
  private let blank: MTLTexture
  let chip: MTLDevice

  /// Nothing, if this device can't draw it. Then the words are on plain night, and everything still works.
  init?(samples: Int, colour: MTLPixelFormat) {
    guard let chip = MTLCreateSystemDefaultDevice(), let queue = chip.makeCommandQueue(), let code = try? chip.makeLibrary(source: Self.code, options: nil) else { return nil }
    (self.chip, self.queue) = (chip, queue)
    enum Mix { case none, over, screen }
    func make(_ start: String, _ end: String, _ mix: Mix, samples: Int, format: MTLPixelFormat) -> MTLRenderPipelineState? {
      let plan = MTLRenderPipelineDescriptor()
      (plan.vertexFunction, plan.fragmentFunction, plan.rasterSampleCount) = (code.makeFunction(name: start), code.makeFunction(name: end), samples)
      guard let out = plan.colorAttachments[0] else { return nil }
      out.pixelFormat = format
      out.isBlendingEnabled = mix != .none
      (out.sourceRGBBlendFactor, out.sourceAlphaBlendFactor) = (.one, .one)
      out.destinationRGBBlendFactor = mix == .screen ? .oneMinusSourceColor : .oneMinusSourceAlpha
      out.destinationAlphaBlendFactor = .oneMinusSourceAlpha
      return try? chip.makeRenderPipelineState(descriptor: plan)
    }
    // Fog is soft, so a small picture of it stretched up looks the same and costs far less.
    let little = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rg16Float, width: 160, height: 160, mipmapped: false)
    little.usage = [.renderTarget, .shaderRead]
    little.storageMode = .private
    guard let dusk = make("whole", "dusk", .none, samples: samples, format: colour), let sky = make("whole", "sky", .none, samples: samples, format: colour), let marks = make("mark", "fill", .over, samples: samples, format: colour),
      let fog = make("whole", "fog", .screen, samples: samples, format: colour), let grain = make("whole", "grain", .over, samples: samples, format: colour),
      let thick = make("whole", "thick", .none, samples: 1, format: .rg16Float), let small = chip.makeTexture(descriptor: little),
      let blank = chip.makeTexture(descriptor: .texture2DDescriptor(pixelFormat: .rgba8Unorm, width: 1, height: 1, mipmapped: false))
    else { return nil }
    self.dusk = dusk
    (self.sky, self.marks, self.fog, self.grain, self.thick, self.small, self.blank) = (sky, marks, fog, grain, thick, small, blank)
  }

  /// `behind` is under the fog and `front` is over it. `outside` is on your desktop, which shows through.
  func draw(in view: MTKView, _ air: Air, behind: [Mark], front: [Mark], covers: [MTLTexture?], outside: Bool = false) {
    guard let pass = view.currentRenderPassDescriptor, let drawable = view.currentDrawable, let work = queue.makeCommandBuffer() else { return }
    var air = air
    let first = MTLRenderPassDescriptor()
    first.colorAttachments[0].texture = small
    (first.colorAttachments[0].loadAction, first.colorAttachments[0].storeAction) = (.dontCare, .store)
    func whole(_ e: MTLRenderCommandEncoder, _ how: MTLRenderPipelineState) {
      e.setRenderPipelineState(how)
      e.setFragmentBytes(&air, length: MemoryLayout<Air>.stride, index: 0)
      e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
    }
    func all(_ e: MTLRenderCommandEncoder, _ list: [Mark]) {
      guard !list.isEmpty, let data = chip.makeBuffer(bytes: list, length: MemoryLayout<Mark>.stride * list.count) else { return }
      e.setRenderPipelineState(marks)
      e.setVertexBuffer(data, offset: 0, index: 0)
      e.setVertexBytes(&air, length: MemoryLayout<Air>.stride, index: 1)
      e.setFragmentBytes(&air, length: MemoryLayout<Air>.stride, index: 0)
      e.setFragmentTextures((0..<Self.covers).map { covers.indices.contains($0) ? covers[$0] ?? blank : blank }, range: 0..<Self.covers)
      e.drawPrimitives(type: .triangleStrip, vertexStart: 0, vertexCount: 4, instanceCount: list.count)
    }
    let foggy = air.spread > 0 && !outside
    if foggy, let e = work.makeRenderCommandEncoder(descriptor: first) {
      whole(e, thick)
      e.endEncoding()
    }
    guard let e = work.makeRenderCommandEncoder(descriptor: pass) else { return }
    whole(e, outside ? dusk : sky)
    all(e, behind)
    if foggy {
      e.setFragmentTexture(small, index: 0)
      whole(e, fog)
    }
    all(e, front)
    whole(e, grain)
    e.endEncoding()
    work.present(drawable)
    work.commit()
  }

  // The fog is site/fog.js, which was adapted from a field made on openshaders.com.
  private static let code = """
    #include <metal_stdlib>
    using namespace metal;
    struct Air { float2 size, lamp; float4 quiet; float time, horizon, spread, warm, reach; float3 spare; };
    struct Mark { float2 a, b, c, d; float4 colour; float fill, more; int cover; float spare; float4 lit; };
    struct Whole { float4 at [[position]]; float2 uv; };
    struct One { float4 at [[position]]; float2 uv; float4 colour [[flat]]; float fill [[flat]]; float more [[flat]]; int cover [[flat]]; float spare [[flat]]; float4 lit [[flat]]; float2 p; };

    vertex Whole whole(uint i [[vertex_id]]) {
      float2 p = float2(i == 1 ? 3 : -1, i == 2 ? 3 : -1);
      return { float4(p, 0, 1), float2(p.x + 1, 1 - p.y) / 2 };
    }
    vertex One mark(uint i [[vertex_id]], uint n [[instance_id]], const device Mark *all [[buffer(0)]], constant Air &air [[buffer(1)]]) {
      Mark m = all[n];
      float2 p = i == 0 ? m.a : i == 1 ? m.b : i == 2 ? m.c : m.d, uv = float2(i & 1, i >> 1);
      return { float4(p.x / air.size.x * 2 - 1, 1 - p.y / air.size.y * 2, 0, 1), uv, m.colour, m.fill, m.more, m.cover, m.spare, m.lit, p };
    }
    fragment float4 fill(One in [[stage_in]], constant Air &air [[buffer(0)]], array<texture2d<float>, \(covers)> covers [[texture(0)]]) {
      float much = 1; float3 colour = in.colour.rgb;
      if (in.fill == 1) {
        float2 p = (in.uv * 2 - 1) * float2(in.more + 1, 1);
        float d = length(float2(max(abs(p.x) - in.more, 0.0), p.y)), soft = min(fwidth(p.y), .5); // A line thinner than a pixel would be all edge.
        much = 1 - smoothstep(1 - soft, 1.0, d);
      } else if (in.fill == 2) {
        // Light adds to what's there, and hides only a little of it.
        float r = min(length(in.uv * 2 - 1), 1.0), g = in.colour.a * (1 - r * r) * (1 - r * r) / (1 + r * r * in.more);
        return float4(float3(1, (178 - r * 50) / 255, (64 - r * 34) / 255) * g, g * .4);
      } else if (in.fill >= 3) {
        constexpr sampler s(filter::linear, mip_filter::linear);
        float2 uv = in.fill == 4 ? float2(in.uv.x, mix(in.more, in.spare, in.uv.y)) : in.uv;
        colour = covers[clamp(in.cover, 0, \(covers - 1))].sample(s, uv).rgb;
      }
      if (in.lit.z > 0) {
        float d = saturate((length(in.p - in.lit.xy) / in.lit.z - .07) / .93);
        float3 warm = mix(colour, float3(1, .886, .627), in.lit.w), far = mix(colour, float3(.2, .325, .353), .34);
        colour = d < .45 ? mix(warm, colour, d / .45) : mix(colour, far, (d - .45) / .55);
      }
      // The water comes up the hull, and never in a straight line.
      if (in.fill != 1 && in.fill != 4 && in.spare > 0) {
        float x = in.p.x / in.more, edge = in.spare + (1.8 + sin(x * .31 + air.time * 1.9) * .42 + sin(x * .13 - air.time * 1.2) * .38) * in.more, soft = fwidth(in.p.y);
        much *= 1 - smoothstep(edge - soft, edge + soft, in.p.y);
      }
      float a = in.colour.a * much;
      return float4(colour * a, a);
    }
    fragment float4 sky(Whole in [[stage_in]], constant Air &air [[buffer(0)]]) {
      float2 p = in.uv * air.size; float t = air.time, wide = max(air.size.x, air.size.y);
      float3 c = mix(float3(.024, .051, .059), float3(.043, .086, .098), air.spread);
      const float3 where_[3] = { float3(.2, .1, .75), float3(.8, .3, .8), float3(.5, .65, .6) };
      const float3 tint[3] = { float3(.129, .341, .373), float3(.29, .314, .471), float3(.129, .341, .373) };
      const float sway[3] = { .11, .08, .13 };
      for (int i = 0; i < 3; i++) {
        float2 at = float2(air.size.x * (where_[i].x + sin(t * sway[i] + where_[i].z * 9) * .12), air.horizon * where_[i].y);
        c = mix(c, tint[i], .2 * air.spread * max(0.0, 1 - length(p - at) / (wide * where_[i].z)));
      }
      float low = (air.size.y - air.horizon) * .5;
      return float4(mix(c, float3(.29, .431, .455), .2 * air.spread * max(0.0, 1 - abs(p.y - air.horizon) / low)), 1);
    }
    // Night over your desktop. It's thinner where the lamp is, and clears from the lamp outwards where the window is.
    // `spare` is how dark, how far the lamp reaches and how much it shows.
    fragment float4 dusk(Whole in [[stage_in]], constant Air &air [[buffer(0)]]) {
      float2 p = in.uv * air.size; float d = length(p - air.lamp), r = min(d / air.spare.y, 1.0), a = air.spare.x * (1 - air.spare.z * (1 - r * r) * (1 - r * r));
      float2 middle = (air.quiet.xy + air.quiet.zw) / 2, q = abs(p - middle) - (air.quiet.zw - air.quiet.xy) / 2 + 16;
      float in_window = 1 - smoothstep(-.5, .5, length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - 16), far = min(d / max(air.reach, 1.0), 1.0);
      a *= 1 - in_window * pow(1 - far * far, 1.5);
      return float4(float3(.016, .035, .043) * a, a);
    }
    // How thick it is, and how far it leans from teal to violet.
    float2 field(float2 pos, float T) {
      const float2 EYE = float2(-.50878, -.44907);
      float t = T * .3 + 59.417, b = (-sin(T * .5) + sin(T * .33 + 1)) * .25 + .5, a = -2.473, h = 2.1434;
      float2 u = float2x2(cos(a), sin(a), -sin(a), cos(a)) * (pos - EYE) * (.99229 - b * .10571);
      float2x2 fold = float2x2(cos(h), sin(h), -.9712, cos(h)); float l = 0, k = 0;
      for (float i = 1; i <= 78; i++) {
        u.x -= sin(u.y * .49568 + t + i * .007) * .1142; u.y -= sin(u.x * 2.418 - t + i * .02) * .027536; u = fold * u * .95715;
        float2 q = u - float2(.38422 + b * .1, -.022352), s = q * float2(2.5237, .20888), e = float2((q.x + .12702) * 2.5237, s.y); float r = length(u);
        float g = .0022977 * (1 / (dot(s, s) + .0021389) + .68117 / (dot(e, e) + .0021389)) * (.25 + b * .4) * exp2(-r * .31006);
        l += g; k += g * (sin(i * .17998 + t * 1.2 + r * 1.8334) * .5 + .5);
      }
      return float2(l / (l + 2.6), k / max(l, .001));
    }
    fragment float4 thick(Whole in [[stage_in]], constant Air &air [[buffer(0)]]) {
      float2 p = float2(in.uv.x, 1 - in.uv.y), eye = float2(air.lamp.x / air.size.x, 1 - air.lamp.y / air.size.y);
      return float4(field(float2(-.50878, -.44907) - (p - eye) * air.size / max(air.size.x, air.size.y) * 1.5, air.time), 0, 1);
    }
    fragment float4 fog(Whole in [[stage_in]], constant Air &air [[buffer(0)]], texture2d<float> small [[texture(0)]]) {
      constexpr sampler s(filter::linear);
      float2 m = small.sample(s, in.uv).xy, p = in.uv * air.size; float sea = air.horizon / air.size.y;
      float3 c = mix(float3(.13, .34, .37), float3(.33, .36, .52), m.y) * m.x * m.x * 2;
      float down = in.uv.y < sea ? mix(.8, 1.0, in.uv.y / sea) : mix(1.0, .2, (in.uv.y - sea) / (1 - sea));
      float3 light = mix(float3(down), float3(1, .745, .314), air.warm * max(0.0, 1 - length(p - air.lamp) / air.reach));
      float2 middle = (air.quiet.xy + air.quiet.zw) / 2, room = max((air.quiet.zw - air.quiet.xy) * .8, 1.0);
      light *= 1 - .6 * (1 - smoothstep(.4, 1.0, length((p - middle) / room)));
      return float4(c * light * air.spread, 0);
    }
    // Fine grain, so soft light doesn't show steps.
    fragment float4 grain(Whole in [[stage_in]], constant Air &air [[buffer(0)]]) {
      float2 p = floor(in.at.xy / 2) + floor(air.time * 12) * float2(37, 17);
      float v = fract(sin(dot(fmod(p, 512.0), float2(127.1, 311.7))) * 43758.5453), a = abs(v - .5) * .074 * air.spread;
      return float4(float3(v > .5 ? a : 0), a);
    }
    """
}
