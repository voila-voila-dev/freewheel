/// What the server tells a control room: what changed since the last time, everything the first time.
public struct RoomUpdate: Decodable, Sendable {
    /// Left out when it did not change, which is not the same as being gone.
    public enum Part<Value: Decodable & Sendable>: Sendable {
        case unchanged
        case now(Value?)
    }

    public let show: Part<Show>
    public let studio: Part<StudioNews>
    public let server: Part<ServerNews>

    private enum CodingKeys: String, CodingKey {
        case show, studio, server
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        func part<Value: Decodable & Sendable>(_ key: CodingKeys) throws -> Part<Value> {
            guard container.contains(key) else { return .unchanged }
            return .now(try container.decodeIfPresent(Value.self, forKey: key))
        }
        show = try part(.show)
        studio = try part(.studio)
        server = try part(.server)
    }
}
