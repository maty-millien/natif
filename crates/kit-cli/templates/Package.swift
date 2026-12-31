// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Components",
    platforms: [.iOS("26.0")],
    products: [.library(name: "Components", type: .dynamic, targets: ["Components"])],
    dependencies: [{{packages}}],
    targets: [.target(name: "Components", dependencies: [{{products}}], path: "Sources")]
)
