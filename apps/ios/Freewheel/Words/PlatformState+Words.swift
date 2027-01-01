import StudioDomain
import SwiftUI

extension PlatformNews.State {
    var word: LocalizedStringResource {
        switch self {
        case .idle: .platformIdle
        case .connecting: .platformConnecting
        case .accepted: .platformAccepted
        case .waiting: .platformWaiting
        case .ended: .platformEnded
        }
    }

    var tone: Tone {
        switch self {
        case .idle, .ended, .connecting: .neutral
        case .accepted: .success
        case .waiting: .danger
        }
    }
}
