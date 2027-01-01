// swift-tools-version: 6.2
import PackageDescription

/// What the app knows and does without a screen: tested on a Mac, in seconds.
let package = Package(
    name: "FreewheelKit",
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [.library(name: "FreewheelKit", targets: ["StudioDomain", "ControlRoom"])],
    targets: [
        .target(name: "StudioDomain"),
        .target(name: "ControlRoom", dependencies: ["StudioDomain"]),
        .testTarget(name: "StudioDomainTests", dependencies: ["StudioDomain"]),
        .testTarget(name: "ControlRoomTests", dependencies: ["ControlRoom", "StudioDomain"]),
    ],
    swiftLanguageModes: [.v6]
)
