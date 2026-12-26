#ifndef YUKON_LINUX_AC_LINUX_MAIN_WORLD_EVALUATION_H_
#define YUKON_LINUX_AC_LINUX_MAIN_WORLD_EVALUATION_H_

#include <optional>
#include <string>

#include "base/functional/callback.h"

namespace content {
class WebContents;
}

namespace yukoncore {

using MainWorldEvaluated =
    base::OnceCallback<void(std::optional<std::string> json)>;

void EvaluateInMainWorld(content::WebContents* contents,
                         const std::string& code,
                         MainWorldEvaluated done);

}

#endif
