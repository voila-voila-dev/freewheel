/// What this phone remembers, by its key in the user defaults.
enum Preference {
    /// The server's address, as it was typed. Empty until one was tried.
    static let server = "server"
    static let previewPace = "previewPace"
    static let keepsScreenOn = "keepsScreenOn"
}

/// How often a picture is asked for: each weighs about 20 kB.
enum PreviewPace: String, CaseIterable {
    /// As many as the studio makes: 4 a second.
    case steady
    /// One every few seconds, to spare mobile data.
    case sparing
    case off

    static let sparingEvery = Duration.seconds(5)
}
