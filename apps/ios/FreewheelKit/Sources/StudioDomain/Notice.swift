/// Something to know now. The app finds the words.
public enum Notice: Hashable, Sendable {
    public enum Gravity: Sendable {
        /// Viewers, or the recordings, are affected.
        case bad
        /// Soon, or partly, or asked for.
        case warning
    }

    case serverLost
    case studioSilent
    /// Viewers see the waiting scene instead of a camera.
    case cameraAway(scene: String)
    case cameraMissing
    case cameraByBackup(camera: String, input: String)
    case soundOff
    case platformCut(name: String, problem: String?)
    case studioLate(seconds: Double)
    case diskFull
    case diskLow(freeBytes: Int64)

    public var gravity: Gravity {
        switch self {
        case .serverLost, .studioSilent, .cameraAway, .platformCut, .studioLate, .diskFull: .bad
        case .cameraMissing, .cameraByBackup, .soundOff, .diskLow: .warning
        }
    }
}

private let littleRoomBytes: Int64 = 20_000_000_000
/// Less is not felt by viewers: the platforms hold several seconds.
private let lateFromMs = 500.0

extension Room {
    /// Everything that is not as it should be. What a lost link knew is old: nothing more is said of it.
    public var notices: [Notice] {
        switch link {
        case .connecting: []
        case .lost: [.serverLost]
        case .open: studioNotices + serverNotices
        }
    }

    private var studioNotices: [Notice] {
        guard let show, let studio else { return [.studioSilent] }
        guard studio.state.onAir == .live else { return cameraNotices(show, studio) }
        var notices = cameraNotices(show, studio)
        if studio.state.outputs.contains(where: \.isMuted) {
            notices.append(.soundOff)
        }
        for platform in studio.state.platforms where platform.state == .waiting {
            notices.append(.platformCut(name: platform.name, problem: platform.problem))
        }
        if studio.figures.lateMs >= lateFromMs {
            notices.append(.studioLate(seconds: studio.figures.lateMs / 1000))
        }
        return notices
    }

    private func cameraNotices(_ show: Show, _ studio: StudioNews) -> [Notice] {
        let cameras = studio.state.cameras
        if cameras.allSatisfy({ $0.through == nil }) {
            // Its last picture stays for a moment, until the waiting scene takes its place.
            guard studio.state.onAir == .live, let waiting = waitingScene(show, studio) else {
                return [.cameraMissing]
            }
            return [.cameraAway(scene: waiting.name)]
        }
        return cameras.compactMap { news in
            guard let through = news.through,
                let camera = show.cameras.first(where: { $0.id == news.id }),
                camera.inputs.first != through
            else { return nil }
            return .cameraByBackup(camera: camera.name, input: through)
        }
    }

    private func waitingScene(_ show: Show, _ studio: StudioNews) -> Scene? {
        guard let output = show.outputs.first, case .own(_, let waiting, _) = output.scenes,
            studio.state.outputs.first(where: { $0.id == output.id })?.shown == waiting
        else { return nil }
        return show.scenes.first { $0.id == waiting }
    }

    private var serverNotices: [Notice] {
        guard let server else { return [] }
        if server.boxes.contains(where: { $0.upload?.progress == .serverDiskFull }) {
            return [.diskFull]
        }
        return server.freeBytes < littleRoomBytes ? [.diskLow(freeBytes: server.freeBytes)] : []
    }
}
