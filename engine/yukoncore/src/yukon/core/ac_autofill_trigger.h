#ifndef YUKON_CORE_AC_AUTOFILL_TRIGGER_H_
#define YUKON_CORE_AC_AUTOFILL_TRIGGER_H_

namespace content {
class WebContents;
}

namespace yukoncore {

void TrackAutofillFocus(content::WebContents* contents);
bool ShowAutofillSuggestions(content::WebContents* contents, bool passwords);

}

#endif
