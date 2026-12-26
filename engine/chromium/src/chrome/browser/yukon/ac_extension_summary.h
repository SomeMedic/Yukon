#ifndef CHROME_BROWSER_YUKON_AC_EXTENSION_SUMMARY_H_
#define CHROME_BROWSER_YUKON_AC_EXTENSION_SUMMARY_H_

#include <string>
#include <vector>

#include "chrome/browser/yukon/ac_engine.h"

namespace yukon {

using ToolbarOrder = std::vector<std::string>;

ToolbarOrder PinnedActions(Profile* profile);
void SetPin(base::DictValue& entry,
            const ToolbarOrder& order,
            const std::string& id);
void ListExtensionSummary(Profile* profile, Reply reply);

}

#endif
