import ControlRoom
import Foundation
import StudioDomain
import Synchronization

/// A server for tests: each call hears the next of `calls`, then is lost.
final class FakeLink: RoomLink {
    private let calls: Mutex<[Result<[String], LinkProblem>]>
    private let answer: CommandProblem?
    let asked = Mutex<[StudioCommand]>([])

    init(calls: [Result<[String], LinkProblem>] = [], answer: CommandProblem? = nil) {
        self.calls = Mutex(calls)
        self.answer = answer
    }

    func updates() -> AsyncThrowingStream<RoomUpdate, any Error> {
        let call = calls.withLock { $0.isEmpty ? .failure(.unreachable) : $0.removeFirst() }
        return AsyncThrowingStream { continuation in
            do {
                for update in try call.get() {
                    continuation.yield(try JSONDecoder().decode(RoomUpdate.self, from: Data(update.utf8)))
                }
                continuation.finish(throwing: LinkProblem.unreachable)
            } catch {
                continuation.finish(throwing: error)
            }
        }
    }

    func ask(_ command: StudioCommand) async throws(CommandProblem) {
        asked.withLock { $0.append(command) }
        if let answer { throw answer }
    }

    func preview(of picture: PreviewName, after number: Int) async throws -> PreviewImage? { nil }
}
