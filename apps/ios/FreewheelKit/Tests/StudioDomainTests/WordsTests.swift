import Foundation
import Testing

@Suite("The app's words")
struct WordsTests {
    private struct Catalog: Decodable {
        struct Entry: Decodable {
            struct Words: Decodable {
                struct Unit: Decodable { let value: String }
                let stringUnit: Unit
            }
            let localizations: [String: Words]
        }
        let strings: [String: Entry]
    }

    private let app = (0..<4).reduce(URL(filePath: #filePath)) { folder, _ in folder.deletingLastPathComponent() }
        .appending(path: "Freewheel")

    private func catalog() throws -> Catalog {
        try JSONDecoder().decode(Catalog.self, from: Data(contentsOf: app.appending(path: "Localizable.xcstrings")))
    }

    @Test func areAllInBothLanguagesWithTheSameBlanks() throws {
        for (key, entry) in try catalog().strings {
            let english = try #require(entry.localizations["en"]?.stringUnit.value, "\(key) in English")
            let french = try #require(entry.localizations["fr"]?.stringUnit.value, "\(key) in French")
            let blanks = { (text: String) in text.matches(of: /%\(\w+\)(?:@|lld)/).map { String($0.output) }.sorted() }
            #expect(blanks(english) == blanks(french), "\(key)")
        }
    }

    @Test func areAllUsed() throws {
        let files = try #require(FileManager.default.enumerator(at: app, includingPropertiesForKeys: nil))
        let code = try files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
            .map { try String(contentsOf: $0, encoding: .utf8) }.joined()
        let said = Set(code.matches(of: /\.(\w+)/).map { String($0.output.1) })
        #expect(Set(try catalog().strings.keys).subtracting(said).isEmpty)
    }
}
