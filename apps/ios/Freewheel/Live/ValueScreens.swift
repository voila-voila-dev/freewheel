import ControlRoom
import StudioDomain
import SwiftUI

enum HeldWords {
    /// What a value holds, as people read it.
    static func text(_ held: HeldValue?) -> Text {
        switch held {
        case .text(let text) where !text.isEmpty: Text(text)
        case .number(let number): Text(number, format: .number)
        case .text, .nothing, nil: Text(.nothingShown)
        }
    }
}

/// What can be written on screen.
struct ValuesScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ScreenLayout {
            RowGroup {
                ForEach(store.room.valuesByHand) { slot in
                    NavigationLink(value: LiveRoute.value(slot.id)) {
                        RowLabel(
                            symbol: slot.kind == .number ? "number" : "textformat", title: Text(slot.name),
                            value: HeldWords.text(store.room.studio?.state.values[slot.id]))
                    }
                }
            }
        }
        .buttonStyle(.plain)
        .navigationTitle(Text(.onScreenText))
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}

/// Changes one of them.
struct ValueScreen: View {
    let valueID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        if let slot = store.room.valuesByHand.first(where: { $0.id == valueID }) {
            switch store.room.studio?.state.values[valueID] {
            case .number(let number) where slot.kind == .number: NumberEditor(slot: slot, shown: number)
            case .text(let text): TextEditor(slot: slot, shown: text)
            default: TextEditor(slot: slot, shown: "")
            }
        }
    }
}

private struct TextEditor: View {
    let slot: ValueSlot
    let shown: String

    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation
    @State private var written = ""
    @FocusState private var isWriting: Bool

    var body: some View {
        ScreenLayout {
            Headline(title: Text(slot.name), why: Text(.textWhy))
            TextInput(label: .yourText, text: $written).focused($isWriting)
            if !shown.isEmpty {
                RowGroup { RowLabel(symbol: "tv", title: Text(shown), value: Text(.onScreenNow), end: .none) }
            }
        } actions: {
            let text = written.trimmingCharacters(in: .whitespacesAndNewlines)
            button(.showOnScreen, .solid, .text(text), .textIsShown).disabled(text.isEmpty || text == shown)
            if !shown.isEmpty {
                button(.clearScreen, .outline, .text(""), .textIsGone)
            }
        }
        .flowScreen()
        .onAppear { isWriting = shown.isEmpty }
    }

    private func button(
        _ label: LocalizedStringResource, _ emphasis: ActionButton.Emphasis, _ held: HeldValue,
        _ said: LocalizedStringResource
    ) -> some View {
        let command = StudioCommand.set(value: slot.id, to: held)
        return ActionButton(label: label, emphasis: emphasis, isBusy: store.asked.contains(command)) {
            isWriting = false
            Task {
                if await store.ask(command) { navigation.goToLive(saying: said) }
            }
        }
    }
}

private struct NumberEditor: View {
    let slot: ValueSlot
    let shown: Double

    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation
    @State private var change = 0.0

    var body: some View {
        let number = shown + change
        let command = StudioCommand.set(value: slot.id, to: .number(number))
        ScreenLayout {
            Headline(title: Text(slot.name), why: Text(.numberWhy))
            HStack {
                round("minus", .oneLess) { change -= 1 }
                Text(number, format: .number)
                    .font(.system(size: 56, weight: .bold).monospacedDigit())
                    .minimumScaleFactor(0.4)
                    .lineLimit(1)
                    .contentTransition(.numericText())
                    .frame(maxWidth: .infinity)
                round("plus", .oneMore) { change += 1 }
            }
            .animation(.snappy, value: change)
            .sensoryFeedback(.selection, trigger: change)
        } actions: {
            ActionButton(label: .showOnScreen, isBusy: store.asked.contains(command)) {
                Task {
                    if await store.ask(command) { navigation.goToLive(saying: .numberIsShown) }
                }
            }
            .disabled(change == 0)
        }
        .flowScreen()
    }

    private func round(_ symbol: String, _ label: LocalizedStringResource, act: @escaping () -> Void) -> some View {
        Button(action: act) {
            Image(systemName: symbol)
                .font(.title2.bold())
                .foregroundStyle(Palette.foreground)
                .frame(width: 72, height: 72)
                .background(Palette.muted, in: .circle)
        }
        .accessibilityLabel(Text(label))
    }
}
