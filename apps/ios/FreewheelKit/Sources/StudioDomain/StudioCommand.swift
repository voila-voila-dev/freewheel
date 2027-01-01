/// One thing a person asks of the studio, which has the last word. `output` is `nil` for every output.
public enum StudioCommand: Hashable, Sendable {
    case start
    case stop
    case choose(output: String, scene: String)
    /// Holds the scene: events wait.
    case lock(output: String, isLocked: Bool)
    case hide(output: String?, isPrivate: Bool)
    case mute(output: String?, isMuted: Bool)
    case set(value: String, to: HeldValue)
    case event(String, said: [String: HeldValue])
}

extension StudioCommand: Encodable {
    private enum Key: String, CodingKey {
        case `do`, output, scene, locked, muted, value, to, event, said
        case isPrivate = "private"
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.container(keyedBy: Key.self)
        switch self {
        case .start:
            try container.encode("start", forKey: .do)
        case .stop:
            try container.encode("stop", forKey: .do)
        case .choose(let output, let scene):
            try container.encode("choose", forKey: .do)
            try container.encode(output, forKey: .output)
            try container.encode(scene, forKey: .scene)
        case .lock(let output, let isLocked):
            try container.encode("lock", forKey: .do)
            try container.encode(output, forKey: .output)
            try container.encode(isLocked, forKey: .locked)
        case .hide(let output, let isPrivate):
            try container.encode("hide", forKey: .do)
            // `null` is said, not left out: it means every output.
            try container.encode(output, forKey: .output)
            try container.encode(isPrivate, forKey: .isPrivate)
        case .mute(let output, let isMuted):
            try container.encode("mute", forKey: .do)
            try container.encode(output, forKey: .output)
            try container.encode(isMuted, forKey: .muted)
        case .set(let value, let held):
            try container.encode("set", forKey: .do)
            try container.encode(value, forKey: .value)
            try container.encode(held, forKey: .to)
        case .event(let event, let said):
            try container.encode("event", forKey: .do)
            try container.encode(event, forKey: .event)
            try container.encode(said, forKey: .said)
        }
    }
}
