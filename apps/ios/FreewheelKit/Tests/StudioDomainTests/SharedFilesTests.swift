import Foundation
import StudioDomain
import Testing

@Suite("The files shared with the studio and the server")
struct SharedFilesTests {
    /// Each command, in the order of `studio-commands.json`.
    private let commands: [StudioCommand] = [
        .start,
        .choose(output: "stream", scene: "close"),
        .lock(output: "stream", isLocked: true),
        .lock(output: "stream", isLocked: false),
        .hide(output: nil, isPrivate: true),
        .hide(output: "stream", isPrivate: false),
        .mute(output: nil, isMuted: true),
        .set(value: "player-name", to: .text("Alex Durand")),
        .set(value: "player-photo", to: .nothing),
        .event("goal", said: ["player": .text("10")]),
        .stop,
    ]

    @Test func commandsAreWrittenAsTheStudioReadsThem() throws {
        let expected = try JSONSerialization.jsonObject(with: Fixture.read("studio-commands.json")) as? NSArray
        let written = try JSONSerialization.jsonObject(with: JSONEncoder().encode(commands)) as? NSArray
        #expect(written == expected)
    }

    @Test(arguments: ["show-bike.json", "show-match.json", "show-podcast.json", "show-every-field.json"])
    func showsAreRead(name: String) throws {
        let show = try JSONDecoder().decode(Show.self, from: Fixture.read(name))
        #expect(!show.scenes.isEmpty)
        #expect(!show.outputs.isEmpty)
    }

    @Test func newsAreRead() throws {
        let news = try JSONDecoder().decode(StudioNews.self, from: Fixture.read("studio-news.json"))
        #expect(news.state.onAir == .live)
        #expect(news.state.values["home-score"] == .number(0))
        #expect(news.state.values["player"] == .text(""))
        #expect(news.state.values["player-photo"] == .nothing)
        #expect(news.state.platforms.map(\.state) == [.accepted, .connecting])
    }

    @Test func uploadStatusIsRead() throws {
        let status = try JSONDecoder().decode(UploadStatus.self, from: Fixture.read("upload-status.json"))
        #expect(status.totalRecordings >= status.safeRecordings)
    }
}
