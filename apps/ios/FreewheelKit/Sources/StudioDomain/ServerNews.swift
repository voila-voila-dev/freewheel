import Foundation

/// Where the server stands. Times are Unix milliseconds.
public struct ServerNews: Decodable, Hashable, Sendable {
    public let nowMs: Double
    public let boxes: [BoxNews]
    public let freeBytes: Int64
}

/// What the server last heard of one box. Never where it is.
public struct BoxNews: Decodable, Hashable, Identifiable, Sendable {
    public let box: String
    public let lastNewsMs: Double
    public let lastPositionMs: Double?
    public let upload: UploadStatus?

    public var id: String { box }
}

/// Where the upload of the recordings stands, as the box writes it.
public struct UploadStatus: Decodable, Hashable, Sendable {
    public enum Connection: String, Decodable, Sendable {
        case noNetwork = "no_network"
        case connecting, connected
    }

    public enum Progress: String, Decodable, Sendable {
        case waiting, uploading
        case allSafe = "all_safe"
        case serverDiskFull = "server_disk_full"
        case serverRefuses = "server_refuses"
    }

    public let connection: Connection
    public let progress: Progress
    public let safeRecordings: Int
    public let totalRecordings: Int
    public let safeBytes: Int64
    public let totalBytes: Int64
    public let rateBps: Double
    public let remainingSeconds: Double?
    public let recordings: [Recording]

    private enum CodingKeys: String, CodingKey {
        case connection, recordings
        case progress = "upload"
        case safeRecordings = "safe_recordings"
        case totalRecordings = "total_recordings"
        case safeBytes = "safe_bytes"
        case totalBytes = "total_bytes"
        case rateBps = "rate_bps"
        case remainingSeconds = "remaining_s"
    }
}

public struct Recording: Decodable, Hashable, Identifiable, Sendable {
    public let name: String
    public let bytes: Int64
    public let safeBytes: Int64
    /// Whole on the server, and checked.
    public let isSafe: Bool
    public let isUnreadable: Bool

    public var id: String { name }

    private enum CodingKeys: String, CodingKey {
        case name, bytes
        case safeBytes = "safe_bytes"
        case isSafe = "safe"
        case isUnreadable = "unreadable"
    }
}
