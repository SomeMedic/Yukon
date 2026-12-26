#ifndef YUKON_CORE_AC_LIFETIME_H_
#define YUKON_CORE_AC_LIFETIME_H_

#include <memory>

namespace yukon {
class ProfileDeletionHost;
}

namespace yukoncore {

void InstallAppOverrides();

void StartLifetimeObservers();

void QuitEngine();
bool IsQuitting();

void HostQuitCancelled();

std::unique_ptr<yukon::ProfileDeletionHost> MacProfileDeletionHost();

}

#endif
