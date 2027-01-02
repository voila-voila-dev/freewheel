import ControlRoom
import StudioDomain
import SwiftUI

/// The live at a glance, and the one thing that matters most now: hide, come back, or start.
struct LiveScreen: View {
    @Environment(ControlRoomStore.self) private var store
    @Environment(Navigation.self) private var navigation

    var body: some View {
        let stage = store.room.stage
        ScreenLayout {
            LiveStatus()
            ForEach(store.room.notices, id: \.self) { NoticeLink(notice: $0) }
            if stage.canBeAsked, let output = store.room.show?.outputs.first {
                PreviewPicture(name: .output(output.id), width: output.width, height: output.height)
                LiveRows(output: output)
            }
        } actions: {
            switch stage {
            case .live: HideButton()
            case .hidden: ActionButton(label: .comeBackOnAir) { navigation.live = [.returnOnAir] }
            case .ready, .stopped: ActionButton(label: .startLive) { navigation.live = [.startCamera] }
            case .connecting, .lost, .studioSilent: EmptyView()
            }
        }
        .navigationTitle(Text(.live))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if stage.isOnAir {
                Menu {
                    Button(.stopLive, systemImage: "stop.fill", role: .destructive) { navigation.live = [.stop] }
                        .accessibilityIdentifier("stopLive")
                } label: {
                    Label(.moreActions, systemImage: "ellipsis")
                }
                .accessibilityIdentifier("moreActions")
            }
        }
        .overlay(alignment: .bottom) { SaidToast() }
    }
}

/// What is wrong, and the screen where it is seen to, if there is one.
private struct NoticeLink: View {
    let notice: Notice

    var body: some View {
        if let route = notice.route {
            NavigationLink(value: route) { notice.banner(leadsOn: true) }.buttonStyle(.plain)
        } else {
            notice.banner(leadsOn: false)
        }
    }
}

extension Notice {
    fileprivate var route: LiveRoute? {
        switch self {
        case .soundOff: .sound
        case .platformCut: .platforms
        case .cameraAway, .cameraMissing, .cameraByBackup: .cameras
        case .serverLost, .studioSilent, .studioLate, .diskFull, .diskLow: nil
        }
    }
}

/// On air since when, in one word and one colour.
private struct LiveStatus: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        HStack(spacing: Space.md) {
            switch store.room.stage {
            case .connecting: StatusBadge(label: .connecting)
            case .lost, .studioSilent: StatusBadge(label: .noNews, tone: .danger)
            case .ready: StatusBadge(label: .ready)
            case .stopped: StatusBadge(label: .stopped)
            case .hidden: StatusBadge(label: .hidden, tone: .warning, isSolid: true)
            case .live: StatusBadge(label: .onAir, tone: .danger, isSolid: true)
            }
            if store.room.stage.isOnAir, let liveMs = store.room.studio?.figures.liveMs {
                Text(.since(span: Amount.span(seconds: liveMs / 1000)))
                    .font(.subheadline.monospacedDigit())
                    .foregroundStyle(Palette.mutedForeground)
            }
        }
    }
}

/// What can be changed, each on its own screen.
private struct LiveRows: View {
    let output: Output

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        let room = store.room
        let news = room.news(of: output.id)
        RowGroup {
            if room.stage.isOnAir, let news {
                row(.scenes(output: output.id), "rectangle.on.rectangle", .scene, Text(room.sceneName(news.chosen ?? news.shown)))
            }
            textRow
            if room.stage.isOnAir, let events = room.show?.events, !events.isEmpty {
                row(.events, "sparkles", .whatHappens, nil)
            }
            if room.stage.isOnAir, let news {
                row(.sound, news.isMuted ? "speaker.slash.fill" : "speaker.wave.2.fill", .sound, Text(news.isMuted ? .soundIsOff : .soundIsOn))
            }
        }
        RowGroup {
            cameraRow
            platformRow
            if let outputs = room.show?.outputs, outputs.count > 1 {
                row(.outputs, "rectangle.3.group", .outputs, Text(outputs.count, format: .number))
            }
        }
    }

    /// With one text to write, its row leads straight to it.
    @ViewBuilder private var textRow: some View {
        let slots = store.room.valuesByHand
        if let slot = slots.first {
            row(
                slots.count == 1 ? .value(slot.id) : .values, "textformat", .onScreenText,
                slots.count == 1 ? HeldWords.text(store.room.studio?.state.values[slot.id]) : nil
            )
        }
    }

    @ViewBuilder private var cameraRow: some View {
        let cameras = store.room.studio?.state.cameras ?? []
        if let camera = cameras.first {
            let here = cameras.count { $0.through != nil }
            row(
                cameras.count == 1 ? .camera(camera.id) : .cameras, "video", cameras.count == 1 ? .camera : .cameras,
                cameras.count == 1 ? Text(here == 1 ? .cameraHere : .cameraNotHere) : Text(.someOf(count: here, total: cameras.count)),
                here < cameras.count ? .warning : nil
            )
        }
    }

    @ViewBuilder private var platformRow: some View {
        let platforms = store.room.studio?.state.platforms ?? []
        if !platforms.isEmpty {
            let accepted = platforms.count { $0.state == .accepted }
            row(
                .platforms, "antenna.radiowaves.left.and.right", .platforms,
                store.room.stage.isOnAir ? Text(.someOf(count: accepted, total: platforms.count)) : nil,
                platforms.contains { $0.state == .waiting } ? .danger : nil
            )
        }
    }

    private func row(
        _ route: LiveRoute, _ symbol: String, _ title: LocalizedStringResource, _ value: Text?, _ tone: Tone? = nil
    ) -> some View {
        NavigationLink(value: route) {
            RowLabel(symbol: symbol, title: Text(title), value: value, valueTone: tone)
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier(title.key)
    }
}
