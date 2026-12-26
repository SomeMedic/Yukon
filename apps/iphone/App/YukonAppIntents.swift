import AppIntents
import YukonIntegration

struct YukonAppIntents: AppIntentsPackage {
  static var includedPackages: [any AppIntentsPackage.Type] { [YukonIntegrationIntents.self] }
}
