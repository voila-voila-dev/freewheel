import XCTest

/// A whole live, held from the phone: `labs/control-room/src/app.ts` runs a real server and a real studio, and then
/// reads what the studio did.
final class ControlRoomTests: XCTestCase {
    fileprivate struct Lab {
        let server: String
        let language: String
        let pictures: String?
        let scene: String
        let text: String
        let event: String

        init() throws {
            let environment = ProcessInfo.processInfo.environment
            func read(_ name: String) throws -> String {
                try XCTUnwrap(environment["FREEWHEEL_\(name)"], "run by labs/control-room/src/app.ts")
            }
            server = try read("SERVER")
            language = try read("LANGUAGE")
            pictures = environment["FREEWHEEL_PICTURES"]
            scene = try read("SCENE")
            text = try read("TEXT")
            event = try read("EVENT")
        }
    }

    override func setUp() {
        continueAfterFailure = false
    }

    @MainActor
    func testALiveFromBeginningToEnd() throws {
        let lab = try Lab()
        let phone = Phone(language: lab.language, pictures: lab.pictures)
        phone.app.launch()

        try connect(phone, lab)
        phone.see("preview")
        let wasLive = phone.shows("is-onAir")
        if !wasLive { try start(phone) }
        try phone.picture("live")

        try changeScene(phone, lab)
        try write(phone, lab)
        try sayWhatHappens(phone, lab)
        try cutSound(phone)
        try hideAndComeBack(phone)
        try lookAround(phone)
        try stop(phone)
        // When the camera began the live, a person begins the next.
        if wasLive {
            try start(phone)
            try stop(phone)
        }
    }
}

/// Each part of it.
@MainActor
extension ControlRoomTests {
    private func connect(_ phone: Phone, _ lab: Lab) throws {
        phone.see("connectToServer")
        try phone.picture("welcome")
        phone.touch("connectToServer")
        // Nobody is there: said, and nothing is kept.
        phone.write("127.0.0.1:9")
        phone.touch("carryOn")
        phone.see("tryAgain")
        try phone.picture("unreachable")
        phone.goBack()
        try phone.picture("address-again")
        phone.app.textFields.firstMatch.tap()
        let typed = phone.app.textFields.firstMatch.value as? String ?? ""
        phone.app.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: typed.count))
        phone.write(lab.server)
        try phone.picture("address")
        phone.touch("carryOn")
        phone.see("openControlRoom")
        try phone.picture("connected")
        phone.touch("openControlRoom")
    }

    private func start(_ phone: Phone) throws {
        phone.touch("startLive")
        phone.see("carryOn")
        try phone.picture("start-1")
        phone.touch("carryOn")
        try phone.picture("start-2")
        phone.touch("carryOn")
        try phone.picture("start-3")
        phone.touch("startLive")
        phone.see("seeLive")
        try phone.picture("started")
        phone.touch("seeLive")
        phone.see("is-onAir")
    }

    private func changeScene(_ phone: Phone, _ lab: Lab) throws {
        phone.touch(row: "scene")
        phone.see("hold")
        try phone.picture("scenes")
        phone.touch(rowNamed: lab.scene)
        phone.see("putOnAir")
        try phone.picture("scene")
        phone.touch("putOnAir")
        phone.see("goPrivate")
        try phone.picture("scene-changed")
        phone.touch(row: "scene")
        phone.touch("hold")
        try phone.picture("hold")
        phone.touch("holdScene")
        phone.touch(row: "scene")
        phone.touch("hold")
        phone.touch("letSceneChange")
    }

    private func write(_ phone: Phone, _ lab: Lab) throws {
        phone.touch(row: "onScreenText")
        phone.write(lab.text)
        try phone.picture("text")
        phone.touch("showOnScreen")
        phone.see("goPrivate")
        try phone.picture("text-on-air")
        phone.touch(row: "onScreenText")
        phone.touch("clearScreen")
    }

    private func sayWhatHappens(_ phone: Phone, _ lab: Lab) throws {
        phone.touch(row: "whatHappens")
        try phone.picture("events")
        phone.touch(rowNamed: lab.event)
        phone.write(lab.text)
        try phone.picture("event-1")
        phone.touch("carryOn")
        phone.see("sendEvent")
        // What was said is still there.
        phone.goBack()
        phone.touch("carryOn")
        phone.see("sendEvent")
        try phone.picture("event-2")
        phone.touch("sendEvent")
        phone.see("goPrivate")
    }

    private func cutSound(_ phone: Phone) throws {
        phone.touch(row: "sound")
        try phone.picture("sound")
        phone.touch("cutSound")
        phone.see("goPrivate")
        try phone.picture("muted")
        phone.touch(row: "sound")
        phone.touch("giveSoundBack")
    }

    private func hideAndComeBack(_ phone: Phone) throws {
        phone.touch("goPrivate")
        phone.see("is-hidden")
        try phone.picture("private")
        phone.touch("comeBackOnAir")
        phone.see("showCamera")
        try phone.picture("come-back")
        phone.touch("showCamera")
        phone.see("is-onAir")
        // From a screen about something else.
        phone.touch(row: "sound")
        phone.touch("hideFromHere")
        phone.see("is-hidden")
        phone.touch("comeBackOnAir")
        phone.touch("showCamera")
        phone.see("is-onAir")
    }

    private func lookAround(_ phone: Phone) throws {
        phone.touch(row: "camera")
        phone.see("preview")
        try phone.picture("camera")
        phone.goBack()
        phone.touch(row: "platforms")
        try phone.picture("platforms")
        phone.touch(rowNamed: "YouTube")
        try phone.picture("platform")
        phone.goBack()
        phone.goBack()
        phone.open(tab: 1)
        try phone.picture("recordings")
        phone.touch("allRecordings")
        try phone.picture("recording-list")
        phone.touch(rowNamed: "2026-12-30")
        try phone.picture("recording")
        phone.open(tab: 2)
        try phone.picture("settings")
        phone.touch("previews")
        try phone.picture("previews")
        phone.open(tab: 0)
    }

    private func stop(_ phone: Phone) throws {
        phone.touch("moreActions")
        try phone.picture("more")
        phone.touch("stopLive")
        phone.see("stopLive")
        try phone.picture("stop")
        phone.touch("stopLive")
        phone.see("backToLive")
        try phone.picture("stopped")
        phone.touch("backToLive")
        phone.see("is-stopped")
    }
}
