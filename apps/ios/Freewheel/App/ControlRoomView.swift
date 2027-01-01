import ControlRoom
import StudioDomain
import SwiftUI

/// The three parts of the app, for one server.
struct ControlRoomView: View {
    @State private var store: ControlRoomStore
    @State private var navigation = Navigation()
    @Environment(\.scenePhase) private var phase
    @AppStorage(Preference.keepsScreenOn) private var keepsScreenOn = true

    init(store: @autoclosure @escaping () -> ControlRoomStore) {
        _store = State(wrappedValue: store())
    }

    var body: some View {
        TabView(selection: $navigation.part) {
            Tab(value: Navigation.Part.live) {
                NavigationStack(path: $navigation.live) {
                    LiveScreen().navigationDestination(for: LiveRoute.self) { LiveDestination(route: $0) }
                }
            } label: {
                Label(.live, systemImage: "dot.radiowaves.left.and.right")
            }
            Tab(value: Navigation.Part.recordings) {
                NavigationStack {
                    RecordingsScreen()
                        .navigationDestination(for: RecordingsRoute.self) { RecordingsDestination(route: $0) }
                }
            } label: {
                Label(.recordings, systemImage: "film.stack")
            }
            Tab(value: Navigation.Part.settings) {
                NavigationStack {
                    SettingsScreen().navigationDestination(for: SettingsRoute.self) { SettingsDestination(route: $0) }
                }
            } label: {
                Label(.settings, systemImage: "gearshape")
            }
        }
        .environment(store)
        .environment(navigation)
        .alert(
            Text(.notDone), isPresented: $store.problem.isPresent, presenting: store.problem,
            actions: { _ in Button(.understood) {} },
            message: { $0.words }
        )
        .sensoryFeedback(.error, trigger: store.problem) { $1 != nil }
        // Out of sight, the app costs nothing: neither battery nor mobile data.
        .task(id: phase == .background) {
            if phase != .background { await store.follow() }
        }
        .onChange(of: keepsScreenOn && store.room.stage.isOnAir, initial: true) { _, staysOn in
            UIApplication.shared.isIdleTimerDisabled = staysOn
        }
        .onDisappear { UIApplication.shared.isIdleTimerDisabled = false }
    }
}

extension CommandProblem {
    fileprivate var words: Text {
        switch self {
        case .refused(let reason): Text(.studioRefused(reason: reason))
        case .notHeard: Text(.notHeard)
        }
    }
}

extension Binding where Value == CommandProblem? {
    /// Whether there is something; `false` takes it away.
    fileprivate var isPresent: Binding<Bool> {
        Binding<Bool>(get: { wrappedValue != nil }, set: { if !$0 { wrappedValue = nil } })
    }
}
