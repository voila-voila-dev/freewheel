import Foundation

/// The files that the studio's, the server's and the page's tests read too (`packages/domain/fixtures`).
enum Fixture {
    static func read(_ name: String) throws -> Data {
        let here = URL(filePath: #filePath)
        let root = (0..<6).reduce(here) { folder, _ in folder.deletingLastPathComponent() }
        return try Data(contentsOf: root.appending(path: "packages/domain/fixtures/\(name)"))
    }

    static func update(show: String = "show-match.json", news: String? = nil, server: String = "null") throws -> Data {
        let show = String(decoding: try read(show), as: UTF8.self)
        let news = try news ?? String(decoding: read("studio-news.json"), as: UTF8.self)
        return Data(#"{"show": \#(show), "studio": \#(news), "server": \#(server)}"#.utf8)
    }
}
