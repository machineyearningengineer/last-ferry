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
      CoverColours.tag: CoverColours.factory { _, events in CoverColours(events: events) }, CoverArt.tag: CoverArt.factory { _, events in CoverArt(events: events) },
      Flow.tag: Flow.factory { _, events in Flow(events: events) }, Spine.tag: Spine.factory { _, events in Spine(events: events) },
      PageDesk.tag: PageDesk.factory { _, events in PageDesk(events: events) }, PageMarks.tag: PageMarks.factory { _, events in PageMarks(events: events) },
      LongPage.tag: LongPage.factory { _, events in LongPage(events: events) },
      StripPlace.tag: StripPlace.factory { _, events in StripPlace(events: events) }, SideLine.tag: SideLine.factory { _, events in SideLine(events: events) },
      ClipHold.tag: ClipHold.factory { _, events in ClipHold(events: events) },
      FoldMark.tag: FoldMark.factory { _, events in FoldMark(events: events) }, FoldBar.tag: FoldBar.factory { _, events in FoldBar(events: events) },
      HoppingBoat.tag: HoppingBoat.factory { _, events in HoppingBoat(events: events) },
      FerryCrossing.tag: FerryCrossing.factory { _, events in FerryCrossing(events: events) }, PageEdge.tag: PageEdge.factory { _, events in PageEdge(events: events) },
      StopWater.tag: StopWater.factory { _, events in StopWater(events: events) },
      SheetGlide.tag: SheetGlide.factory { _, events in SheetGlide(events: events) }, FocusRing.tag: FocusRing.factory { _, events in FocusRing(events: events) },
      PageHelm.tag: PageHelm.factory { _, events in PageHelm(events: events) }, StripRoute.tag: StripRoute.factory { _, events in StripRoute(events: events) },
    ]
  }
  let device = Device()
  let discussions = LocalDiscussions()

  func open(context: CallContext, args: LocalFerry_OpenArgs) async throws -> String {
    let answer: Result<String, Error>
    do { answer = .success(try await open()) } catch { answer = .failure(error) }
    await Opened.shared.finish()
    return try answer.get()
  }
  private func open() async throws -> String {
    try? await StreamPages.shared.prepare()
    let called = device.called
    device.clear()
    guard let comics = Device.comics else { return Device.lost }
    let home = Device.home
    return try await Self.patiently("open") {
      await Self.say { ferry_open(comics.path(percentEncoded: false), home.path(percentEncoded: false), called) }
    }
  }
  func ask(context: CallContext, args: LocalFerry_AskArgs) async throws -> String {
    await Opened.shared.wait()
    let (name, told) = (args.name, args.told)
    return try await Self.patiently(name) {
      switch name {
      case "online-reader": try await OnlinePlaces.shared.answer(told)
      case "online-shapes": try Shapes.shared.answer(told)
      case "stats": try await Reading.shared.ask(told)
      case "online-shape": try await StreamPages.shared.shape(told)
      default: await Self.say { ferry_ask(name, told) }
      }
    }
  }
  private static func patiently(_ name: String, _ work: @escaping @Sendable () async throws -> String) async throws -> String {
    try await Patience.wait(name, limit: Patience.limit(name), late: { NotificationCenter.default.post(name: .ferryImported, object: nil) }, work)
  }
  func reach(context: CallContext, args: LocalFerry_ReachArgs) async throws -> Bool {
    // There's nothing at this address, and being told so is enough. Twice, because a busy computer can miss one.
    guard let url = URL(string: "\(args.at)/f/x") else { return false }
    for go in 0..<2 {
      if case .lost = await Asked.once(url, within: 4) { if go == 0 { try await Task.sleep(for: .milliseconds(500)) } } else { return true }
    }
    return false
  }
  /// The engine reads files and waits for servers, so it never does that on the thread that draws, or on Swift's few shared ones.
  static func say(_ ask: @escaping @Sendable () -> UnsafeMutablePointer<CChar>?) async -> String {
    await Waiting.run {
      guard let answer = ask() else { return "null" }
      defer { ferry_free(answer) }
      return String(cString: answer)
    }
  }

  func meter(context: CallContext, args: LocalFerry_MeterArgs) async throws -> Bool {
    await Reading.shared.hear(args.what, args.release)
    return true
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
  func lingers(context: CallContext, args: LocalFerry_LingersArgs) async throws -> Bool { device.lingers(reading: args.reading) }

  func pointed(context: CallContext, args: LocalFerry_PointedArgs) async throws -> String { await device.pointed() }
  func steer(context: CallContext, args: LocalFerry_SteerArgs) async throws -> Bool { await device.steer(args.way) }
  func letters(context: CallContext, args: LocalFerry_LettersArgs) async throws -> String { await device.letters() }
  func take(context: CallContext, args: LocalFerry_TakeArgs) async throws -> Bool { await Taken.take(args.cover) }
  func put(context: CallContext, args: LocalFerry_PutArgs) async throws -> Bool {
    // It closes in the shelf's own window, so it can go back to its place there. A window that never says it's there isn't waited for.
    let device = device
    _ = await Waiting.within(.milliseconds(600)) { await device.hug(0) }
    return await Taken.put(args.cover)
  }
  func hug(context: CallContext, args: LocalFerry_HugArgs) async throws -> Bool { await device.hug(args.shape) }
  func unveil(context: CallContext, args: LocalFerry_UnveilArgs) async throws -> Bool {
    await device.unveil(reading: args.reading)
    return true
  }
  func renewed(context: CallContext) -> AsyncStream<Bool> { device.renewed() }
  func renew(context: CallContext, args: LocalFerry_RenewArgs) async throws -> Bool { await device.renew() }
  func fill(context: CallContext, args: LocalFerry_FillArgs) async throws -> Bool {
    device.fill()
    return true
  }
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
      return Self.kept.keep(folder) ? folder.lastPathComponent : "/"
    }
  }
  /// Where that folder is now, with what's in it brought here first. Nothing, if there isn't one.
  func carried(context: CallContext, args: LocalFerry_CarriedArgs) async throws -> String {
    await Task.detached(priority: .utility) { Self.carry() }.value
  }
  /// Stops using the folder. What's in it stays, because your other devices may use it.
  func uncarry(context: CallContext, args: LocalFerry_UncarryArgs) async throws -> Bool { Self.kept.forget() }
  /// Where what you kept is written, for reading without Ferry. What's there stays when it stops.
  func notebookPlace(context: CallContext, args: LocalFerry_NotebookPlaceArgs) async throws -> String {
    try await place(args.how, in: Self.notes)
  }
  /// Where your own comics are published to.
  func publishPlace(context: CallContext, args: LocalFerry_PublishPlaceArgs) async throws -> String {
    try await place(args.how, in: Self.published)
  }
  private func place(_ how: String, in kept: KeptFolder) async throws -> String {
    if how == "choose" {
      let chosen = try await device.choose([.folder], many: false, copy: false) { $0.first.map { kept.keep($0) } }
      guard let chosen else { return "" }
      guard chosen else { return "/" }
    } else if how == "back" {
      guard kept.back() else { return "/" }
    } else if how == "stop" {
      return kept.forget() ? "" : "/"
    }
    return await Task.detached(priority: .utility) {
      guard kept.chosen else { return "" }
      if let folder = kept.open() { return folder.path(percentEncoded: false) }
      // One that can't be opened isn't worth losing the one before it.
      if how == "choose" { _ = kept.back() }
      return "/"
    }.value
  }
  private nonisolated static let kept = KeptFolder(Device.home.appending(path: "folder"))
  // Beside the engine's own folder. In there, a Mac's engine takes a file it doesn't know for a second library.
  private nonisolated static let notes = KeptFolder(Device.home.deletingLastPathComponent().appending(path: "ferry-notebook"))
  private nonisolated static let published = KeptFolder(Device.home.deletingLastPathComponent().appending(path: "ferry-published"))
  private nonisolated static func carry() -> String {
    guard let folder = kept.open() else { return "" }
    for place in ["by", "f"] {
      let inside = try? FileManager.default.contentsOfDirectory(at: folder.appending(path: place), includingPropertiesForKeys: nil)
      for file in inside ?? [] { NSFileCoordinator().coordinate(readingItemAt: file, error: nil) { _ in } }
    }
    return folder.path(percentEncoded: false)
  }
}

final class Book: LocalFerry_BookPages {
  private let stage = Stage()
  private var asked: Double?
  override var view: ExactNativeView { stage }

  override init(events: ExactNativeEvents) {
    super.init(events: events)
    #if os(macOS)
      stage.opened = { Taken.open(on: $0) }
      stage.pairing.ask = { told in
        guard let answer = ferry_ask("pairs", told) else { return nil }
        defer { ferry_free(answer) }
        return String(cString: answer)
      }
    #endif
    stage.pages.finds = Panels.find
    stage.turned = { [weak self] at, last in try? self?.emitTurned(Spot(at: Double(at), last: Double(last))) }
    stage.shortcut = { [weak self] key in try? self?.emitShortcut(key) }
    stage.beyond = { [weak self] way in try? self?.emitBeyond(Double(way)) }
    stage.middle = { [weak self] in try? self?.emitMiddle($0) }
    stage.fronted = { [weak self] in try? self?.emitFront("") }
    stage.held = { [weak self] in try? self?.emitHeld(Double($0)) }
    stage.neared = { [weak self] in try? self?.emitNeared(Nearness(percent: Double($0), aloud: $1)) }
  }
  override func update(_ props: Props) {
    stage.pages.mark(props.marks)
    stage.show(
      Stage.Look(rows: props.rows, base: props.base, rtl: props.rtl, wide: props.wide, turn: props.turn, end: props.end, paper: props.paper, before: props.before, after: props.after, trim: props.trim, shift: props.shift),
      keys: props.keys, taps: props.taps, go: (Int(props.page), props.jump))
    if let asked, asked != props.near_asks { _ = stage.does(props.near_ask) }
    asked = props.near_asks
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
        Steer.shared.draw()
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
  private let tint = TintWatch()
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
    tint.again = { [weak self] in self?.update(props) }
    base = props.base
    round = CGFloat(Double(props.corner.dropLast(2)) ?? 0)
    slip.round = round
    stage.show(
      props.all.map { FlowCover(id: $0.id, says: $0.says, cover: $0.cover, layers: $0.layers, part: $0.part, sending: $0.sending) },
      FlowLook(base: props.base, bg: props.bg, rule: props.rule, ink: props.ink, sub: props.sub, night: props.night, lamp: props.lamp, lit: props.lit, corner: props.corner, tint: CoverTint.now),
      go: props.go, jump: props.jump, now: props.now)
  }
  override func destroy() {
    tint.stop()
    stage.close()
  }
}

/// The back of a book.
final class Spine: LocalFerry_BookSpine {
  private let stage = SpineStage(), tint = TintWatch()
  override var view: ExactNativeView { stage }
  override func update(_ props: Props) {
    tint.again = { [weak self] in self?.update(props) }
    stage.painter.show(
      SpineLook(
        title: props.called, more: props.more, cover: props.cover, part: props.here, top: props.clear, ink: props.ink, sub: props.sub, rule: props.rule, pale: props.pale, night: props.night,
        font: props.family, corner: props.corner, tint: CoverTint.now))
  }
  override func destroy() {
    tint.stop()
    stage.painter.close()
  }
}

/// A screen can ask for something before the library has opened, such as the chapter you were in when you quit. It waits
/// here for the first open, however that ends, and not on a thread. After ten seconds it's let through to hear why not.
actor Opened {
  static let shared = Opened()
  private var over = false, line = [CheckedContinuation<Void, Never>]()
  func finish() {
    over = true
    for one in line { one.resume() }
    line = []
  }
  func wait() async {
    if over { return }
    if line.isEmpty {
      Task {
        try? await Task.sleep(for: .seconds(10))
        finish()
      }
    }
    await withCheckedContinuation { line.append($0) }
  }
}
