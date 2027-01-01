import FerryDoor
import Foundation
import Network

/// Tells the engine whether the network costs something: a phone's own, a hotspot, or one you set to use less. What comes by
/// itself waits then.
enum Cost {
  /// A static is made once, by whoever asks first.
  private static let watch: NWPathMonitor = {
    let monitor = NWPathMonitor()
    monitor.pathUpdateHandler = { path in tell(path.isExpensive || path.isConstrained) }
    monitor.start(queue: DispatchQueue(label: "page.lastferry.cost", qos: .utility))
    return monitor
  }()
  static func start() { _ = watch }
  private static func tell(_ metered: Bool) {
    if let said = ferry_ask("network", #"{"metered":\#(metered)}"#) { ferry_free(said) }
  }
}
