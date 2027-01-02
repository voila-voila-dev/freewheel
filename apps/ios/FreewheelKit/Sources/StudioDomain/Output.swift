/// One picture and its sound going somewhere.
public struct Output: Decodable, Hashable, Identifiable, Sendable {
    public enum Scenes: Hashable, Sendable {
        /// `first` begins a live, `waiting` stands in for a camera that is away, `hidden` shows nothing of any camera.
        case own(first: String, waiting: String, hidden: String)
        case sameAs(output: String)
    }

    public let id: String
    public let name: String
    public let width: Int
    public let height: Int
    public let scenes: Scenes
}

extension Output.Scenes: Decodable {
    private enum Kind: String, Decodable {
        case own, sameAs
    }

    private enum Key: String, CodingKey {
        case kind, first, waiting, output
        case hidden = "private"
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Key.self)
        switch try container.decode(Kind.self, forKey: .kind) {
        case .own:
            self = .own(
                first: try container.decode(String.self, forKey: .first),
                waiting: try container.decode(String.self, forKey: .waiting),
                hidden: try container.decode(String.self, forKey: .hidden)
            )
        case .sameAs:
            self = .sameAs(output: try container.decode(String.self, forKey: .output))
        }
    }
}
