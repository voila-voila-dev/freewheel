/// Everything a control room knows, as the server told it.
public struct Room: Equatable, Sendable {
    public enum Link: Sendable {
        case connecting, open, lost
    }

    public var link: Link = .connecting
    public private(set) var show: Show?
    /// `nil` while the studio does not answer.
    public private(set) var studio: StudioNews?
    public private(set) var server: ServerNews?

    public init() {}

    public mutating func hear(_ update: RoomUpdate) {
        link = .open
        if case .now(let show) = update.show { self.show = show }
        if case .now(let studio) = update.studio { self.studio = studio }
        if case .now(let server) = update.server { self.server = server }
    }

    /// Where the live stands, in one word.
    public var stage: Stage {
        switch link {
        case .connecting: return .connecting
        case .lost: return .lost
        case .open: break
        }
        guard show != nil, let state = studio?.state else { return .studioSilent }
        switch state.onAir {
        case .ready: return .ready
        case .stopped: return .stopped
        case .live: return state.outputs.contains(where: \.isPrivate) ? .hidden : .live
        }
    }
}

public enum Stage: Sendable {
    case connecting, lost, studioSilent, ready, live, hidden, stopped

    /// Viewers are being sent something.
    public var isOnAir: Bool { self == .live || self == .hidden }

    /// The studio is there to do what it is asked.
    public var canBeAsked: Bool { isOnAir || self == .ready || self == .stopped }
}
