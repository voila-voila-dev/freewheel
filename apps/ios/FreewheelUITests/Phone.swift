import XCTest

/// The app in a person's hands. What is looked for is named by its key in `Localizable.xcstrings`, in any language.
@MainActor
final class Phone {
    private static let patience: TimeInterval = 60

    let app = XCUIApplication()
    private let pictures: URL?

    init(language: String, pictures: String?) {
        self.pictures = pictures.map { URL(filePath: $0) }
        app.launchArguments = ["-AppleLanguages", "(\(language))", "-AppleLocale", language]
    }

    func see(_ key: String, file: StaticString = #filePath, line: UInt = #line) {
        let element = app.descendants(matching: .any)[key].firstMatch
        XCTAssert(element.waitForExistence(timeout: Self.patience), "no \(key) on screen", file: file, line: line)
    }

    func shows(_ key: String) -> Bool {
        app.descendants(matching: .any)[key].firstMatch.exists
    }

    func touch(_ key: String, file: StaticString = #filePath, line: UInt = #line) {
        let button = app.buttons[key].firstMatch
        XCTAssert(button.waitForExistence(timeout: Self.patience), "no \(key) to touch", file: file, line: line)
        button.tap()
    }

    /// A row may be under the button at the foot of the screen: it is brought above first.
    func touch(row key: String, file: StaticString = #filePath, line: UInt = #line) {
        let row = app.buttons[key].firstMatch
        XCTAssert(row.waitForExistence(timeout: Self.patience), "no \(key) to touch", file: file, line: line)
        for _ in 0..<5 where row.frame.maxY > app.frame.height * 0.75 {
            app.swipeUp(velocity: .slow)
        }
        row.tap()
    }

    func touch(rowNamed name: String, file: StaticString = #filePath, line: UInt = #line) {
        let row = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", name)).firstMatch
        XCTAssert(row.waitForExistence(timeout: Self.patience), "no row \(name)", file: file, line: line)
        row.tap()
    }

    func write(_ text: String) {
        let field = app.textFields.firstMatch
        XCTAssert(field.waitForExistence(timeout: Self.patience), "nowhere to write")
        field.tap()
        field.typeText(text)
    }

    func open(tab index: Int) {
        app.tabBars.buttons.element(boundBy: index).tap()
    }

    func goBack() {
        app.navigationBars.buttons.element(boundBy: 0).tap()
    }

    /// Once the screen stands still.
    func picture(_ name: String) throws {
        guard let pictures else { return }
        Thread.sleep(forTimeInterval: 1.5)
        try app.screenshot().pngRepresentation.write(to: pictures.appending(path: "\(name).png"))
    }
}
