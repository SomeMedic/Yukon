# 1Password's ⌘\ shows nothing in Yukon and then stalls in every app

This incident was reported against an inherited nightly. Confirm the affected build and bundle identifier in a fresh local profile before treating it as a current Yukon issue.

Pressing 1Password's autofill shortcut (⌘\) with Yukon in front shows nothing and fills nothing. For the next 10–30 s the shortcut does nothing in any app, then it works again. Seen 2026-12-05 with 1Password 8.12.46 on macOS 27 and Yukon 0.2.51-nightly.1.

## Cause: a login linked to the Yukon app
1Password keeps a list of linked Mac apps on each login (`ItemApp` entries; its fill code adds them with `update_item_app_link`). The item view doesn't show them, but Edit does. When the front app has a linked login, ⌘\ skips Quick Access and fills that login directly over the accessibility API (`Filling via native accessibility apis`).

In the reported case a GitHub login was linked to `com.yukon.browser`. On any page other than GitHub's sign-in, the fill found nothing (`Nothing to be filled` every ~370 ms) and kept retrying for 10–30 s. 1Password runs fills one at a time, so every ⌘\ in any app waited behind it.

How the link got there is unknown. A Quick Access fill into Yukon while it is on 1Password's browser list doesn't add one: after a normal fill, ⌘\ on a page with no login still opened Quick Access.

## Fix for a user who hits it
1. With Yukon in front, on a page you have no saved login for (https://example.com works; a site where you have a login on any subdomain doesn't), open Quick Access with its own shortcut (⌥⌘\ on macOS 27, ⇧⌘Space before). The linked login is among the ones it suggests.
2. Open each suggested login in 1Password and choose Edit. The one with a Yukon entry is linked: remove that entry, keep its website, and save.
3. Press ⌘\ in Yukon again: Quick Access opens.

## Evidence
1Password's log is at `~/Library/Group Containers/2BUA8C4S2C.com.1password/Library/Application Support/1Password/Data/logs/1Password_rCURRENT.log`.

- Before the fix, ⌘\ in a fresh, signed Yukon (scratch profile, no extension) logged `Filling via native accessibility apis`, `Nothing to be filled` ×8–25 and `Done filling` 10–30 s later. That still happened after restarting 1Password, with the user's Yukon closed, after removing and re-adding Yukon under Add Browser, after archiving the user's "Yukon" login, and with another default browser.
- Helium, also added under Add Browser, opened Quick Access on the same pages. Copies of Yukon under other bundle IDs did too, which points at state 1Password keeps per bundle ID.
- Quick Access over that scratch Yukon on a 127.0.0.1 page suggested exactly one login, GitHub. Nothing on the page matches it.
- After the Yukon entry was removed from the GitHub login, the same press logged `Getting suggestions for quick access` and Quick Access opened.

## Ruled out on Yukon's side
- **Yukon grabbing the key.** ⌘\ is a system-wide hot key that 1Password owns. Yukon binds nothing to it, and the 1Password extension's commands are only ⌘⇧X and ⌘⇧L.
- **Secure Input.** No process held it during the stalls.
- **Accessibility answers.** Yukon answers the focused field, its attributes and the window's children in under 40 ms. 1Password's own `collectPageDetails` finds the same fields and URL in Yukon as in Chrome.
- **The window's `AXDocument` and title.** Yukon reports an empty `AXDocument` and the title "Yukon" where Chrome reports the tab's URL and title (`BrowserView` calls `Widget::UpdateAccessibleURLForRootView`; YukonCore's `WindowHost` doesn't). Giving Yukon's `NativeWidgetMacNSWindow` Chrome's values didn't change 1Password's route.

## Related: two copies of Yukon break 1Password fills
With two `com.yukon.browser` apps running (a test build next to the installed one), 1Password logs `multiple apps with the same bundle ID were running, aborting id fetch` and `Filling failed: Failed to obtain team id: NotSigned`, and fills nothing in either. Quit the other copy.

## Worth reporting to 1Password
A linked login that can't be filled on the current page should fall back to Quick Access instead of holding the shortcut for every app, and app links shouldn't apply to an app on the browser list.

## Reproducing the stall
1. Link a login to Yukon (the trigger above is unknown, so start from a vault that already has one) and run a Developer ID-signed Yukon from /Applications with a scratch `YUKON_DATA_DIR` and `YUKON_REMOTE_DEBUGGING_PORT`. Quit every other copy of Yukon first.
2. Open a page the linked login doesn't match over CDP (`/json/new`), bring Yukon to the front, and post ⌘\ with CGEvent (key code `0x2A` with the Command flag, key-down then key-up ~20 ms apart, from a process with Accessibility access).
3. Read the new lines of 1Password's log.
