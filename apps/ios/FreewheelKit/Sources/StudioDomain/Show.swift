/// The part of a show file that a control room needs. What the scenes are drawn with stays with the studio.
public struct Show: Decodable, Hashable, Sendable {
    public let live: LiveRules
    public let cameras: [Camera]
    public let values: [ValueSlot]
    public let lists: [EntryList]
    public let scenes: [Scene]
    public let outputs: [Output]
    public let events: [EventKind]
}

public struct LiveRules: Decodable, Hashable, Sendable {
    public let startsWithACamera: Bool
}

public struct Camera: Decodable, Hashable, Identifiable, Sendable {
    public let id: String
    public let name: String
    /// Its ways in, the preferred one first.
    public let inputs: [String]
}

/// Things an event can name.
public struct EntryList: Decodable, Hashable, Identifiable, Sendable {
    public let id: String
    public let name: String
    public let entries: [Entry]

    public struct Entry: Decodable, Hashable, Identifiable, Sendable {
        public let id: String
        public let name: String
    }
}

public struct Scene: Decodable, Hashable, Identifiable, Sendable {
    public let id: String
    public let name: String
    public let width: Int
    public let height: Int
}

/// Something that can happen, and what must be said with it.
public struct EventKind: Decodable, Hashable, Identifiable, Sendable {
    public let id: String
    public let name: String
    public let details: [Detail]

    public struct Detail: Decodable, Hashable, Sendable {
        public let value: String
        /// The list it must be an entry of.
        public let list: String?
    }
}
