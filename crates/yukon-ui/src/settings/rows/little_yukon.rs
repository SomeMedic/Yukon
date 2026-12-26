use super::{Control, Custom, Pane, Row, When, row};

pub(super) const OPEN_LINKS: Row = row("tabs.openLinksInLittleYukon", Pane::Tabs, "Links", "Open links from other apps in Little Yukon", Control::Custom(Custom::LinksInLittleYukon))
.says("⌘O moves the page to Yukon. Closing the window discards it.")
.keys("little yukon little arc arc little window small window mini window external links links from other apps open links discord slack mail messages");

pub(super) const OPENS_NEW_TAB_LINKS: Row = row(
    "tabs.littleYukonOpensNewTabLinks",
    Pane::Tabs,
    "Links",
    "Keep new-tab links inside a Little Yukon window",
    Control::Toggle("littleYukonOpensNewTabLinks"),
)
.says("New-tab links load in place. ⌘-click still opens behind.")
.keys("target blank new tab links inside little yukon load right there behind command click");

pub(super) const SHORTCUT_FROM_ANY_APP: Row = row("tabs.littleYukonShortcutFromAnyApp", Pane::Tabs, "Links", "Shortcut opens Little Yukon from other apps", Control::Toggle("littleYukonShortcutFromAnyApp"))
.says("Its shortcut works while another app is in front.")
.keys("global shortcut global hotkey hotkey shortcut any app other apps system wide option command n new little yukon window in front")
.when(When::GlobalShortcut, "");

pub(super) const STAYS_ON_TOP: Row = row("tabs.littleYukonStaysOnTop", Pane::Tabs, "Links", "Keep Little Yukon on top of other windows", Control::Toggle("littleYukonStaysOnTop"))
.says("Off, new Little Yukon windows go behind the app you click.")
.keys("always on top float floating in front stays on top keep window on top behind little arc little yukon normal window focus")
.when(When::KeepOnTop, "");
