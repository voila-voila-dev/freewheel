import ControlRoom
import StudioDomain
import SwiftUI

/// The scenes of an output.
struct ScenesScreen: View {
    let outputID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ScreenLayout {
            RowGroup {
                ForEach(store.room.sceneChoices(for: outputID)) { choice in
                    NavigationLink(value: LiveRoute.scene(choice.id, output: outputID)) {
                        RowLabel(
                            symbol: "rectangle.on.rectangle", title: Text(choice.scene.name),
                            value: choice.place.word.map { Text($0) },
                            valueTone: choice.place == .shown ? .danger : nil)
                    }
                }
            }
            RowGroup {
                NavigationLink(value: LiveRoute.hold(output: outputID)) {
                    let isHeld = store.room.news(of: outputID)?.isLocked ?? false
                    RowLabel(
                        symbol: isHeld ? "lock.fill" : "lock.open", title: Text(.holdScene),
                        value: isHeld ? Text(.held) : nil)
                }
                .accessibilityIdentifier("hold")
            }
        }
        .buttonStyle(.plain)
        .navigationTitle(Text(.scenes))
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}

/// Puts one scene on air.
struct SceneScreen: View {
    let sceneID: String
    let outputID: String

    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    var body: some View {
        let name = store.room.sceneName(sceneID)
        let isHidden = store.room.stage == .hidden
        let command = StudioCommand.choose(output: outputID, scene: sceneID)
        ScreenLayout {
            Headline(title: Text(name), why: Text(why(isHidden: isHidden)))
            OnAirNow(outputID: outputID)
        } actions: {
            if place == .other {
                ActionButton(label: isHidden ? .chooseForLater : .putOnAir, isBusy: store.asked.contains(command)) {
                    Task {
                        if await store.ask(command) { navigation.goToLive(saying: .sceneChosen(scene: name)) }
                    }
                }
            }
        }
        .flowScreen()
    }

    private var place: SceneChoice.Place? {
        store.room.sceneChoices(for: outputID).first { $0.id == sceneID }?.place
    }

    private func why(isHidden: Bool) -> LocalizedStringResource {
        switch place {
        case .shown: .sceneIsShown
        case .next: .sceneIsNext
        case .other, nil: isHidden ? .sceneAfterPrivate : .sceneAtOnce
        }
    }
}

/// What viewers see, before it is changed.
private struct OnAirNow: View {
    let outputID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        if let output = store.room.show?.outputs.first(where: { $0.id == outputID }) {
            VStack(alignment: .leading, spacing: Space.sm) {
                Text(.onAirNow).font(.subheadline.weight(.semibold))
                PreviewPicture(name: .output(outputID), width: output.width, height: output.height)
            }
        }
    }
}

extension SceneChoice.Place {
    fileprivate var word: LocalizedStringResource? {
        switch self {
        case .shown: .onAir
        case .next: .comesBack
        case .other: nil
        }
    }
}

/// Keeps the scene whatever happens, or lets events change it again.
struct HoldScreen: View {
    let outputID: String

    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    var body: some View {
        let isHeld = store.room.news(of: outputID)?.isLocked ?? false
        let command = StudioCommand.lock(output: outputID, isLocked: !isHeld)
        ScreenLayout {
            Headline(title: Text(isHeld ? .heldTitle : .holdTitle), why: Text(isHeld ? .heldWhy : .holdWhy))
            OnAirNow(outputID: outputID)
        } actions: {
            ActionButton(label: isHeld ? .letSceneChange : .holdScene, isBusy: store.asked.contains(command)) {
                Task {
                    if await store.ask(command) { navigation.goToLive(saying: isHeld ? .sceneLetGo : .sceneIsHeld) }
                }
            }
        }
        .flowScreen()
    }
}
