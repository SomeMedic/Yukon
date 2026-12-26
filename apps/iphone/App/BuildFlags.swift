import Foundation

enum BuildFlags {
  static var isTestBuild: Bool {
    (Bundle.main.object(forInfoDictionaryKey: "YukonTestBuild") as? String)?.uppercased() == "YES"
  }

  static var defaultBrowserEntitled: Bool {
    (Bundle.main.object(forInfoDictionaryKey: "YukonDefaultBrowser") as? String)?.uppercased() == "YES"
  }
}
