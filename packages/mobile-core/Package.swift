// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "YukonMobileCore",
    platforms: [.iOS(.v18), .macOS(.v15)],
    products: [
        .library(name: "YukonCoreKit", targets: ["YukonCoreKit"]),
    ],
    targets: [
        .binaryTarget(name: "YukonMobileFFI", path: "YukonMobileFFI.xcframework"),
        .target(
            name: "YukonMobile",
            dependencies: ["YukonMobileFFI"],
            path: "Sources/YukonMobile",
            swiftSettings: [.swiftLanguageMode(.v6)],
            linkerSettings: [.linkedFramework("Security")]
        ),
        .target(
            name: "YukonCoreKit",
            dependencies: ["YukonMobile"],
            path: "Sources/YukonCoreKit",
            swiftSettings: [.swiftLanguageMode(.v6)]
        ),
        .testTarget(
            name: "YukonCoreKitTests",
            dependencies: ["YukonCoreKit"],
            path: "Tests/YukonCoreKitTests",
            swiftSettings: [.swiftLanguageMode(.v6)]
        ),
    ]
)
