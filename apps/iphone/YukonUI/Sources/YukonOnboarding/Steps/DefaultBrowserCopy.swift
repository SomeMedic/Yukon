nonisolated public enum DefaultBrowserCopy {
  public static let title = "Make Yukon your default browser"
  public static let subtitle = "Open links from other apps in Yukon."
  public static let steps = ["Open Yukon in Settings", "Tap Default Browser App", "Select Yukon"]
  public static let action = "Open Yukon in Settings"
  public static let later = "Maybe Later"

  public static func numbered(_ steps: [String] = steps) -> [String] {
    steps.enumerated().map { index, step in "\(index + 1). \(step)" }
  }
}
