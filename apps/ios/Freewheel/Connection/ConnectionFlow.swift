import ControlRoom
import SwiftUI

enum ConnectionRoute: Hashable {
    case address
    case check(ServerAddress)
    case done(ServerAddress)
}

/// From an app that knows nothing to the live: an address, a try, done.
struct ConnectionFlow: View {
    let keep: (ServerAddress) -> Void

    @State private var path: [ConnectionRoute] = []

    var body: some View {
        NavigationStack(path: $path) {
            WelcomeScreen { path = [.address] }
                .navigationDestination(for: ConnectionRoute.self) { route in
                    switch route {
                    case .address: AddressScreen { path.append(.check($0)) }
                    case .check(let address): CheckScreen(address: address) { path.append(.done(address)) }
                    case .done(let address): ConnectedScreen { keep(address) }
                    }
                }
        }
    }
}

private struct WelcomeScreen: View {
    let goOn: () -> Void

    var body: some View {
        ScreenLayout {
            Image(systemName: "dot.radiowaves.left.and.right")
                .font(.system(size: 44, weight: .semibold))
                .frame(width: 96, height: 96)
                .background(Palette.muted, in: .rect(cornerRadius: Radius.surface))
                .padding(.top, 64)
                .accessibilityHidden(true)
            Headline(title: Text(.welcomeTitle), why: Text(.welcomeWhy))
        } actions: {
            ActionButton(label: .connectToServer, act: goOn)
        }
    }
}
