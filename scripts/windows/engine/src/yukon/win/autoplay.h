#ifndef YUKON_WIN_AUTOPLAY_H_
#define YUKON_WIN_AUTOPLAY_H_

#include <string>

#include "base/values.h"

namespace content {
class WebContents;
}

namespace yukon_win {

void InstallAutoplayPolicy();
void WatchAutoplay(content::WebContents* contents);
base::DictValue SetBlockAutoplayEverywhere(const base::DictValue& args);
void RunMediaCommand(content::WebContents* contents, const std::string& script);

}

#endif
