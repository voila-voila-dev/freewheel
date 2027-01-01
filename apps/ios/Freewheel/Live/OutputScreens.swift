import ControlRoom
import StudioDomain
import SwiftUI

/// Every place the studio sends a picture to, when there are several.
struct OutputsScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ScreenLayout {
            RowGroup {
                ForEach(store.room.show?.outputs ?? []) { output in
                    NavigationLink(value: LiveRoute.output(output.id)) {
                        RowLabel(
                            symbol: "tv", title: Text(output.name),
                            value: store.room.news(of: output.id).map { Text(store.room.sceneName($0.shown)) })
                    }
                }
            }
        }
        .buttonStyle(.plain)
        .navigationTitle(Text(.outputs))
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}

struct OutputScreen: View {
    let outputID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        if let output = store.room.show?.outputs.first(where: { $0.id == outputID }) {
            ScreenLayout {
                PreviewPicture(name: .output(output.id), width: output.width, height: output.height)
                switch output.scenes {
                case .sameAs(let other):
                    let name = store.room.show?.outputs.first { $0.id == other }?.name ?? other
                    Banner(symbol: "rectangle.on.rectangle", text: Text(.sameAsAnother(output: name)))
                case .own:
                    if store.room.stage.isOnAir, let news = store.room.news(of: output.id) {
                        RowGroup {
                            NavigationLink(value: LiveRoute.scenes(output: output.id)) {
                                RowLabel(
                                    symbol: "rectangle.on.rectangle", title: Text(.scene),
                                    value: Text(store.room.sceneName(news.chosen ?? news.shown)))
                            }
                        }
                    }
                }
            }
            .buttonStyle(.plain)
            .navigationTitle(Text(output.name))
            .navigationBarTitleDisplayMode(.inline)
            .privateAtHand()
        }
    }
}
