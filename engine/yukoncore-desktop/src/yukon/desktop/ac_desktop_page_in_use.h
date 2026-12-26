#ifndef YUKON_DESKTOP_AC_DESKTOP_PAGE_IN_USE_H_
#define YUKON_DESKTOP_AC_DESKTOP_PAGE_IN_USE_H_

namespace content {
class WebContents;
}

namespace yukon::desktop {

bool PageAnswersForm(content::WebContents* contents);
bool PageRunsDownload(content::WebContents* contents);

}

#endif
