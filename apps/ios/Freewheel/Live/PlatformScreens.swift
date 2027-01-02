import ControlRoom
import StudioDomain
import SwiftUI

struct PlatformsScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ScreenLayout {
            RowGroup {
                ForEach(store.room.studio?.state.platforms ?? []) { platform in
                    NavigationLink(value: LiveRoute.platform(platform.id)) {
                        RowLabel(
                            symbol: "antenna.radiowaves.left.and.right", title: Text(platform.name),
                            value: Text(platform.state.word), valueTone: platform.state.tone)
                    }
                }
            }
        }
        .buttonStyle(.plain)
        .navigationTitle(Text(.platforms))
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}

/// What one platform does with the live, in a sentence.
struct PlatformScreen: View {
    let platformID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        if let platform = store.room.studio?.state.platforms.first(where: { $0.id == platformID }) {
            ScreenLayout {
                StatusBadge(label: platform.state.word, tone: platform.state.tone)
                Headline(title: Text(platform.name), why: Text(platform.state.explanation))
                if let problem = platform.problem {
                    Banner(symbol: "exclamationmark.circle.fill", tone: .danger, text: Text(problem))
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .privateAtHand()
        }
    }
}

extension PlatformNews.State {
    fileprivate var explanation: LocalizedStringResource {
        switch self {
        case .idle: .platformIdleWhy
        case .connecting: .platformConnectingWhy
        case .accepted: .platformAcceptedWhy
        case .waiting: .platformWaitingWhy
        case .ended: .platformEndedWhy
        }
    }
}
