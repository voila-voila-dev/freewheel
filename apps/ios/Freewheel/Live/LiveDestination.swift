import SwiftUI

/// The screen of each route.
struct LiveDestination: View {
    let route: LiveRoute

    var body: some View {
        switch route {
        case .startCamera: StartCameraScreen()
        case .startPlatforms: StartPlatformsScreen()
        case .startConfirm: StartConfirmScreen()
        case .started: StartedScreen()
        case .returnOnAir: ReturnOnAirScreen()
        case .stop: StopScreen()
        case .stopped(let liveMs): StoppedScreen(liveMs: liveMs)
        case .outputs: OutputsScreen()
        case .output(let id): OutputScreen(outputID: id)
        case .scenes(let output): ScenesScreen(outputID: output)
        case .scene(let scene, let output): SceneScreen(sceneID: scene, outputID: output)
        case .hold(let output): HoldScreen(outputID: output)
        case .values: ValuesScreen()
        case .value(let id): ValueScreen(valueID: id)
        case .events: EventsScreen()
        case .eventDetail(let event, let step, let said): EventDetailScreen(eventID: event, step: step, said: said)
        case .eventSend(let event, let said): EventSendScreen(eventID: event, said: said)
        case .sound: SoundScreen()
        case .cameras: CamerasScreen()
        case .camera(let id): CameraScreen(cameraID: id)
        case .platforms: PlatformsScreen()
        case .platform(let id): PlatformScreen(platformID: id)
        }
    }
}
