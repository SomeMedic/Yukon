// swift-tools-version:5.9
import PackageDescription

let package = Package(
  name: "YukonSyncCore",
  platforms: [.macOS(.v14), .iOS(.v17)],
  products: [
    .library(name: "YukonSyncCore", targets: ["YukonSyncCore"]),
    .library(name: "YukonCoreRS", targets: ["YukonCoreRS"]),
    .executable(name: "legacy-migration", targets: ["LegacyMigrationTool"]),
  ],
  targets: [
    .binaryTarget(name: "YukonCoreRS", path: "ios/Frameworks/YukonCoreRS.xcframework"),
    .target(name: "YukonSyncCore", dependencies: ["YukonCoreRS"], path: "ios/Core"),
    .executableTarget(name: "LegacyMigrationTool", dependencies: ["YukonSyncCore"], path: "tools/legacy-migration"),
    .testTarget(name: "YukonSyncCoreTests", dependencies: ["YukonSyncCore"], path: "tests", exclude: ["fixtures"]),
  ]
)
