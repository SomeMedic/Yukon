// swift-tools-version:6.2
import PackageDescription

let strict: [SwiftSetting] = [
  .swiftLanguageMode(.v6),
  .defaultIsolation(MainActor.self),
  .enableUpcomingFeature("NonisolatedNonsendingByDefault"),
  .enableUpcomingFeature("InferIsolatedConformances"),
  .enableUpcomingFeature("MemberImportVisibility"),
  .enableUpcomingFeature("ExistentialAny"),
  .treatAllWarnings(as: .error),
]

let ui = ["YukonDesign", "YukonShell", "YukonSystem", "YukonWeb", "YukonDeck", "YukonLibrary", "YukonSettings", "YukonOnboarding"]

let package = Package(
  name: "YukonRuntime",
  platforms: [.iOS("26.0")],
  products: [.library(name: "YukonRuntime", targets: ["YukonRuntime"])],
  dependencies: [
    .package(path: "../YukonUI"),
    .package(path: "../../../packages/mobile-core"),
  ],
  targets: [
    .target(
      name: "YukonRuntime",
      dependencies: ui.map { .product(name: $0, package: "YukonUI") } + [.product(name: "YukonCoreKit", package: "mobile-core")],
      swiftSettings: strict
    ),
    .testTarget(
      name: "YukonRuntimeTests",
      dependencies: ["YukonRuntime", .product(name: "YukonCoreKit", package: "mobile-core"), .product(name: "YukonTestSupport", package: "YukonUI")] + ui.map { .product(name: $0, package: "YukonUI") },
      swiftSettings: strict
    ),
  ]
)
