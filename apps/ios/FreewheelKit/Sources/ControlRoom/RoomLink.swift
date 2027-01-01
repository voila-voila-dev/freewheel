import StudioDomain

/// A server, as the app sees it.
public protocol RoomLink: Sendable {
    /// What the server tells, until the link is lost: it then throws.
    func updates() -> AsyncThrowingStream<RoomUpdate, any Error>
    /// Returns once the studio did it.
    func ask(_ command: StudioCommand) async throws(CommandProblem)
    /// The first preview after a number, `nil` when none comes soon.
    func preview(of picture: PreviewName, after number: Int) async throws -> PreviewImage?
}

/// Why something asked is not done.
public enum CommandProblem: Error, Hashable, Sendable {
    case refused(reason: String)
    /// It may have been done or not.
    case notHeard
}

/// Why a server cannot be held from this phone.
public enum LinkProblem: Error, Hashable, Sendable {
    /// Nobody answers there: the tunnel is off, or the address is wrong.
    case unreachable
    /// The server does not know this phone as its owner's.
    case notWelcome
    /// Something answers, and it is not a freewheel server.
    case notAServer
}

public enum PreviewName: Hashable, Sendable {
    case output(String)
    case camera(String)

    var path: String {
        switch self {
        case .output(let id): "outputs/\(id)"
        case .camera(let id): "cameras/\(id)"
        }
    }
}

public struct PreviewImage: Sendable {
    public let number: Int
    public let jpeg: [UInt8]

    public init(number: Int, jpeg: [UInt8]) {
        self.number = number
        self.jpeg = jpeg
    }
}
