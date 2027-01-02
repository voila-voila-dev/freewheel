import Observation
import StudioDomain
import SwiftUI

/// Where the person is.
@Observable
final class Navigation {
    enum Part: Hashable {
        case live, recordings, settings
    }

    var part = Part.live
    var live: [LiveRoute] = []
    /// What was just done, said for a moment over the live.
    private(set) var said: Said?

    struct Said: Identifiable {
        let id = UUID()
        let text: LocalizedStringResource
    }

    /// Back to the live, whatever is open.
    func goToLive(saying text: LocalizedStringResource? = nil) {
        live = []
        part = .live
        said = text.map { Said(text: $0) }
    }

    func forget(_ said: Said) {
        if self.said?.id == said.id { self.said = nil }
    }
}

/// The screens behind the live, one action each.
enum LiveRoute: Hashable {
    case startCamera
    case startPlatforms
    case startConfirm
    case started
    case returnOnAir
    case stop
    case stopped(liveMs: Double)
    case outputs
    case output(String)
    case scenes(output: String)
    case scene(String, output: String)
    case hold(output: String)
    case values
    case value(String)
    case events
    case eventDetail(event: String, step: Int, said: [String: HeldValue])
    case eventSend(event: String, said: [String: HeldValue])
    case sound
    case cameras
    case camera(String)
    case platforms
    case platform(String)
}
