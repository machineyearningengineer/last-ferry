import AppKit
import ExactAppModules

/// Turns pages on a Mac: a click at the side, the arrow keys, space, or two fingers on the trackpad.
/// Paper that curls is made by a phone, so here it slides.
final class Book: LocalFerry_BookPages {
  private let stage = Stage()
  override var view: ExactNativeView { stage }

  override init(events: ExactNativeEvents) {
    super.init(events: events)
    stage.opened = { Taken.open(on: $0) }
    stage.turned = { [weak self] at, last in try? self?.emitTurned(Spot(at: Double(at), last: Double(last))) }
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
