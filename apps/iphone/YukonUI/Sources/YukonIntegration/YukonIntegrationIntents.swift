import AppIntents
import YukonSystem

public nonisolated struct YukonIntegrationIntents: AppIntentsPackage {
  public static var includedPackages: [any AppIntentsPackage.Type] { [YukonSystemIntents.self] }
}
