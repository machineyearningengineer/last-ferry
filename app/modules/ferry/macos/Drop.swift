import AppKit

/// A marker embedded in each stack and opened pile header. It accepts no clicks.
@MainActor final class PileSpot: NSView {
  private static let spots = NSHashTable<PileSpot>.weakObjects()
  var pile = ""
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    setAccessibilityElement(false)
    if window != nil { Self.spots.add(self) }
  }
  static func at(_ point: NSPoint, in window: NSWindow) -> PileSpot? {
    let hits = spots.allObjects.filter {
      $0.window === window && !$0.pile.isEmpty && !$0.isHiddenOrHasHiddenAncestor &&
      $0.bounds.intersection($0.visibleRect).contains($0.convert(point, from: nil))
    }
    // While two stacks slide past one another there may be no single destination.
    return hits.count == 1 ? hits.first : nil
  }
}

/// Accept Finder file URLs. Internal cover drags keep their existing destinations.
@MainActor final class ComicDrop: NSView {
  var receive: (([URL], String?) -> Bool)?
  static func install(in window: NSWindow, receive: @escaping ([URL], String?) -> Bool) {
    guard let content = window.contentView, !(window is NSPanel),
          !content.subviews.contains(where: { $0 is ComicDrop }) else { return }
    let target = ComicDrop(frame: content.bounds)
    target.autoresizingMask = [.width, .height]
    target.receive = receive
    target.registerForDraggedTypes([.fileURL])
    target.setAccessibilityElement(false)
    content.addSubview(target)
  }
  override func hitTest(_ point: NSPoint) -> NSView? { nil }
  private func files(_ sender: NSDraggingInfo) -> [URL] {
    guard sender.draggingSource == nil, sender.draggingSourceOperationMask.contains(.copy),
          window?.attachedSheet == nil,
          let urls = sender.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL],
          urls.count <= 500, urls.allSatisfy(Self.accepts) else { return [] }
    return urls
  }
  nonisolated static func accepts(_ url: URL) -> Bool {
    url.isFileURL && (url.hasDirectoryPath || ["cbz","zip","pdf","cbr","cb7"].contains(url.pathExtension.lowercased()))
  }
  private let outline = CALayer()
  private var aimed: String?
  override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
    guard !files(sender).isEmpty else { return [] }
    wantsLayer = true
    outline.borderColor = NSColor.controlAccentColor.cgColor
    outline.borderWidth = 3
    layer?.addSublayer(outline)
    return draggingUpdated(sender)
  }
  override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation {
    guard let window, outline.superlayer != nil else { return [] }
    let spot = PileSpot.at(sender.draggingLocation, in: window)
    aimed = spot?.pile
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    outline.frame = spot.map { convert($0.bounds.intersection($0.visibleRect), from: $0) } ?? bounds
    CATransaction.commit()
    return .copy
  }
  override func draggingExited(_ sender: NSDraggingInfo?) { outline.removeFromSuperlayer() }
  override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
    outline.removeFromSuperlayer()
    let urls = files(sender)
    guard !urls.isEmpty, let receive, let window, aimed == PileSpot.at(sender.draggingLocation, in: window)?.pile else { return false }
    return receive(urls, aimed)
  }
}
