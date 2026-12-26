#ifndef YUKON_LINUX_AC_LINUX_SAVED_HISTORY_ENGINE_H_
#define YUKON_LINUX_AC_LINUX_SAVED_HISTORY_ENGINE_H_

#include <string>

#include "base/functional/callback.h"

class Profile;

namespace yukoncore {

void ReadLinuxSavedTabHistory(Profile* profile, const std::string& key, const std::string& url,
                              base::OnceCallback<void(std::string)> done);

}

#endif
