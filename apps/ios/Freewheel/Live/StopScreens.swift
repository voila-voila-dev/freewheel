import ControlRoom
import StudioDomain
import SwiftUI

/// Ends the live for everybody.
struct StopScreen: View {
    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    var body: some View {
        ScreenLayout {
            Headline(title: Text(.stopTitle), why: Text(.stopWhy))
            RowGroup {
                ForEach(store.room.studio?.state.platforms ?? []) {
                    RowLabel(
                        symbol: "antenna.radiowaves.left.and.right", title: Text($0.name), value: Text($0.state.word),
                        valueTone: $0.state.tone, end: .none)
                }
            }
        } actions: {
            ActionButton(label: .stopLive, tone: .danger, isBusy: store.asked.contains(.stop)) {
                let liveMs = store.room.studio?.figures.liveMs ?? 0
                Task {
                    if await store.ask(.stop) { navigation.live = [.stopped(liveMs: liveMs)] }
                }
            }
        }
        .flowScreen()
    }
}

struct StoppedScreen: View {
    let liveMs: Double

    @Environment(Navigation.self) private var navigation

    var body: some View {
        DoneLayout(
            title: Text(.stoppedTitle), next: Text(.stoppedNext(span: Amount.span(seconds: liveMs / 1000))),
            label: .backToLive
        ) { navigation.goToLive() }
    }
}
