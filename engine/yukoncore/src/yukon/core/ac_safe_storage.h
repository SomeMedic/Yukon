#ifndef YUKON_CORE_AC_SAFE_STORAGE_H_
#define YUKON_CORE_AC_SAFE_STORAGE_H_

namespace base {
class CommandLine;
}

namespace yukoncore {

void GuardSafeStorageKey(const base::CommandLine& command_line);

}

#endif
