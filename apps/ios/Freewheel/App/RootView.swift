import ControlRoom
import SwiftUI

/// The live, or the way to a server when none is known.
struct RootView: View {
    @AppStorage(Preference.server) private var server = ""

    var body: some View {
        Group {
            if let address = ServerAddress(typed: server) {
                ControlRoomView(store: ControlRoomStore(link: HTTPRoomLink(address)))
                    .id(address)
            } else {
                ConnectionFlow { server = $0.url.absoluteString }
            }
        }
        .tint(Palette.foreground)
    }
}
