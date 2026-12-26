import AppKit

@main struct CheckKeys {
  static func main() {
    precondition(SearchKey.accepts("/", [], editing: false))
    precondition(SearchKey.accepts("/", [.shift], editing: false))
    precondition(!SearchKey.accepts("/", [], editing: true))
    precondition(!SearchKey.accepts("?", [.shift], editing: false))
    precondition(!SearchKey.accepts(nil, [], editing: false))
    for flag: NSEvent.ModifierFlags in [.command, .control, .option, .function] {
      precondition(!SearchKey.accepts("/", flag, editing: false))
    }
    precondition(ComicDrop.accepts(URL(fileURLWithPath: "/book.CB7")))
    precondition(ComicDrop.accepts(URL(fileURLWithPath: "/comic", isDirectory: true)))
    precondition(!ComicDrop.accepts(URL(fileURLWithPath: "/notes.txt")))
    precondition(!ComicDrop.accepts(URL(string: "https://example.org/book.pdf")!))
    print("Search shortcuts and Finder file types passed")
  }
}
