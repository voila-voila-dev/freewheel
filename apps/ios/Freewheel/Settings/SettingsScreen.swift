import ControlRoom
import SwiftUI

enum SettingsRoute: Hashable {
    case server, previews, screen, about
}

struct SettingsDestination: View {
    let route: SettingsRoute

    var body: some View {
        switch route {
        case .server: ServerScreen()
        case .previews: PreviewPaceScreen()
        case .screen: ScreenOnScreen()
        case .about: AboutScreen()
        }
    }
}

struct SettingsScreen: View {
    @Environment(\.openURL) private var open

    var body: some View {
        ScreenLayout {
            RowGroup {
                row(.server, "server.rack", .server)
                row(.previews, "photo", .previews)
                row(.screen, "sun.max", .screenStaysOn)
                Button {
                    URL(string: UIApplication.openSettingsURLString).map { open($0) }
                } label: {
                    RowLabel(symbol: "globe", title: Text(.language))
                }
            }
            RowGroup { row(.about, "info.circle", .about) }
        }
        .buttonStyle(.plain)
        .navigationTitle(Text(.settings))
        .privateAtHand()
    }

    private func row(_ route: SettingsRoute, _ symbol: String, _ title: LocalizedStringResource) -> some View {
        NavigationLink(value: route) { RowLabel(symbol: symbol, title: Text(title)) }
            .accessibilityIdentifier(title.key)
    }
}
