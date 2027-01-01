import StudioDomain
import SwiftUI

extension Notice {
    var words: Text {
        switch self {
        case .serverLost: Text(.serverLost)
        case .studioSilent: Text(.studioSilent)
        case .cameraAway(let scene): Text(.cameraAway(scene: scene))
        case .cameraMissing: Text(.cameraMissing)
        case .cameraByBackup(let camera, let input): Text(.cameraByBackup(camera: camera, input: input))
        case .soundOff: Text(.soundOff)
        case .platformCut(let name, let problem?): Text(.platformCutBecause(platform: name, problem: problem))
        case .platformCut(let name, nil): Text(.platformCut(platform: name))
        case .studioLate(let seconds): Text(.studioLate(span: Amount.span(seconds: seconds.rounded(.up))))
        case .diskFull: Text(.diskFull)
        case .diskLow(let freeBytes): Text(.diskLow(size: Amount.size(freeBytes)))
        }
    }

    func banner(leadsOn: Bool) -> Banner {
        switch gravity {
        case .bad: Banner(symbol: "exclamationmark.circle.fill", tone: .danger, text: words, leadsOn: leadsOn)
        case .warning: Banner(symbol: "exclamationmark.triangle.fill", tone: .warning, text: words, leadsOn: leadsOn)
        }
    }
}
