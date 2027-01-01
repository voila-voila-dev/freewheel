import ControlRoom
import StudioDomain
import SwiftUI

/// Before the camera is seen again: what it sees now.
struct ReturnOnAirScreen: View {
    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    var body: some View {
        ScreenLayout {
            Headline(title: Text(.returnTitle), why: Text(.returnWhy))
            ForEach(store.room.show?.cameras ?? []) { PreviewPicture(name: .camera($0.id)) }
        } actions: {
            ActionButton(label: .showCamera, isBusy: store.asked.contains(ControlRoomStore.show)) {
                Task {
                    if await store.ask(ControlRoomStore.show) { navigation.goToLive(saying: .cameraIsShown) }
                }
            }
        }
        .flowScreen()
    }
}
