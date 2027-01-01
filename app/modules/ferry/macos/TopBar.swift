import AppKit

/// Every screen draws its own bar and its own Back. The toolkit still gives the window a system one, in glass, whenever a page
/// is opened on top of another, even if that page asks for no bar. It's hidden as it arrives, before it's ever drawn. Taking it
/// away instead would only have it put back at the next change.
@MainActor enum TopBar {
  static func hide(in window: NSWindow, then: @escaping @MainActor (NSWindow) -> Void) -> NSKeyValueObservation {
    window.observe(\.toolbar, options: .initial) { window, _ in
      MainActor.assumeIsolated {
        guard let bar = window.toolbar else { return }
        bar.isVisible = false
        then(window)
        // The window is laid out once more after this.
        Task { @MainActor [weak window] in if let window { then(window) } }
      }
    }
  }
}
