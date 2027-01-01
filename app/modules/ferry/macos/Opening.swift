import AppKit
import MetalKit

/// The first time you open Ferry on a Mac, your desktop goes dark, and the ferry sails across it until its light becomes the
/// window. This is the part outside the window: something clear laid over your screen, and taken away again.
/// It never looks at what's under it, so there's nothing to ask you for. A click or a key skips it, and so does going
/// to another app.
@MainActor final class Opening: NSObject, MTKViewDelegate {
  private static var now: Opening?
  private static var seen = false

  private let water: Water
  private let window: NSWindow
  private var night: NSWindow?
  private var watching: [any NSObjectProtocol] = []
  private var keys: Any?
  private var said = false, over = false

  /// No, if somebody can't see it or doesn't want it. Then the window opens the ordinary way.
  static func begin(_ water: Water) -> Bool {
    guard !seen, let window = water.window, !NSWorkspace.shared.isVoiceOverEnabled else { return false }
    seen = true
    Curtain.shared.leave()
    let opening = Opening(water, window)
    now = opening
    window.alphaValue = 0
    Task { await opening.start() }
    return true
  }
  private init(_ water: Water, _ window: NSWindow) { (self.water, self.window) = (water, window) }

  private func start() async {
    // The window isn't on a screen until it's been shown.
    for _ in 0..<60 where !window.isVisible { try? await Task.sleep(for: .milliseconds(16)) }
    guard window.isVisible, let screen = window.screen ?? .main, let chip = water.light?.chip else { return finish() }
    let sky = Night(frame: NSRect(origin: .zero, size: screen.frame.size), device: chip)
    (sky.colorPixelFormat, sky.sampleCount, sky.preferredFramesPerSecond, sky.delegate) = (.bgra8Unorm, 4, 60, self)
    sky.layer?.isOpaque = false
    sky.pressed = { [weak self] in self?.finish() }
    // A very big screen is drawn a little softer, so it never stutters.
    let scale = screen.backingScaleFactor, area = screen.frame.width * screen.frame.height * scale * scale, less = min(1, (9_000_000 / area).squareRoot())
    sky.autoResizeDrawable = false
    sky.drawableSize = CGSize(width: screen.frame.width * scale * less, height: screen.frame.height * scale * less)
    let night = NSWindow(contentRect: screen.frame, styleMask: .borderless, backing: .buffered, defer: false)
    (night.isOpaque, night.backgroundColor, night.hasShadow, night.isReleasedWhenClosed, night.animationBehavior) = (false, .clear, false, false, .none)
    // Over the Dock and the menu bar, which go dark too.
    night.level = NSWindow.Level(NSWindow.Level.statusBar.rawValue + 1)
    night.collectionBehavior = [.stationary, .ignoresCycle]
    night.setAccessibilityElement(false)
    night.contentView = sky
    night.setFrame(screen.frame, display: false)
    self.night = night
    water.voyage = Voyage(began: CACurrentMediaTime())
    night.orderFrontRegardless()

    keys = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
      guard let self, !self.said, event.modifierFlags.isDisjoint(with: [.command, .control]) else { return event }
      self.finish()
      return nil
    }
    let center = NotificationCenter.default
    for (name, from) in [(NSApplication.didResignActiveNotification, NSApp), (NSApplication.didChangeScreenParametersNotification, NSApp), (NSWindow.willCloseNotification, window), (NSWindow.willMiniaturizeNotification, window)] as [(Notification.Name, AnyObject)] {
      watching.append(center.addObserver(forName: name, object: from, queue: .main) { [weak self] _ in MainActor.assumeIsolated { self?.finish() } })
    }
    // Whatever goes wrong, your desktop always comes back.
    try? await Task.sleep(for: .seconds(16))
    finish()
  }

  /// Goes straight to the end from wherever it is.
  private func finish() {
    guard !over else { return }
    over = true
    keys.map(NSEvent.removeMonitor)
    watching.forEach(NotificationCenter.default.removeObserver)
    // Skipping goes to the end. Finishing by itself changes nothing, or the sea would jump.
    if !said, let t = water.voyage?.t { water.voyage?.began -= Double(max(0, Voyage.over - t)) }
    if !said, water.voyage == nil { water.catchLight() }
    window.alphaValue = 1
    say()
    guard let night else { return Self.now = nil }
    night.ignoresMouseEvents = true
    NSAnimationContext.runAnimationGroup { ($0.duration, $0.timingFunction) = (Move.cast.time, Move.cast.curve); night.animator().alphaValue = 0 } completionHandler: {
      MainActor.assumeIsolated {
        (night.contentView as? MTKView)?.isPaused = true
        night.close()
        Self.now = nil
      }
    }
  }
  private func say() {
    guard !said else { return }
    said = true
    night?.ignoresMouseEvents = true
    water.ready()
  }

  func mtkView(_ view: MTKView, drawableSizeWillChange size: CGSize) {}
  func draw(in view: MTKView) {
    // You had comics here already, so there's nobody to greet. The shelf takes a moment to say so, before anything goes dark.
    guard water.window != nil else { return finish() }
    guard let night, water.bounds.width > 0 else { return }
    let here = water.window?.convertToScreen(water.convert(water.bounds, to: nil)) ?? .zero, all = night.frame
    // Where the window's picture starts, counted from the top left of the screen.
    let off = SIMD2(Float(here.minX - all.minX), Float(all.maxY - here.maxY))
    water.voyage?.shore = -off.x
    water.voyage?.across = Float(all.width)
    guard let t = water.outside(in: view, size: SIMD2(Float(all.width), Float(all.height)), off: off, frame: window.frame.offsetBy(dx: -all.minX, dy: -all.minY)) else { return }
    if over { return }
    window.alphaValue = CGFloat(ease(7.3, 8.2, t))
    if t >= Voyage.words { say() }
    if t >= 12.5 { finish() }
  }
}
/// What catches your click.
private final class Night: MTKView {
  var pressed: () -> Void = {}
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
  override func mouseDown(with event: NSEvent) { pressed() }
}

extension Water {
  /// The same moment as in the window, out on your desktop: the dark, and only the water its lamp touches.
  func outside(in view: MTKView, size: SIMD2<Float>, off: SIMD2<Float>, frame: CGRect) -> Float? {
    tick()
    guard let v = voyage else { return nil }
    var p = place()
    var ours = self.ours(p), company = self.company(p), wake = self.wake(p)
    for i in company.indices { (company[i].at, company[i].body) = (company[i].at + off, 0.5) }
    for i in wake.indices { wake[i].at += off }
    ours.at += off
    (p.size, p.middle, p.horizon, p.floor, p.quiet) = (size, p.middle + off.x, p.horizon + off.y, p.floor + off.y, SIMD4(repeating: -9999))

    let kept = s
    defer { s = kept }
    let open = v.open, dusk = ease(0.9, 2.3, v.t), night = 1 - ease(0.35, 1, open)
    s.spread = blend(0.1, 0.42, ease(2.2, 7, v.t))
    var behind: [Mark] = [], front: [Mark] = []
    if v.t > 1.5, night > 0 {
      // A whole screen is seen from further back than a window, so its grains are bigger.
      water(ours, company, wake, p, big: max(1, min(1.4, size.x / 1200)), &behind)
      for i in behind.indices { behind[i].colour.w *= s.warm }
      s.spread = 1
      for boat in company + [ours] { mirror(boat, cover: -1, &behind) }
      shine(ours, &front)
      for boat in (company + [ours]).sorted(by: { $0.at.y < $1.at.y }) where boat.alpha > 0.01 { draw(boat, cover: -1, &front) }
      for i in behind.indices { behind[i].colour.w *= night }
      for i in front.indices { front[i].colour.w *= night }
    }
    // Its light swells until it finds the edges of the window.
    let swell = ease(6.9, 8.3, v.t) * (1 - ease(8.3, 9.7, v.t))
    if swell > 0 { behind.append(Mark(glow: ours.lamp, SIMD2(repeating: size.y * 0.85 * swell), 0.6 * swell, hard: 5)) }

    let dark = dusk * blend(0.93, 0.58, ease(8.9, 10.3, v.t)) * (1 - ease(10.6, 12.4, v.t))
    let box = SIMD4(Float(frame.minX), size.y - Float(frame.maxY), Float(frame.maxX), size.y - Float(frame.minY))
    let air = Air(
      size: size, lamp: ours.lamp, quiet: box, time: s.time, horizon: p.horizon, spread: 0.5 * dark, warm: s.warm, reach: simd_length(size) * 1.5 * pow(open, 1.5),
      spare: SIMD3(dark, size.y * 0.2 + ours.size * 1.9, 0.42 * s.warm * (1 - ease(0, 0.5, open))))
    light?.draw(in: view, air, behind: behind, front: front, covers: [], outside: true)
    return v.t
  }
}
