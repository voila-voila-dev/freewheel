/// What a value of the show holds: a text, a number, a file's name, or nothing.
public enum HeldValue: Hashable, Sendable {
    case text(String)
    case number(Double)
    case nothing
}

extension HeldValue: Codable {
    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() {
            self = .nothing
        } else if let number = try? container.decode(Double.self) {
            self = .number(number)
        } else {
            self = .text(try container.decode(String.self))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .text(let text): try container.encode(text)
        case .number(let number): try container.encode(number)
        case .nothing: try container.encodeNil()
        }
    }
}
