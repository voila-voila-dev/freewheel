import ControlRoom
import StudioDomain
import SwiftUI

private let steps = 3

/// Step 1: the camera.
struct StartCameraScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        let cameras = store.room.show?.cameras ?? []
        let isHere = store.room.studio?.state.cameras.contains { $0.through != nil } ?? false
        ScreenLayout {
            StepProgress(step: 1, total: steps)
            Headline(
                title: Text(isHere ? .startCameraHere : .startCameraMissing),
                why: Text(isHere ? .startCameraHereWhy : .startCameraMissingWhy)
            )
            ForEach(cameras) { PreviewPicture(name: .camera($0.id)) }
        } actions: {
            NextButton(route: .startPlatforms)
        }
        .flowScreen()
    }
}

/// Step 2: where it goes.
struct StartPlatformsScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        let platforms = store.room.studio?.state.platforms ?? []
        ScreenLayout {
            StepProgress(step: 2, total: steps)
            Headline(
                title: Text(platforms.isEmpty ? .startNowhere : .startPlatformsTitle),
                why: Text(platforms.isEmpty ? .startNowhereWhy : .startPlatformsWhy)
            )
            RowGroup {
                ForEach(platforms) {
                    RowLabel(symbol: "antenna.radiowaves.left.and.right", title: Text($0.name), end: .check)
                }
            }
        } actions: {
            NextButton(route: .startConfirm)
        }
        .flowScreen()
    }
}

/// Step 3: go.
struct StartConfirmScreen: View {
    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    var body: some View {
        ScreenLayout {
            StepProgress(step: 3, total: steps)
            Headline(title: Text(.startConfirmTitle), why: Text(.startConfirmWhy))
            if let firstScene {
                RowGroup {
                    RowLabel(symbol: "rectangle.on.rectangle", title: Text(.firstScene), value: Text(firstScene), end: .none)
                }
            }
        } actions: {
            ActionButton(label: .startLive, tone: .danger, isBusy: store.asked.contains(.start)) {
                Task {
                    if await store.ask(.start) { navigation.live = [.started] }
                }
            }
        }
        .flowScreen()
    }

    private var firstScene: String? {
        guard case .own(let first, _, _) = store.room.show?.outputs.first?.scenes else { return nil }
        return store.room.sceneName(first)
    }
}

struct StartedScreen: View {
    @Environment(Navigation.self) private var navigation

    var body: some View {
        DoneLayout(title: Text(.startedTitle), next: Text(.startedNext), label: .seeLive) { navigation.goToLive() }
    }
}

private struct NextButton: View {
    let route: LiveRoute

    @Environment(Navigation.self) private var navigation

    var body: some View {
        ActionButton(label: .carryOn) { navigation.live.append(route) }
    }
}
