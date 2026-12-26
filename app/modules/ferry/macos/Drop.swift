import AppKit

/// Accept Finder file URLs. Internal cover drags keep their existing destinations.
@MainActor final class ComicDrop: NSView {
  var receive: (([URL]) -> Bool)?
  static func install(in window: NSWindow, receive: @escaping ([URL]) -> Bool) {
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
  override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation {
    let ok = !files(sender).isEmpty
    if ok {
      wantsLayer = true
      layer?.borderColor = NSColor.controlAccentColor.cgColor
      layer?.borderWidth = 3
    }
    return ok ? .copy : []
  }
  override func draggingExited(_ sender: NSDraggingInfo?) { layer?.borderWidth = 0 }
  override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
    layer?.borderWidth = 0
    let urls = files(sender)
    guard !urls.isEmpty, let receive else { return false }
    return receive(urls)
  }
}
