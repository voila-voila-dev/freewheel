import ControlRoom
import StudioDomain
import SwiftUI

struct RecordingListScreen: View {
    let boxID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ScrollView {
            // There may be hundreds of them.
            LazyVStack(spacing: 0) {
                let recordings = store.room.box(boxID)?.upload?.recordings ?? []
                ForEach(recordings) { recording in
                    if recording.id != recordings.first?.id {
                        Palette.border.frame(height: 1).padding(.leading, Space.lg)
                    }
                    NavigationLink(value: RecordingsRoute.recording(recording.id, box: boxID)) {
                        RowLabel(
                            symbol: "film", title: Text(recording.title), value: Text(recording.word),
                            valueTone: recording.tone)
                    }
                }
            }
            .cardSurface()
            .padding(Space.lg)
        }
        .buttonStyle(.plain)
        .background(Palette.background)
        .navigationTitle(Text(.allRecordings))
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}

/// Where one recording is.
struct RecordingScreen: View {
    let recordingID: String
    let boxID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        if let recording = store.room.box(boxID)?.upload?.recordings.first(where: { $0.id == recordingID }) {
            ScreenLayout {
                StatusBadge(label: recording.word, tone: recording.tone)
                Headline(title: Text(recording.title), why: Text(recording.explanation))
                RowGroup {
                    RowLabel(symbol: "scalemass", title: Text(.size), value: Text(Amount.size(recording.bytes)), end: .none)
                    RowLabel(
                        symbol: "checkmark.shield", title: Text(.onServer), value: Text(Amount.size(recording.safeBytes)),
                        end: .none)
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .privateAtHand()
        }
    }
}

extension Recording {
    /// Its name without what only a computer needs.
    fileprivate var title: String { name.hasSuffix(".fwr") ? String(name.dropLast(4)) : name }

    fileprivate var word: LocalizedStringResource {
        isUnreadable ? .unreadable : isSafe ? .safe : safeBytes > 0 ? .uploading : .toSend
    }

    fileprivate var tone: Tone {
        isUnreadable ? .danger : isSafe ? .success : .neutral
    }

    fileprivate var explanation: LocalizedStringResource {
        isUnreadable ? .unreadableWhy : isSafe ? .safeWhy : .toSendWhy
    }
}

/// When the box was last heard. Never where it is: the server does not say.
struct BoxNewsScreen: View {
    let boxID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        if let box = store.room.box(boxID), let nowMs = store.room.server?.nowMs {
            ScreenLayout {
                RowGroup {
                    RowLabel(
                        symbol: "clock", title: Text(.lastNews),
                        value: Text(.ago(span: Amount.ago(box.lastNewsMs, nowMs: nowMs))), end: .none)
                    RowLabel(
                        symbol: "location", title: Text(.lastPosition),
                        value: Text(box.lastPositionMs.map { .ago(span: Amount.ago($0, nowMs: nowMs)) } ?? .noneYet),
                        end: .none)
                    if let upload = box.upload {
                        RowLabel(
                            symbol: "wifi", title: Text(.toServer),
                            value: Text(upload.connection == .connected ? .connected : .notConnected), end: .none)
                        RowLabel(
                            symbol: "speedometer", title: Text(.rate), value: Text(Amount.rate(bps: upload.rateBps)), end: .none)
                    }
                }
            }
            .navigationTitle(Text(.boxNamed(box: box.box)))
            .navigationBarTitleDisplayMode(.inline)
            .privateAtHand()
        }
    }
}

struct DiskScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ScreenLayout {
            Headline(
                title: Text(.freeOnServer(size: Amount.size(store.room.server?.freeBytes ?? 0))), why: Text(.diskWhy))
        }
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}
