import ExactAppModules
import FerryDoor
import Foundation
import ImageIO
import UniformTypeIdentifiers
import os

import struct ExactModules.CallContext

extension Notification.Name {
  static let ferryImported = Notification.Name("page.lastferry.imported")
}

/// It couldn't be shown, which isn't the same as changing your mind.
struct Unasked: LocalizedError { var errorDescription: String? { "This device couldn’t show your files. Try again" } }

/// What the screens can ask the device for. `Device` is the part that's different on a phone and a Mac.
final class FerryModule: ExactModule {
  override class var views: [String: ExactNativeFactory] {
    [
      Book.tag: Book.factory { _, events in Book(events: events) }, Sea.tag: Sea.factory { _, events in Sea(events: events) },
      PilePlace.tag: PilePlace.factory { _, events in PilePlace(events: events) },
      CoverPlace.tag: CoverPlace.factory { _, events in CoverPlace(events: events) },
      Flow.tag: Flow.factory { _, events in Flow(events: events) }, Spine.tag: Spine.factory { _, events in Spine(events: events) },
      LongPage.tag: LongPage.factory { _, events in LongPage(events: events) },
      StripPlace.tag: StripPlace.factory { _, events in StripPlace(events: events) },
    ]
  }
  let device = Device()
  let discussions = LocalDiscussions()
  private let streamed = StreamPages()

  func open(context: CallContext, args: LocalFerry_OpenArgs) async throws -> String {
    try? await streamed.prepare()
    let called = device.called
    device.clear()
    guard let comics = Device.comics else { return Device.lost }
    return await Self.say {
      ferry_open(comics.path(percentEncoded: false), Device.home.path(percentEncoded: false), called)
    }
  }
  func ask(context: CallContext, args: LocalFerry_AskArgs) async throws -> String {
    await Self.say { ferry_ask(args.name, args.told) }
  }
  func streamPage(context: CallContext, args: LocalFerry_StreamPageArgs) async throws -> String {
    try await streamed.fetch(at: args.at, book: args.book, page: args.page) { told in
      guard let answer = ferry_ask("server-page", told) else { throw URLError(.badServerResponse) }
      defer { ferry_free(answer) }
      return String(cString: answer)
    }
  }
  /// The engine reads files while you wait, so it never does that on the thread that draws.
  private static func say(_ ask: @escaping @Sendable () -> UnsafeMutablePointer<CChar>?) async -> String {
    await Task.detached(priority: .userInitiated) {
      guard let answer = ask() else { return "null" }
      defer { ferry_free(answer) }
      return String(cString: answer)
    }.value
  }

  func copying(context: CallContext) -> AsyncStream<String> { device.imports.stream }

  func woke(context: CallContext) -> AsyncStream<Int64> {
    AsyncStream { out in
      let task = Task { @MainActor in
        var times: Int64 = 0
        let dropped = Task { @MainActor in
          for await _ in NotificationCenter.default.notifications(named: .ferryImported) {
            times += 1
            out.yield(times)
          }
        }
        defer { dropped.cancel() }
        for await _ in NotificationCenter.default.notifications(named: Device.woke) {
          times += 1
          out.yield(times)
        }
      }
      out.onTermination = { _ in task.cancel() }
    }
  }

  func bare(context: CallContext, args: LocalFerry_BareArgs) async throws -> Bool {
    device.bare(args.yes)
    return args.yes
  }
  func menuInset(context: CallContext, args: LocalFerry_MenuInsetArgs) async throws -> Int64 {
    #if os(macOS)
    return await device.menuInset()
    #else
    return 0
    #endif
  }

  func hung(context: CallContext, args: LocalFerry_HungArgs) async throws -> Bool { await device.hung() }
  func take(context: CallContext, args: LocalFerry_TakeArgs) async throws -> Bool { await Taken.take(args.cover) }
  func put(context: CallContext, args: LocalFerry_PutArgs) async throws -> Bool { await Taken.put(args.cover) }
  func add(context: CallContext, args: LocalFerry_AddArgs) async throws -> Int64 {
    try await device.add(["cbz", "zip", "pdf", "cb7", "cbr"].compactMap { UTType(filenameExtension: $0) })
  }
  /// The engine decides whether it's a theme. This only makes sure it's small enough to be one.
  func pick(context: CallContext, args: LocalFerry_PickArgs) async throws -> String {
    try await device.choose([.json, .plainText], many: false) { files in
      guard let file = files.first, let bytes = try? FileHandle(forReadingFrom: file).read(upToCount: 9000) else { return "" }
      // Anything that isn't written like one is still sent, so the engine can say why not.
      let words = String(decoding: bytes, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
      return words.hasPrefix("{") ? words : "{\(words)"
    }
  }
  /// The engine decides what kind of file it is, because a backup's name means nothing to the device.
  func which(context: CallContext, args: LocalFerry_WhichArgs) async throws -> String {
    try await device.choose([.data], many: false) { $0.first?.path(percentEncoded: false) ?? "" }
  }
  func draft(context: CallContext, args: LocalFerry_DraftArgs) async throws -> String {
    let file = FileManager.default.temporaryDirectory.appending(path: args.name)
    try? FileManager.default.removeItem(at: file)
    return file.path(percentEncoded: false)
  }
  func save(context: CallContext, args: LocalFerry_SaveArgs) async throws -> Bool {
    let file = URL(filePath: args.file)
    defer { try? FileManager.default.removeItem(at: file) }
    return try await device.save(file)
  }
  func saveFeedback(context: CallContext, args: LocalFerry_SaveFeedbackArgs) async throws -> Bool {
    #if os(macOS)
    return try await FeedbackFile.save(args.text, choose: device.saveDestination)
    #else
    return try await FeedbackFile.export(args.text, present: device.save)
    #endif
  }
  /// The page as it was published. It stays where it's put until the next one, because whoever gets it may take a while.
  func give(context: CallContext, args: LocalFerry_GiveArgs) async throws -> Bool {
    // Only cancelling the share sheet should be silent. A missing page should offer a retry.
    guard let url = URL(string: args.from) else { throw URLError(.badURL) }
    let data = try await URLSession.shared.data(from: url).0
    guard let kind = CGImageSourceCreateWithData(data as CFData, nil).flatMap(CGImageSourceGetType).flatMap({ UTType($0 as String)?.preferredFilenameExtension })
    else { throw URLError(.cannotDecodeContentData) }
    let folder = FileManager.default.temporaryDirectory.appending(path: "given")
    try? FileManager.default.removeItem(at: folder)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let name = String(args.called.map { "/:\\".contains($0) ? "-" : $0 }.prefix(120))
    let file = folder.appending(path: "\(name).\(kind)")
    try data.write(to: file)
    return try await device.give(file)
  }
  /// A folder that iCloud or anything else carries between your devices. A phone lets an app keep one you chose, so this needs
  /// no account with anybody.
  func folder(context: CallContext, args: LocalFerry_FolderArgs) async throws -> String {
    try await device.choose([.folder], many: false, copy: false) { folders in
      guard let folder = folders.first else { return "" }
      guard Device.reach(folder) else { return "/" }
      defer { folder.stopAccessingSecurityScopedResource() }
      guard let kept = try? folder.bookmarkData(), (try? kept.write(to: Self.kept, options: .atomic)) != nil else { return "/" }
      return folder.lastPathComponent
    }
  }
  /// Where that folder is now, with what's in it brought here first. Nothing, if there isn't one.
  func carried(context: CallContext, args: LocalFerry_CarriedArgs) async throws -> String {
    await Task.detached(priority: .utility) { Self.carry() }.value
  }
  /// Stops using the folder. What's in it stays, because your other devices may use it.
  func uncarry(context: CallContext, args: LocalFerry_UncarryArgs) async throws -> Bool {
    do { try FileManager.default.removeItem(at: Self.kept) }
    catch CocoaError.fileNoSuchFile { return true }
    catch { return false }
    return true
  }
  private nonisolated static let kept = Device.home.appending(path: "folder")
  private nonisolated static let using = OSAllocatedUnfairLock<URL?>(initialState: nil)
  private nonisolated static func carry() -> String {
    var old = false
    guard let raw = try? Data(contentsOf: kept), let folder = try? URL(resolvingBookmarkData: raw, bookmarkDataIsStale: &old) else { return "" }
    // Once for as long as the app runs, because every start needs a stop.
    let mine = using.withLock { now in
      if now == folder { return true }
      now?.stopAccessingSecurityScopedResource()
      now = Device.reach(folder) ? folder : nil
      return now != nil
    }
    guard mine else { return "" }
    if old, let fresh = try? folder.bookmarkData() { try? fresh.write(to: kept, options: .atomic) }
    for place in ["by", "f"] {
      let inside = try? FileManager.default.contentsOfDirectory(at: folder.appending(path: place), includingPropertiesForKeys: nil)
      for file in inside ?? [] { NSFileCoordinator().coordinate(readingItemAt: file, error: nil) { _ in } }
    }
    return folder.path(percentEncoded: false)
  }
}

final class Book: LocalFerry_BookPages {
  private let stage = Stage()
  override var view: ExactNativeView { stage }

  override init(events: ExactNativeEvents) {
    super.init(events: events)
    #if os(macOS)
      stage.opened = { Taken.open(on: $0) }
    #endif
    stage.turned = { [weak self] at, last in try? self?.emitTurned(Spot(at: Double(at), last: Double(last))) }
    stage.shortcut = { [weak self] key in try? self?.emitShortcut(key) }
    stage.beyond = { [weak self] way in try? self?.emitBeyond(Double(way)) }
    stage.middle = { [weak self] in try? self?.emitMiddle("") }
    stage.held = { [weak self] in try? self?.emitHeld(Double($0)) }
  }
  override func update(_ props: Props) {
    stage.show(
      Stage.Look(rows: props.rows, base: props.base, rtl: props.rtl, wide: props.wide, turn: props.turn, end: props.end, paper: props.paper, before: props.before, after: props.after, trim: props.trim),
      taps: props.taps, go: (Int(props.page), props.jump))
  }
  override func destroy() { stage.close() }
}

extension FlowStage {
  /// The screen around it says what's in the middle, and asks for more before you get to the end.
  func tell() {
    guard !reel.all.isEmpty else { return }
    let id = reel.all[reel.middle].id
    if id != told {
      told = id
      middle(id)
      #if os(macOS)
        noteFocusRingMaskChanged()
      #endif
    }
    if reel.middle + 20 >= reel.all.count, asked != reel.all.count {
      asked = reel.all.count
      near()
    }
  }
}

/// Covers side by side. `Ways` draws them, and the screen around them says the rest.
final class Flow: LocalFerry_CoverFlow {
  private let stage = FlowStage()
  /// So the book in the middle can be taken from here, like any other.
  private var slip = Slip()
  override var view: ExactNativeView { stage }
  override init(events: ExactNativeEvents) {
    super.init(events: events)
    stage.addSubview(slip)
    stage.middle = { [weak self] in try? self?.emitMiddle($0) }
    stage.open = { [weak self] in try? self?.emitChosen($0) }
    stage.near = { [weak self] in try? self?.emitNear("") }
    stage.reel.placed = { [weak self] in self?.lay() }
  }
  private var base = "", round: CGFloat = 0
  private func lay() {
    let reel = stage.reel
    let cover = reel.all.isEmpty ? "" : "\(base)/f/\(reel.all[reel.middle].cover)"
    // A book on its way back keeps to the place it found, so another cover is another place.
    if cover != slip.cover {
      slip.removeFromSuperview()
      slip = Slip()
      (slip.cover, slip.round) = (cover, round)
      stage.addSubview(slip)
    }
    slip.frame = reel.all.isEmpty ? .zero : reel.frame(reel.middle)
  }
  override func update(_ props: Props) {
    base = props.base
    round = CGFloat(Double(props.corner.dropLast(2)) ?? 0)
    slip.round = round
    stage.show(
      props.all.map { FlowCover(id: $0.id, says: $0.says, cover: $0.cover, layers: $0.layers, part: $0.part, sending: $0.sending) },
      FlowLook(base: props.base, bg: props.bg, rule: props.rule, ink: props.ink, sub: props.sub, night: props.night, lamp: props.lamp, lit: props.lit, corner: props.corner),
      go: props.go, jump: props.jump, now: props.now)
  }
  override func destroy() { stage.close() }
}

/// The back of a book.
final class Spine: LocalFerry_BookSpine {
  private let stage = SpineStage()
  override var view: ExactNativeView { stage }
  override func update(_ props: Props) {
    stage.painter.show(
      SpineLook(
        title: props.called, more: props.more, cover: props.cover, part: props.here, top: props.clear, ink: props.ink, sub: props.sub, rule: props.rule, pale: props.pale, night: props.night,
        font: props.family, corner: props.corner))
  }
  override func destroy() { stage.painter.close() }
}
