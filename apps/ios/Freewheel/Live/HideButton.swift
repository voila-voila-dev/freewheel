import ControlRoom
import StudioDomain
import SwiftUI

extension ControlRoomStore {
    /// *Private*, on every output at once.
    static let hide = StudioCommand.hide(output: nil, isPrivate: true)
    static let show = StudioCommand.hide(output: nil, isPrivate: false)
}

/// Hides the camera in one touch: the only action here that never asks anything first.
struct HideButton: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ActionButton(label: .goPrivate, isBusy: store.asked.contains(ControlRoomStore.hide)) {
            Task { await store.ask(ControlRoomStore.hide) }
        }
    }
}

extension View {
    /// Keeps *Private* one touch away on a screen that is about something else.
    func privateAtHand() -> some View {
        modifier(PrivateAtHand())
    }
}

private struct PrivateAtHand: ViewModifier {
    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    func body(content: Content) -> some View {
        content.toolbar {
            if store.room.stage == .live {
                ToolbarItem(placement: .primaryAction) {
                    Button(.goPrivate, systemImage: "eye.slash.fill") {
                        Task {
                            if await store.ask(ControlRoomStore.hide) { navigation.goToLive(saying: .cameraIsHidden) }
                        }
                    }
                    .accessibilityIdentifier("hideFromHere")
                }
            }
        }
    }
}
