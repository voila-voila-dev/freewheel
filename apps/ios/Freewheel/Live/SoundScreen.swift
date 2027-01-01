import ControlRoom
import StudioDomain
import SwiftUI

/// Cuts the sound of every output, or gives it back.
struct SoundScreen: View {
    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    var body: some View {
        let isMuted = store.room.studio?.state.outputs.contains(where: \.isMuted) ?? false
        let command = StudioCommand.mute(output: nil, isMuted: !isMuted)
        ScreenLayout {
            IconTile(symbol: isMuted ? "speaker.slash.fill" : "speaker.wave.2.fill", tone: isMuted ? .warning : .neutral)
            Headline(title: Text(isMuted ? .mutedTitle : .soundTitle), why: Text(isMuted ? .mutedWhy : .soundWhy))
        } actions: {
            ActionButton(label: isMuted ? .giveSoundBack : .cutSound, isBusy: store.asked.contains(command)) {
                Task {
                    if await store.ask(command) { navigation.goToLive(saying: isMuted ? .soundIsBack : .soundIsCut) }
                }
            }
        }
        .flowScreen()
    }
}
