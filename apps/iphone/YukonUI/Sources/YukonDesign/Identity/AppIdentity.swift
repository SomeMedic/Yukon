import Foundation

public nonisolated struct AppIdentity: Hashable, Sendable {
  public enum Kind: String, CaseIterable, Hashable, Sendable {
    case isolated
    case replacement
    case upgradeFixture = "fixture"
  }

  public static let infoKey = "YukonIdentity"

  public let kind: Kind
  public let bundleRoot: String
  public let appGroup: String
  public let urlScheme: String

  public static let isolated = AppIdentity(
    kind: .isolated, bundleRoot: "com.shivamhwp.yukonrust", appGroup: "group.com.shivamhwp.yukonrust", urlScheme: "yukonrust")
  public static let replacement = AppIdentity(
    kind: .replacement, bundleRoot: "com.yukon.browser.ios", appGroup: "group.com.yukon.browser.ios", urlScheme: "yukon")
  public static let upgradeFixture = AppIdentity(
    kind: .upgradeFixture, bundleRoot: "com.shivamhwp.yukonupgrade", appGroup: "group.com.shivamhwp.yukonupgrade", urlScheme: "yukonupgrade")

  public static let all: [AppIdentity] = [isolated, replacement, upgradeFixture]

  public static let current = resolve(Bundle.main.object(forInfoDictionaryKey: infoKey) as? String)

  public static let knownURLSchemes: Set<String> = Set(all.map(\.urlScheme))

  public static func resolve(_ name: String?) -> AppIdentity {
    guard let name, let kind = Kind(rawValue: name) else { return .isolated }
    return all.first { $0.kind == kind } ?? .isolated
  }

  public func identifier(_ suffix: String) -> String {
    "\(bundleRoot).\(suffix)"
  }
}
