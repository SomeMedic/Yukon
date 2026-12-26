#ifndef YUKON_LINUX_AC_LINUX_HOST_H_
#define YUKON_LINUX_AC_LINUX_HOST_H_

class ChromeBrowserMainParts;

namespace yukon {

void AddLinuxParts(ChromeBrowserMainParts* parts);
void PrepareLinuxHost();
void StartLinuxHost();
void StopLinuxHost();

}

#endif
