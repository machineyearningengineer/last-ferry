import Foundation

/// Places in chapters read from a server, in a real file and across restarts.
@main struct CheckPlaces {
  private struct State: Decodable, Equatable { let page: Int, marks: [Int], way: String, looks: String }
  private static func open(_ places: OnlinePlaces, _ at: String, _ book: String, series: String = "Tide", count: Int = 12) async throws -> State {
    let told = #"{"id":"online/\#(at)/\#(book)","count":\#(count),"series":"\#(series)"}"#
    return try JSONDecoder().decode(State.self, from: Data(try await places.answer(told).utf8))
  }
  @discardableResult private static func tell(_ places: OnlinePlaces, _ at: String, _ book: String, _ what: String) async throws -> String {
    try await places.answer(#"{"id":"online/\#(at)/\#(book)",\#(what)}"#)
  }

  static func main() async throws {
    let files = FileManager.default
    let home = URL(filePath: CommandLine.arguments[1]).appending(path: UUID().uuidString)
    try files.createDirectory(at: home, withIntermediateDirectories: true)
    let file = home.appending(path: "online.json")
    let fresh = { OnlinePlaces { file } }

    var places = fresh()
    var now = try await open(places, "s1.series", "b1")
    precondition(now == State(page: 1, marks: [], way: "auto", looks: ""))
    try await tell(places, "s1.series", "b1", #""page":7"#)
    let marks = try await tell(places, "s1.series", "b1", #""page":3,"off":false"#)
    precondition(marks == "[3]")
    try await tell(places, "s1.series", "b1", #""way":"rtl""#)
    places = fresh()
    // The same book in a list of what's new, or on another page of the series, is the same book.
    now = try await open(places, "s1.latest", "b1")
    precondition(now == State(page: 7, marks: [3], way: "rtl", looks: ""))
    let next = try await open(places, "s1.series-page-2", "b2"), elsewhere = try await open(places, "s2.series", "b1")
    precondition(next.way == "rtl" && next.page == 1, "A direction is for the series")
    precondition(elsewhere == State(page: 1, marks: [], way: "auto", looks: ""), "Another server is another place")
    try await tell(places, "s1.series", "b2", #""way":"auto""#)
    now = try await open(places, "s1.series", "b1")
    precondition(now.way == "auto")
    // A list that isn't a series says nothing about how its comics read.
    _ = try await open(places, "s1.latest", "c1", series: "")
    try await tell(places, "s1.latest", "c1", #""way":"rtl""#)
    let other = try await open(places, "s1.latest", "c2", series: "")
    precondition(other.way == "auto")
    print("Places, bookmarks and directions survive a restart, however you got to the chapter.")

    try await tell(places, "s1.series", "b1", #""looks":"ltr""#)
    var third = try await open(places, "s1.series", "b3")
    precondition(third.looks == "")
    try await tell(places, "s1.series", "b2", #""looks":"down""#)
    third = try await open(places, "s1.series", "b3")
    now = try await open(places, "s1.series", "b1")
    precondition(third.looks == "down" && now.looks == "ltr")
    try await tell(places, "s1.series", "b1", #""page":12"#)
    now = try await open(places, "s1.series", "b1")
    precondition(now.page == 1 && now.marks == [3], "A finished chapter starts again")
    for bad in [#""page":0"#, #""way":"sideways""#] {
      do { try await tell(places, "s1.series", "b1", bad); fatalError("Accepted \(bad)") } catch URLError.badURL {}
    }
    let mode = try files.attributesOfItem(atPath: file.path)[.posixPermissions] as? Int
    precondition(mode == 0o600)
    print("A strip is known by one chapter, and only you can read the file.")

    // Never write over what can't be read.
    let newer = Data(#"{"version":2,"chapters":"elsewhere"}"#.utf8)
    try newer.write(to: file)
    now = try await open(fresh(), "s1.series", "b1")
    precondition(now.page == 1)
    let aside = try files.contentsOfDirectory(at: home, includingPropertiesForKeys: nil).filter { $0.lastPathComponent != "online.json" }
    let kept = try aside.map { try Data(contentsOf: $0) }
    precondition(kept == [newer])
    try files.setAttributes([.posixPermissions: 0], ofItemAtPath: file.path)
    do { _ = try await open(fresh(), "s1.series", "b1"); fatalError("Started again over a file it couldn't read") } catch is CocoaError {}
    let lost = OnlinePlaces { throw CocoaError(.fileNoSuchFile) }
    do { _ = try await open(lost, "s1.series", "b1"); fatalError("Said it was saved") } catch is CocoaError {}
    print("A damaged, newer or unreadable file is left alone, and a failed save is said.")
  }
}
