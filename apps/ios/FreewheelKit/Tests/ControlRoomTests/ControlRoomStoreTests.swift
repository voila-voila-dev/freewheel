import ControlRoom
import StudioDomain
import Synchronization
import Testing

private let server = #"{"server": {"nowMs": 1, "boxes": [], "freeBytes": 5}}"#

@MainActor
@Suite("The live in the app's hands")
struct ControlRoomStoreTests {
    @Test(.timeLimit(.minutes(1)))
    func callsAgainOnceLost() async throws {
        let store = ControlRoomStore(link: FakeLink(calls: [.success([server]), .failure(.unreachable), .success([server])]))
        let following = Task { await store.follow() }
        defer { following.cancel() }
        while store.room.server == nil { await Task.yield() }
        while store.room.link != .lost { await Task.yield() }
        #expect(store.room.server?.freeBytes == 5, "what it knew stays, under the word that it is old")
    }

    @Test func somethingDone() async {
        let link = FakeLink()
        let store = ControlRoomStore(link: link)
        #expect(await store.ask(.start))
        #expect(store.problem == nil)
        #expect(store.asked.isEmpty)
        #expect(link.asked.withLock { $0 } == [.start])
    }

    @Test(arguments: [CommandProblem.notHeard, .refused(reason: "no such scene")])
    func somethingNotDone(problem: CommandProblem) async {
        let store = ControlRoomStore(link: FakeLink(answer: problem))
        #expect(await store.ask(.stop) == false)
        #expect(store.problem == problem)
    }

    @Test func aServerIsTriedBeforeItIsKept() async throws {
        try await ServerCheck.run(FakeLink(calls: [.success([server])]))
        await #expect(throws: LinkProblem.notWelcome) {
            try await ServerCheck.run(FakeLink(calls: [.failure(.notWelcome)]))
        }
        await #expect(throws: LinkProblem.unreachable) {
            try await ServerCheck.run(FakeLink(calls: [.success([])]))
        }
    }
}
