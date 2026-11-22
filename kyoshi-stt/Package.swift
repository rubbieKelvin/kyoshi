// swift-tools-version:6.0
import PackageDescription

let package = Package(
    name: "kyoshi-stt",
    platforms: [.macOS("26.0")],
    targets: [
        .executableTarget(name: "kyoshi-stt", path: "Sources/kyoshi-stt")
    ],
    swiftLanguageModes: [.v5]
)
