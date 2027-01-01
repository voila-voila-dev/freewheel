import Foundation

/// Where a freewheel server answers, in the tunnel.
public struct ServerAddress: Hashable, Sendable {
    /// What the server listens on when it is not told otherwise.
    private static let usualPort = 7000

    public let url: URL

    /// As a person types it: `10.9.0.1`, `10.9.0.1:7000` or `http://10.9.0.1:7000/`.
    public init?(typed: String) {
        let trimmed = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        let withScheme = trimmed.contains("://") ? trimmed : "http://\(trimmed)"
        guard var parts = URLComponents(string: withScheme),
            let scheme = parts.scheme, ["http", "https"].contains(scheme),
            let host = parts.host, !host.isEmpty, !host.contains(" "),
            parts.user == nil, parts.password == nil
        else { return nil }
        if parts.port == nil, scheme == "http" {
            parts.port = Self.usualPort
        }
        parts.path = ""
        parts.query = nil
        parts.fragment = nil
        guard let url = parts.url else { return nil }
        self.url = url
    }

    /// Without `http://`, which says nothing to a person.
    public var shown: String {
        url.absoluteString.replacing(/^http:\/\//, with: "")
    }
}
