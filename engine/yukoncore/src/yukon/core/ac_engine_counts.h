#ifndef YUKON_CORE_AC_ENGINE_COUNTS_H_
#define YUKON_CORE_AC_ENGINE_COUNTS_H_

namespace yukoncore {

enum class EngineCount {
  kKeptFrameHeld,
  kKeptFrameReleasedAtLimit,
  kKeptFrameReleasedUnderPressure,
  kMemorySaverKeptPageRearm,
};

void CountForApp(EngineCount count);

void InstallEngineCounts();

}

#endif
