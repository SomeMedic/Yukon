import Testing

nonisolated struct NewTabLabelTests {
  static let newTabLabel = #"\.accessibilityLabel\([^)]*"New Tab""#
  static let incognitoAwareLabel = #"\.accessibilityLabel\(\s*incognito\s*\?\s*"New Incognito Tab"\s*:\s*"New Tab""#

  @Test func `new tab buttons on the deck and start page name incognito`() throws {
    let files = try DesignTokenGuardTests.sourceFiles().filter {
      $0.relativePath.hasPrefix("YukonDeck/") || $0.relativePath.hasPrefix("YukonStart/")
    }
    let labels = try DesignTokenGuardTests.matchCounts(Self.newTabLabel, in: files)
    let incognitoAware = try DesignTokenGuardTests.matchCounts(Self.incognitoAwareLabel, in: files)
    #expect(labels["YukonDeck/Views/DeckBottomBar.swift"] != nil)
    #expect(labels == incognitoAware)
  }
}
