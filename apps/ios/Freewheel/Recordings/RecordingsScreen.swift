import ControlRoom
import StudioDomain
import SwiftUI

enum RecordingsRoute: Hashable {
    case box(String)
    case list(box: String)
    case recording(String, box: String)
    case news(box: String)
    case disk
}

struct RecordingsDestination: View {
    let route: RecordingsRoute

    var body: some View {
        switch route {
        case .box(let id): BoxScreen(boxID: id)
        case .list(let box): RecordingListScreen(boxID: box)
        case .recording(let id, let box): RecordingScreen(recordingID: id, boxID: box)
        case .news(let box): BoxNewsScreen(boxID: box)
        case .disk: DiskScreen()
        }
    }
}

/// The recordings of the box, or the boxes when there are several.
struct RecordingsScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        let boxes = store.room.server?.boxes ?? []
        ScreenLayout {
            if boxes.isEmpty {
                EmptyNote(symbol: "film.stack", title: Text(.noRecordings), why: Text(.noRecordingsWhy))
            } else if boxes.count == 1, let box = boxes.first {
                BoxSummary(box: box)
            } else {
                RowGroup {
                    ForEach(boxes) { box in
                        NavigationLink(value: RecordingsRoute.box(box.id)) {
                            RowLabel(symbol: "shippingbox", title: Text(.boxNamed(box: box.box)), value: box.upload.map { $0.count })
                        }
                    }
                }
            }
            if store.room.server != nil {
                RowGroup {
                    NavigationLink(value: RecordingsRoute.disk) { RowLabel(symbol: "internaldrive", title: Text(.serverDisk)) }
                }
            }
        }
        .buttonStyle(.plain)
        .navigationTitle(Text(.recordings))
        .privateAtHand()
    }
}

private struct BoxScreen: View {
    let boxID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        if let box = store.room.box(boxID) {
            ScreenLayout { BoxSummary(box: box) }
                .buttonStyle(.plain)
                .navigationTitle(Text(.boxNamed(box: box.box)))
                .navigationBarTitleDisplayMode(.inline)
                .privateAtHand()
        }
    }
}

extension Room {
    func box(_ id: String) -> BoxNews? {
        server?.boxes.first { $0.id == id }
    }
}

extension UploadStatus {
    fileprivate var count: Text { Text(.someOf(count: safeRecordings, total: totalRecordings)) }
}

/// How many are safe, and how long until all are.
private struct BoxSummary: View {
    let box: BoxNews

    var body: some View {
        if let upload = box.upload {
            VStack(alignment: .leading, spacing: Space.md) {
                StatusBadge(label: upload.word, tone: upload.tone)
                Text(.safeCount(count: upload.safeRecordings, total: upload.totalRecordings)).font(.title.bold())
                ProgressView(value: Double(upload.safeBytes), total: Double(max(upload.totalBytes, 1)))
                    .tint(Tone.success.solid)
                    .accessibilityHidden(true)
                if upload.safeBytes < upload.totalBytes {
                    left(upload).font(.subheadline).foregroundStyle(Palette.mutedForeground)
                }
            }
            RowGroup {
                if !upload.recordings.isEmpty {
                    NavigationLink(value: RecordingsRoute.list(box: box.id)) {
                        RowLabel(symbol: "film", title: Text(.allRecordings), value: Text(upload.recordings.count, format: .number))
                    }
                    .accessibilityIdentifier("allRecordings")
                }
                newsRow
            }
        } else {
            EmptyNote(symbol: "film.stack", title: Text(.noRecordings), why: Text(.noRecordingsWhy))
            RowGroup { newsRow }
        }
    }

    private var newsRow: some View {
        NavigationLink(value: RecordingsRoute.news(box: box.id)) {
            RowLabel(symbol: "shippingbox", title: Text(.box))
        }
    }

    private func left(_ upload: UploadStatus) -> Text {
        let size = Amount.size(upload.totalBytes - upload.safeBytes)
        guard let seconds = upload.remainingSeconds else { return Text(.stillToSend(size: size)) }
        return Text(.stillToSendAbout(size: size, span: Amount.span(seconds: seconds)))
    }
}

extension UploadStatus {
    fileprivate var word: LocalizedStringResource {
        switch progress {
        case .waiting: .uploadWaiting
        case .uploading: .uploading
        case .allSafe: .allSafe
        case .serverDiskFull: .uploadDiskFull
        case .serverRefuses: .uploadRefused
        }
    }

    fileprivate var tone: Tone {
        switch progress {
        case .waiting, .uploading: .neutral
        case .allSafe: .success
        case .serverDiskFull, .serverRefuses: .danger
        }
    }
}
