/// Where the studio stands, as it says it.
public struct StudioNews: Decodable, Hashable, Sendable {
    public let state: State
    public let figures: Figures

    public struct State: Decodable, Hashable, Sendable {
        public let onAir: OnAir
        public let cameras: [CameraNews]
        public let outputs: [OutputNews]
        public let values: [String: HeldValue]
        public let platforms: [PlatformNews]
    }

    /// Told once a second.
    public struct Figures: Decodable, Hashable, Sendable {
        public let liveMs: Double
        /// How long after its time a picture was made, at worst since the last news.
        public let lateMs: Double
        public let inputs: [InputRate]
    }
}

/// `ready`: a camera's first picture may start a live. `stopped`: a person ended it.
public enum OnAir: String, Decodable, Sendable {
    case ready, live, stopped
}

public struct CameraNews: Decodable, Hashable, Identifiable, Sendable {
    public let id: String
    /// The way in that gives pictures now.
    public let through: String?
}

public struct InputRate: Decodable, Hashable, Identifiable, Sendable {
    public let id: String
    public let bps: Double
}

public struct OutputNews: Decodable, Hashable, Identifiable, Sendable {
    public let id: String
    /// The scene on air.
    public let shown: String
    /// The one people want: it comes back after an event, or with the cameras.
    public let chosen: String?
    public let isPrivate: Bool
    public let isLocked: Bool
    public let isMuted: Bool

    private enum CodingKeys: String, CodingKey {
        case id, shown, chosen
        case isPrivate = "private"
        case isLocked = "locked"
        case isMuted = "muted"
    }
}

public struct PlatformNews: Decodable, Hashable, Identifiable, Sendable {
    /// `accepted`: the platform takes the stream, not that a viewer sees it. `waiting`: cut, the studio tries again.
    public enum State: String, Decodable, Sendable {
        case idle, connecting, accepted, waiting, ended
    }

    public let output: String
    public let name: String
    public let state: State
    public let problem: String?

    public var id: String { "\(output)/\(name)" }
}
