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

let features = [
  "YukonBrowsing",
  "YukonDuo",
  "YukonWeb",
  "YukonSearch",
  "YukonStart",
  "YukonDeck",
  "YukonLibrary",
  "YukonPageMenu",
  "YukonSettings",
  "YukonOnboarding",
]

let phonon: Target.Dependency = .product(name: "ptts", package: "xn-ptts")

let featureDependencies: [String: [Target.Dependency]] = [
  "YukonBrowsing": ["YukonWeb"],
  "YukonOnboarding": ["YukonSystem"],
  "YukonDuo": ["YukonWeb"],
  "YukonWeb": ["YukonSystem", phonon],
]

let packageProducts: [Product] = (["YukonDesign", "YukonShell", "YukonSystem", "YukonIntegration", "YukonTestSupport"] + features).map { .library(name: $0, targets: [$0]) }

let coreTargets: [Target] = [
  .target(name: "YukonDesign", swiftSettings: strict),
  .target(name: "YukonShell", dependencies: ["YukonDesign"], swiftSettings: strict),
  .target(name: "YukonSystem", dependencies: ["YukonDesign"], swiftSettings: strict),
  .target(name: "YukonIntegration", dependencies: ["YukonDesign", "YukonShell", "YukonSystem"], swiftSettings: strict),
]

let featureResources: [String: [Resource]] = [
  "YukonSettings": [.process("Resources")],
]

let featureTargets: [Target] = features.map {
  .target(name: $0, dependencies: ["YukonDesign", "YukonShell"] + featureDependencies[$0, default: []], resources: featureResources[$0], swiftSettings: strict)
}

let testTargets: [Target] = [
  .target(name: "YukonTestSupport", path: "Tests/YukonTestSupport", swiftSettings: strict),
  .testTarget(name: "YukonDesignTests", dependencies: ["YukonDesign", "YukonTestSupport"], swiftSettings: strict),
  .testTarget(name: "YukonShellTests", dependencies: ["YukonShell", "YukonDesign", "YukonTestSupport"], swiftSettings: strict),
  .testTarget(name: "YukonDeckTests", dependencies: ["YukonDeck", "YukonShell", "YukonDesign"], swiftSettings: strict),
  .testTarget(name: "YukonLibraryTests", dependencies: ["YukonLibrary", "YukonShell", "YukonDesign"], swiftSettings: strict),
  .testTarget(name: "YukonSearchTests", dependencies: ["YukonSearch", "YukonShell", "YukonDesign"], swiftSettings: strict),
  .testTarget(name: "YukonStartTests", dependencies: ["YukonStart", "YukonShell", "YukonDesign"], swiftSettings: strict),
  .testTarget(name: "YukonPageMenuTests", dependencies: ["YukonPageMenu", "YukonShell"], swiftSettings: strict),
  .testTarget(name: "YukonSettingsTests", dependencies: ["YukonSettings", "YukonShell", "YukonTestSupport"], swiftSettings: strict),
  .testTarget(name: "YukonOnboardingTests", dependencies: ["YukonOnboarding", "YukonShell"], swiftSettings: strict),
  .testTarget(name: "YukonSystemTests", dependencies: ["YukonSystem", "YukonIntegration", "YukonShell", "YukonTestSupport"], swiftSettings: strict),
  .testTarget(name: "YukonWebTests", dependencies: ["YukonWeb", "YukonShell", "YukonTestSupport"], swiftSettings: strict),
  .testTarget(name: "YukonDuoTests", dependencies: ["YukonDuo", "YukonShell", "YukonDesign"], swiftSettings: strict),
  .testTarget(name: "YukonBrowsingTests", dependencies: ["YukonBrowsing", "YukonWeb", "YukonDesign"], swiftSettings: strict),
]

let packageDependencies: [Package.Dependency] = [.package(url: "https://github.com/gradium-ai/xn-ptts.git", exact: "0.7.1")]

let package = Package(
  name: "YukonUI",
  platforms: [.iOS("26.0"), .macOS("27.0")],
  products: packageProducts,
  dependencies: packageDependencies,
  targets: coreTargets + featureTargets + testTargets
)
