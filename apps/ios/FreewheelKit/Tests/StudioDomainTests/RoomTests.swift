import Foundation
import StudioDomain
import Testing

@Suite("What the room knows")
struct RoomTests {
    private func news(
        onAir: String = "live", through: String = #""freewheel""#, shown: String = "camera", hidden: Bool = false,
        muted: Bool = false, platform: String = "accepted", lateMs: Int = 20
    ) -> String {
        """
        {"state": {"onAir": "\(onAir)", "cameras": [{"id": "bike", "through": \(through)}],
          "outputs": [{"id": "stream", "shown": "\(shown)", "chosen": "camera", "private": \(hidden),
            "locked": false, "muted": \(muted)}],
          "values": {"message": ""},
          "platforms": [{"output": "stream", "name": "YouTube", "state": "\(platform)", "problem": "refused"}]},
         "figures": {"liveMs": 1000, "lateMs": \(lateMs), "inputs": [{"id": "freewheel", "bps": 3000000}]}}
        """
    }

    private func room(_ news: String, server: String = "null") throws -> Room {
        var room = Room()
        let update = try Fixture.update(show: "show-bike.json", news: news, server: server)
        room.hear(try JSONDecoder().decode(RoomUpdate.self, from: update))
        return room
    }

    @Test func whatIsLeftOutDidNotChange() throws {
        var room = try room(news())
        room.hear(try JSONDecoder().decode(RoomUpdate.self, from: Data(#"{"studio": null}"#.utf8)))
        #expect(room.studio == nil)
        #expect(room.show != nil)
        #expect(room.stage == .studioSilent)
        #expect(room.notices == [.studioSilent])
    }

    @Test func stages() throws {
        #expect(Room().stage == .connecting)
        #expect(try room(news()).stage == .live)
        #expect(try room(news(hidden: true)).stage == .hidden)
        #expect(try room(news(onAir: "ready")).stage == .ready)
        #expect(try room(news(onAir: "stopped")).stage == .stopped)
    }

    @Test func aLostLinkSaysNothingElse() throws {
        var room = try room(news(muted: true))
        room.link = .lost
        #expect(room.stage == .lost)
        #expect(room.notices == [.serverLost])
    }

    @Test func allIsWell() throws {
        #expect(try room(news()).notices.isEmpty)
    }

    @Test func cameraAwayIsSaidOnceTheWaitingSceneIsOn() throws {
        #expect(try room(news(through: "null")).notices == [.cameraMissing])
        let away = try room(news(through: "null", shown: "back-soon"))
        #expect(away.notices == [.cameraAway(scene: away.sceneName("back-soon"))])
        #expect(try room(news(onAir: "ready", through: "null", shown: "back-soon")).notices == [.cameraMissing])
    }

    @Test func theRestThatIsWrong() throws {
        #expect(try room(news(through: #""srtla""#)).notices == [.cameraByBackup(camera: "Bike", input: "srtla")])
        #expect(try room(news(muted: true)).notices == [.soundOff])
        #expect(try room(news(platform: "waiting")).notices == [.platformCut(name: "YouTube", problem: "refused")])
        #expect(try room(news(lateMs: 1200)).notices == [.studioLate(seconds: 1.2)])
        let server = #"{"nowMs": 0, "boxes": [], "freeBytes": 5000000000}"#
        #expect(try room(news(), server: server).notices == [.diskLow(freeBytes: 5_000_000_000)])
    }

    @Test func scenesToChooseFrom() throws {
        let choices = try room(news(shown: "back-soon")).sceneChoices(for: "stream")
        #expect(choices.map(\.id) == ["camera", "camera-info", "back-soon"])
        #expect(choices.map(\.place) == [.next, .other, .shown])
    }

    @Test func rateOfACameraAddsItsWaysIn() throws {
        let room = try room(news())
        #expect(room.rateBps(of: try #require(room.show?.cameras.first)) == 3_000_000)
    }
}
