import AppIntents
import YukonSystem

struct YukonWidgetIntents: AppIntentsPackage {
  static var includedPackages: [any AppIntentsPackage.Type] { [YukonSystemIntents.self] }
}
