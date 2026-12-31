import ExactAppModules
#if os(iOS)
import UIKit
#endif

/// Takes a sheet from one stage's height to the next. Exact works out the new height and sets it in one frame, so this asks
/// for the same height again with the sheet's own movement round it. A Mac's sheet still changes at once.
final class SheetGlide: LocalFerry_SheetGlide {
  #if os(iOS)
  private let spot = SheetSpot()
  override func update(_ props: Props) { spot.go(to: props.stage, calm: props.calm) }
  #else
  private let spot = ExactNativeView()
  override func update(_ props: Props) {}
  #endif
  override var view: ExactNativeView { spot }
}

#if os(iOS)
final class SheetSpot: ExactNativeView {
  private var stage: String?

  override func point(inside point: CGPoint, with event: UIEvent?) -> Bool { false }

  func go(to next: String, calm: Bool) {
    defer { stage = next }
    guard let stage, stage != next, !calm else { return }
    // After Exact has the new height, and before the screen is drawn with it.
    let last = CFRunLoopObserverCreateWithHandler(nil, CFRunLoopActivity.beforeWaiting.rawValue, false, 1_900_000) { [weak self] _, _ in
      MainActor.assumeIsolated {
        guard let sheet = self?.sheet else { return }
        sheet.animateChanges { sheet.invalidateDetents() }
      }
    }
    CFRunLoopAddObserver(CFRunLoopGetMain(), last, .commonModes)
  }

  private var sheet: UISheetPresentationController? {
    var next: UIResponder? = self
    while let here = next {
      if let page = here as? UIViewController { return page.navigationController?.sheetPresentationController ?? page.sheetPresentationController }
      next = here.next
    }
    return nil
  }
}
#endif
