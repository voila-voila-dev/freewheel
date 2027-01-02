/// A scene people can put on an output.
public struct SceneChoice: Hashable, Identifiable, Sendable {
    public enum Place: Sendable {
        case shown
        /// Chosen, and back once what is on air ends.
        case next
        case other
    }

    public let scene: Scene
    public let place: Place

    public var id: String { scene.id }
}

extension Room {
    /// The scenes drawn for an output's size, without the private ones: they have their own button.
    public func sceneChoices(for outputID: String) -> [SceneChoice] {
        guard let show, let output = show.outputs.first(where: { $0.id == outputID }),
            let news = news(of: outputID)
        else { return [] }
        let hidden = show.outputs.compactMap { output in
            if case .own(_, _, let hidden) = output.scenes { hidden } else { nil }
        }
        return show.scenes
            .filter { $0.width == output.width && $0.height == output.height && !hidden.contains($0.id) }
            .map { scene in
                let place: SceneChoice.Place =
                    scene.id == news.shown ? .shown : scene.id == news.chosen ? .next : .other
                return SceneChoice(scene: scene, place: place)
            }
    }

    public func news(of outputID: String) -> OutputNews? {
        studio?.state.outputs.first { $0.id == outputID }
    }

    public func sceneName(_ sceneID: String) -> String {
        show?.scenes.first { $0.id == sceneID }?.name ?? sceneID
    }

    /// The values people change by hand. A file is not chosen from a phone.
    public var valuesByHand: [ValueSlot] {
        show?.values.filter { $0.byHand && $0.kind != .file } ?? []
    }

    /// How much one camera sends now, every way in together.
    public func rateBps(of camera: Camera) -> Double {
        studio?.figures.inputs.filter { camera.inputs.contains($0.id) }.reduce(0) { $0 + $1.bps } ?? 0
    }
}
