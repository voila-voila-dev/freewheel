import ControlRoom
import StudioDomain
import SwiftUI

struct CamerasScreen: View {
    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        ScreenLayout {
            RowGroup {
                ForEach(store.room.show?.cameras ?? []) { camera in
                    let isHere = store.room.studio?.state.cameras.first { $0.id == camera.id }?.through != nil
                    NavigationLink(value: LiveRoute.camera(camera.id)) {
                        RowLabel(
                            symbol: "video", title: Text(camera.name),
                            value: Text(isHere ? .cameraHere : .cameraNotHere), valueTone: isHere ? .success : .warning)
                    }
                }
            }
        }
        .buttonStyle(.plain)
        .navigationTitle(Text(.cameras))
        .navigationBarTitleDisplayMode(.inline)
        .privateAtHand()
    }
}

/// What one camera sees and sends.
struct CameraScreen: View {
    let cameraID: String

    @Environment(ControlRoomStore.self) private var store

    var body: some View {
        if let camera = store.room.show?.cameras.first(where: { $0.id == cameraID }) {
            let through = store.room.studio?.state.cameras.first { $0.id == cameraID }?.through
            ScreenLayout {
                StatusBadge(label: through == nil ? .cameraNotHere : .cameraHere, tone: through == nil ? .warning : .success)
                PreviewPicture(name: .camera(cameraID))
                RowGroup {
                    RowLabel(
                        symbol: "arrow.down.right.circle", title: Text(.wayIn), value: Text(through ?? "–"), end: .none)
                    RowLabel(
                        symbol: "speedometer", title: Text(.rate),
                        value: Text(Amount.rate(bps: store.room.rateBps(of: camera))), end: .none)
                }
            }
            .navigationTitle(Text(camera.name))
            .navigationBarTitleDisplayMode(.inline)
            .privateAtHand()
        }
    }
}
