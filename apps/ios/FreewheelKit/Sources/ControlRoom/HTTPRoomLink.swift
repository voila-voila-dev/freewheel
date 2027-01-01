import Foundation
import StudioDomain

/// The server's routes: see `docs/technical/protocol/studio-control.md`.
public struct HTTPRoomLink: RoomLink {
    /// The server says something every 5 s at least.
    private static let silentAfterSeconds = 8.0
    /// Longer than the server waits for the studio.
    private static let answerWithinSeconds = 5.0

    private let server: URL
    private let session: URLSession

    public init(_ address: ServerAddress) {
        server = address.url
        let configuration = URLSessionConfiguration.ephemeral
        configuration.timeoutIntervalForRequest = Self.silentAfterSeconds
        // A live can last all day.
        configuration.timeoutIntervalForResource = .greatestFiniteMagnitude
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.waitsForConnectivity = false
        session = URLSession(configuration: configuration)
    }

    public func updates() -> AsyncThrowingStream<RoomUpdate, any Error> {
        AsyncThrowingStream { continuation in
            let listening = Task {
                do {
                    try await listen { continuation.yield($0) }
                    continuation.finish(throwing: LinkProblem.unreachable)
                } catch {
                    continuation.finish(throwing: error)
                }
            }
            continuation.onTermination = { _ in listening.cancel() }
        }
    }

    private func listen(_ hear: (RoomUpdate) -> Void) async throws {
        var request = URLRequest(url: server.appending(path: "control/updates"))
        request.setValue("text/event-stream", forHTTPHeaderField: "accept")
        let (bytes, response): (URLSession.AsyncBytes, URLResponse)
        do {
            (bytes, response) = try await session.bytes(for: request)
        } catch {
            throw LinkProblem.unreachable
        }
        let answer = response as? HTTPURLResponse
        guard answer?.statusCode != 403 else { throw LinkProblem.notWelcome }
        guard answer?.statusCode == 200, answer?.mimeType == "text/event-stream" else {
            throw LinkProblem.notAServer
        }
        let decoder = JSONDecoder()
        for try await line in bytes.lines {
            guard line.hasPrefix("data: ") else { continue }
            hear(try decoder.decode(RoomUpdate.self, from: Data(line.dropFirst(6).utf8)))
        }
    }

    private struct Refusal: Decodable {
        let reason: String
    }

    public func ask(_ command: StudioCommand) async throws(CommandProblem) {
        do {
            var request = URLRequest(
                url: server.appending(path: "control/commands"),
                timeoutInterval: Self.answerWithinSeconds
            )
            request.httpMethod = "POST"
            request.setValue("application/json", forHTTPHeaderField: "content-type")
            request.httpBody = try JSONEncoder().encode(command)
            let (body, response) = try await session.data(for: request)
            switch (response as? HTTPURLResponse)?.statusCode {
            case 204: return
            case 409: throw CommandProblem.refused(reason: try JSONDecoder().decode(Refusal.self, from: body).reason)
            default: throw CommandProblem.notHeard
            }
        } catch let problem as CommandProblem {
            throw problem
        } catch {
            throw .notHeard
        }
    }

    public func preview(of picture: PreviewName, after number: Int) async throws -> PreviewImage? {
        let address = server.appending(path: "control/previews/\(picture.path)")
            .appending(queryItems: [URLQueryItem(name: "after", value: String(number))])
        let (jpeg, response) = try await session.data(from: address)
        guard let answer = response as? HTTPURLResponse, answer.statusCode != 204 else { return nil }
        guard answer.statusCode == 200,
            let next = answer.value(forHTTPHeaderField: "x-preview").flatMap({ Int($0) })
        else { throw LinkProblem.notAServer }
        return PreviewImage(number: next, jpeg: [UInt8](jpeg))
    }
}
