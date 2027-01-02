/// A named value, given from outside and shown by the scenes.
public struct ValueSlot: Decodable, Hashable, Identifiable, Sendable {
    public enum Kind: String, Decodable, Sendable {
        case text, number, file
    }

    public let id: String
    public let name: String
    /// People change it from the control room, not only programs.
    public let byHand: Bool
    public let kind: Kind
}
