import SwiftUI
import WidgetKit

@main
struct YukonWidgets: WidgetBundle {
  var body: some Widget {
    SearchWidget()
    MacTabsWidget()
    RecentTabsWidget()
    PinnedSitesWidget()
    SearchLockScreenWidget()
    SearchLockScreenRectangularWidget()
    VoiceSearchLockScreenWidget()
    SearchControl()
    VoiceSearchControl()
    IncognitoTabControl()
    OpenWebsiteControl()
    DownloadActivityWidget()
  }
}
