import UIKit
import ExactAppModules
import UniformTypeIdentifiers

/// Comics live in the app's own Documents folder. The key and the index are kept where nobody tidies them away.
@MainActor final class Device {
  let imports = AsyncStream<String>.makeStream(bufferingPolicy: .bufferingNewest(1))
  var progress: @Sendable (String) -> Void { { [out = imports.continuation] text in out.yield(text) } }
  nonisolated static let comics: URL? = URL.documentsDirectory
  nonisolated static let home = URL.applicationSupportDirectory.appending(path: "ferry")
  /// What's said when there's no folder. A phone always has one.
  nonisolated static let lost = "null"
  static let woke = UIApplication.willEnterForegroundNotification
  /// Somebody can see a page of ours. A phone that locks itself and one you put away look the same, so it's taken to have gone dark.
  static let dark = true
  static var shown: Bool { UIApplication.shared.applicationState == .active }
  /// When that may have changed.
  static var changes: [(NotificationCenter, Notification.Name)] {
    [UIApplication.didBecomeActiveNotification, UIApplication.willResignActiveNotification, UIApplication.didEnterBackgroundNotification].map { (NotificationCenter.default, $0) }
  }
  static let leaving = UIApplication.willTerminateNotification
  var called: String { UIDevice.current.name }
  /// What's on its way goes on for a moment after you leave.
  func leaving(_ ask: @escaping @Sendable (String, String) async -> String) { Leaving.start(ask) }
  /// A phone has no window to tidy.
  func clear() {}
  func bare(_ yes: Bool) {}
  @discardableResult func hug(_ shape: Double) async -> Bool { false }
  /// A phone opens its own apps.
  func unveil(reading: Bool) async {}
  /// The App Store restarts an app by itself.
  func renewed() -> AsyncStream<Bool> { AsyncStream { $0.finish() } }
  func renew() -> Bool { false }
  func fill() {}
  func lingers(reading: Bool) -> Bool { UIAccessibility.isVoiceOverRunning || UIAccessibility.isSwitchControlRunning }
  /// A phone moves its own focus. Only the pages are turned from here.
  func steer(_ way: String) -> Bool { Stage.front?.does(way) ?? false }
  /// A phone's keys are matched by what they type.
  func letters() -> String { "" }
  func pointed() -> String { "" }
  private var picker: Picker?

  /// Every start needs a stop.
  nonisolated static func reach(_ folder: URL) -> Bool { folder.startAccessingSecurityScopedResource() }
  func add(_ kinds: [UTType]) async throws -> Int64 {
    let files = try await choose(kinds, many: true) { $0 }
    return try await addComics(files, into: .documentsDirectory, copies: true, progress: progress, other: keep)
  }
  /// The device's own file chooser. Changing your mind is the same as choosing nothing.
  ///
  /// It opens above whatever's in front. Exact's own `present` only opens above the main screen, so it's refused from a
  /// sheet, and that's where the theme button is.
  ///
  /// The device can refuse without saying so, and it can also take seconds to open the first one. They look the same, so
  /// nothing here gives up by itself. One that never opened ends when somebody asks again.
  func choose<T: Sendable>(_ kinds: [UTType], many: Bool, copy: Bool = true, _ use: @escaping ([URL]) -> T) async throws -> T {
    let chooser = UIDocumentPickerViewController(forOpeningContentTypes: kinds, asCopy: copy)
    chooser.allowsMultipleSelection = many
    guard let chosen = await show(chooser) else { throw Unasked() }
    return use(chosen)
  }
  /// Puts a copy where somebody chooses, and says whether they did.
  func save(_ file: URL) async throws -> Bool {
    guard let to = await show(UIDocumentPickerViewController(forExporting: [file], asCopy: true)) else { throw Unasked() }
    return !to.isEmpty
  }
  /// The device's own way to share: it saves, copies, prints and sends.
  func give(_ file: URL) async throws -> Bool {
    guard let front = await inFront() else { throw Unasked() }
    let sheet = UIActivityViewController(activityItems: [file], applicationActivities: nil)
    // On an open screen it hangs from a point, so it hangs from the middle.
    let hang = sheet.popoverPresentationController
    hang?.sourceView = front.view
    hang?.permittedArrowDirections = []
    hang?.sourceRect = CGRect(x: front.view.bounds.midX, y: front.view.bounds.midY, width: 0, height: 0)
    return try await withCheckedThrowingContinuation { answer in
      sheet.completionWithItemsHandler = { [weak sheet] _, went, _, error in
        // It may say so again when it closes.
        sheet?.completionWithItemsHandler = nil
        if let error { answer.resume(throwing: error) }
        else { answer.resume(returning: went) }
      }
      front.present(sheet, animated: true)
    }
  }
  /// Nothing, if there's nowhere to show it.
  private func show(_ chooser: UIDocumentPickerViewController) async -> [URL]? {
    if let last = picker {
      guard last.lost else { return nil }
      last.say([])
      picker = nil
    }
    guard let front = await inFront(), picker == nil else { return nil }
    var mine: Picker?
    let chosen = await withCheckedContinuation { answer in
      let picker = Picker(chooser) { answer.resume(returning: $0) }
      (mine, self.picker) = (picker, picker)
      chooser.delegate = picker
      front.present(chooser, animated: true)
    }
    if picker === mine { picker = nil }
    return chosen
  }
  /// The screen, or the sheet on top of it. A menu that was just pressed is still closing and takes whatever's opened
  /// above it along, so this waits for it to go.
  private func inFront() async -> UIViewController? {
    for _ in 0..<40 {
      let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first { $0.activationState == .foregroundActive }
      guard var front = scene?.keyWindow?.rootViewController else { return nil }
      while let sheet = front.presentedViewController, sheet.presentationController is UISheetPresentationController, !sheet.isBeingDismissed { front = sheet }
      if front.presentedViewController == nil { return front }
      try? await Task.sleep(for: .milliseconds(50))
    }
    return nil
  }
}

private final class Picker: NSObject, UIDocumentPickerDelegate {
  private var done: (([URL]) -> Void)?
  private weak var chooser: UIViewController?
  private let asked = ContinuousClock.now
  init(_ chooser: UIViewController, done: @escaping ([URL]) -> Void) { (self.chooser, self.done) = (chooser, done) }
  /// It isn't on the screen, and has had long enough to get there.
  var lost: Bool { chooser?.presentingViewController == nil && asked.duration(to: .now) > .seconds(8) }
  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { say(urls) }
  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) { say([]) }
  /// Once, whatever the device calls and however often.
  func say(_ urls: [URL]) {
    done?(urls)
    done = nil
  }
}
/// Moves what was chosen in with the rest. A name that's taken gets a number, so nothing is ever replaced.
private nonisolated func keep(_ file: URL, in folder: URL) -> Bool {
  let (name, kind) = (file.deletingPathExtension().lastPathComponent, file.pathExtension)
  let names = ["\(name).\(kind)"] + (2...99).map { "\(name) \($0).\(kind)" }
  return names.contains { (try? FileManager.default.moveItem(at: file, to: folder.appending(path: $0))) != nil }
}

/// A phone draws its own.
final class FocusRing: LocalFerry_FocusRing {
  private let spot = ExactNativeView()
  override var view: ExactNativeView { spot }
  override func update(_ props: Props) {}
}
