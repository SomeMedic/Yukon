#ifndef YUKON_LINUX_AC_LINUX_PASSWORD_PROMPT_H_
#define YUKON_LINUX_AC_LINUX_PASSWORD_PROMPT_H_

#include <cstdint>

namespace yukon::linux_password {

void InstallReauthFallback();
void HostWindowGone(uint64_t window);

}

#endif
