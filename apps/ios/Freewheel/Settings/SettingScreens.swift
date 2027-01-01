import ControlRoom
import SwiftUI

/// The server this phone holds, and the way to another.
struct ServerScreen: View {
    @AppStorage(Preference.server) private var server = ""
    @State private var isAsking = false

    var body: some View {
        ScreenLayout {
            Headline(title: Text(ServerAddress(typed: server)?.shown ?? server), why: Text(.serverWhy))
        } actions: {
            ActionButton(label: .changeServer) { isAsking = true }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .privateAtHand()
        .confirmationDialog(Text(.changeServerTitle), isPresented: $isAsking, titleVisibility: .visible) {
            Button(.changeServer, role: .destructive) { server = "" }
        } message: {
            Text(.changeServerWhy)
        }
    }
}

struct PreviewPaceScreen: View {
    @AppStorage(Preference.previewPace) private var pace = PreviewPace.steady

    var body: some View {
        ScreenLayout {
            Headline(title: Text(.previewsTitle), why: Text(.previewsWhy))
            RowGroup {
                ForEach(PreviewPace.allCases, id: \.self) { one in
                    ChoiceRow(title: Text(one.word), isChosen: pace == one) { pace = one }
                }
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .sensoryFeedback(.selection, trigger: pace)
        .privateAtHand()
    }
}

extension PreviewPace {
    fileprivate var word: LocalizedStringResource {
        switch self {
        case .steady: .previewsSteady
        case .sparing: .previewsSparing
        case .off: .previewsOff
        }
    }
}

struct ScreenOnScreen: View {
    @AppStorage(Preference.keepsScreenOn) private var keepsScreenOn = true

    var body: some View {
        ScreenLayout {
            Headline(title: Text(.screenTitle), why: Text(.screenWhy))
            RowGroup {
                ChoiceRow(title: Text(.screenKeepOn), isChosen: keepsScreenOn) { keepsScreenOn = true }
                ChoiceRow(title: Text(.screenAsPhone), isChosen: !keepsScreenOn) { keepsScreenOn = false }
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .sensoryFeedback(.selection, trigger: keepsScreenOn)
        .privateAtHand()
    }
}

struct AboutScreen: View {
    private let version = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""

    var body: some View {
        ScreenLayout {
            Headline(title: Text(verbatim: "Freewheel"), why: Text(.aboutWhy))
            RowGroup {
                RowLabel(symbol: "number", title: Text(.version), value: Text(version), end: .none)
                Link(destination: URL(string: "https://github.com/voila-voila-dev/freewheel")!) {
                    RowLabel(symbol: "chevron.left.forwardslash.chevron.right", title: Text(.sourceCode))
                }
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}
