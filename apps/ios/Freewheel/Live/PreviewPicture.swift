import ControlRoom
import SwiftUI

/// A small picture of what an output or a camera shows, while somebody looks at it.
struct PreviewPicture: View {
    private static let triesAgainAfter = Duration.seconds(1)

    let name: PreviewName
    var width = 16
    var height = 9

    @Environment(ControlRoomStore.self) private var store
    @Environment(\.scenePhase) private var phase
    @AppStorage(Preference.previewPace) private var pace = PreviewPace.steady
    @State private var picture: UIImage?

    private struct Look: Hashable {
        let name: PreviewName
        let pace: PreviewPace
        let isSeen: Bool
    }

    var body: some View {
        Palette.muted
            .aspectRatio(CGFloat(width) / CGFloat(height), contentMode: .fit)
            .overlay {
                if let picture {
                    Image(uiImage: picture).resizable().scaledToFill()
                } else {
                    Label(pace == .off ? .previewOff : .noPicture, systemImage: "video.slash")
                        .font(.subheadline)
                        .foregroundStyle(Palette.mutedForeground)
                }
            }
            .clipShape(.rect(cornerRadius: Radius.surface))
            .accessibilityElement()
            .accessibilityLabel(Text(picture == nil ? .noPicture : .preview))
            .accessibilityIdentifier("preview")
            .task(id: Look(name: name, pace: pace, isSeen: phase == .active)) {
                if phase == .active { await look() }
            }
    }

    private func look() async {
        var last = 0
        if pace == .off { picture = nil }
        while !Task.isCancelled, pace != .off {
            do {
                guard let next = try await nextPreview(after: last) else {
                    picture = nil
                    continue
                }
                last = next.number
                picture = UIImage(data: Data(next.jpeg))
                if pace == .sparing { try await Task.sleep(for: PreviewPace.sparingEvery) }
            } catch {
                guard !Task.isCancelled else { return }
                // A server that comes back counts from one again.
                last = 0
                picture = nil
                try? await Task.sleep(for: Self.triesAgainAfter)
            }
        }
    }

    private func nextPreview(after number: Int) async throws -> PreviewImage? {
        let next = try await store.link.preview(of: name, after: number)
        // Nobody looked since the last one: this one was made then, the one after it is fresh.
        guard pace == .sparing, number > 0, let next else { return next }
        return try await store.link.preview(of: name, after: next.number)
    }
}
