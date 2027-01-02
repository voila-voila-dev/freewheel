import Foundation

/// Amounts, as the phone's language writes them.
enum Amount {
    /// `2 h 14 min`, `45 s`: never more than it takes to understand.
    static func span(seconds: Double) -> String {
        let units: Set<Duration.UnitsFormatStyle.Unit> = seconds < 60 ? [.seconds] : [.hours, .minutes]
        return Duration.seconds(seconds.rounded())
            .formatted(.units(allowed: units, width: .abbreviated, zeroValueUnits: seconds < 1 ? .show(length: 1) : .hide))
    }

    static func size(_ bytes: Int64) -> String {
        bytes.formatted(.byteCount(style: .file, spellsOutZero: false))
    }

    /// `3.1 Mbit/s`, the same letters in every language.
    static func rate(bps: Double) -> String {
        bps < 1e6
            ? "\((bps / 1e3).formatted(.number.precision(.fractionLength(0)))) kbit/s"
            : "\((bps / 1e6).formatted(.number.precision(.fractionLength(1)))) Mbit/s"
    }

    /// How long ago, by the server's clock: the phone's may differ.
    static func ago(_ ms: Double, nowMs: Double) -> String {
        span(seconds: max(0, nowMs - ms) / 1000)
    }
}
