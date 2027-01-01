import Foundation
import Observation
import StudioDomain

/// The live in the app's hands: what the server tells, and what people ask. Nothing is shown as done before the studio
/// says so.
@MainActor
@Observable
public final class ControlRoomStore {
    private static let callAgainAfter = Duration.seconds(1)

    public private(set) var room = Room()
    /// Waiting for their answer.
    public private(set) var asked: Set<StudioCommand> = []
    /// Why the last thing asked is not done, until somebody reads it.
    public var problem: CommandProblem?

    public let link: any RoomLink

    public init(link: any RoomLink) {
        self.link = link
    }

    /// Follows the server until the task is cancelled, and calls again each time it is lost.
    public func follow() async {
        while !Task.isCancelled {
            do {
                for try await update in link.updates() {
                    room.hear(update)
                }
            } catch {
                // The reason changes nothing: it calls again.
            }
            guard !Task.isCancelled else { return }
            room.link = .lost
            try? await Task.sleep(for: Self.callAgainAfter)
        }
    }

    /// Whether the studio did it. When it did not, `problem` says why.
    @discardableResult
    public func ask(_ command: StudioCommand) async -> Bool {
        guard asked.insert(command).inserted else { return false }
        defer { asked.remove(command) }
        problem = nil
        do {
            try await link.ask(command)
            return true
        } catch {
            problem = error
            return false
        }
    }
}
