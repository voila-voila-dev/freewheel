import ControlRoom
import StudioDomain
import SwiftUI

extension EventKind {
    /// The first thing it asks, or the button that sends it.
    var firstRoute: LiveRoute { route(step: 0, said: [:]) }

    func route(step: Int, said: [String: HeldValue]) -> LiveRoute {
        step < details.count
            ? .eventDetail(event: id, step: step, said: said) : .eventSend(event: id, said: said)
    }
}

/// What can happen.
struct EventsScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ScreenLayout {
            RowGroup {
                ForEach(store.room.show?.events ?? []) { event in
                    NavigationLink(value: event.firstRoute) {
                        RowLabel(symbol: "sparkles", title: Text(event.name))
                    }
                }
            }
        }
        .buttonStyle(.plain)
        .navigationTitle(Text(.whatHappens))
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}

/// One thing to say of it: an entry of a list, a text or a number.
struct EventDetailScreen: View {
    let eventID: String
    let step: Int
    let said: [String: HeldValue]

    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation
    @State private var held: HeldValue?
    @State private var written = ""

    var body: some View {
        if let show = store.room.show, let event = show.events.first(where: { $0.id == eventID }) {
            let detail = event.details[step]
            let slot = show.values.first { $0.id == detail.value }
            ScreenLayout {
                StepProgress(step: step + 1, total: event.details.count + 1)
                Headline(title: Text(slot?.name ?? detail.value), why: Text(event.name))
                if let list = show.lists.first(where: { $0.id == detail.list }) {
                    RowGroup {
                        ForEach(list.entries) { entry in
                            ChoiceRow(title: Text(entry.name), isChosen: held == .text(entry.id)) {
                                held = .text(entry.id)
                            }
                        }
                    }
                } else {
                    TextInput(label: .yourText, text: $written)
                        .keyboardType(slot?.kind == .number ? .numbersAndPunctuation : .default)
                        .onChange(of: written) { held = read(written, as: slot?.kind) }
                }
            } actions: {
                ActionButton(label: .carryOn) {
                    guard let held else { return }
                    let said = said.merging([detail.value: held]) { $1 }
                    navigation.live.append(event.route(step: step + 1, said: said))
                }
                .disabled(held == nil)
            }
            .flowScreen()
        }
    }

    private func read(_ text: String, as kind: ValueSlot.Kind?) -> HeldValue? {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard kind == .number else { return trimmed.isEmpty ? nil : .text(trimmed) }
        return (try? Double(trimmed, format: .number)).map { .number($0) }
    }
}

/// Everything said, and go.
struct EventSendScreen: View {
    let eventID: String
    let said: [String: HeldValue]

    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    var body: some View {
        if let show = store.room.show, let event = show.events.first(where: { $0.id == eventID }) {
            let command = StudioCommand.event(eventID, said: said)
            ScreenLayout {
                if !event.details.isEmpty {
                    StepProgress(step: event.details.count + 1, total: event.details.count + 1)
                }
                Headline(title: Text(event.name), why: Text(.eventWhy))
                RowGroup {
                    ForEach(event.details, id: \.self) { detail in
                        RowLabel(
                            title: Text(show.values.first { $0.id == detail.value }?.name ?? detail.value),
                            value: words(of: detail, in: show), end: .none)
                    }
                }
            } actions: {
                ActionButton(label: .sendEvent, isBusy: store.asked.contains(command)) {
                    Task {
                        if await store.ask(command) { navigation.goToLive(saying: .eventSent(event: event.name)) }
                    }
                }
            }
            .flowScreen()
        }
    }

    private func words(of detail: EventKind.Detail, in show: Show) -> Text {
        let held = said[detail.value]
        let entries = show.lists.first { $0.id == detail.list }?.entries ?? []
        return entries.first { .text($0.id) == held }.map { Text($0.name) } ?? HeldWords.text(held)
    }
}
