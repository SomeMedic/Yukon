// Copyright 2026 Yukon. Apache-2.0.

#ifndef YUKON_CORE_AC_HOST_VISIBILITY_H_
#define YUKON_CORE_AC_HOST_VISIBILITY_H_

#include <optional>

class BrowserWindowInterface;

namespace content {
class WebContents;
}

namespace yukoncore {

void NoteTabShownByHost(content::WebContents* contents, bool shown);

std::optional<bool> ShownByHost(content::WebContents* contents);

void NoteTabInShownSlot(content::WebContents* contents);

bool TabWasInShownSlot(content::WebContents* contents);

bool IsAutomationWindow(const BrowserWindowInterface* browser);

bool InAutomationWindow(content::WebContents* contents);

void StartHostVisibility();

}

#endif
