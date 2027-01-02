import StudioDomain

/// Tries a server before keeping its address.
public enum ServerCheck {
    /// Returns once the server told what it knows.
    public static func run(_ link: any RoomLink) async throws(LinkProblem) {
        do {
            for try await _ in link.updates() { return }
        } catch let problem as LinkProblem {
            throw problem
        } catch is DecodingError {
            throw .notAServer
        } catch {
            throw .unreachable
        }
        throw .unreachable
    }
}
