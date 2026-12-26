// Copyright 2026 Yukon. Apache-2.0.

#include <atomic>
#include <utility>

#include "base/functional/bind.h"
#include "base/task/thread_pool.h"
#include "base/time/time.h"
#include "base/timer/elapsed_timer.h"
#include "build/build_config.h"
#include "chrome/browser/yukon/ac_engine.h"
#include "partition_alloc/buildflags.h"

#if PA_BUILDFLAG(USE_PARTITION_ALLOC)
#include "partition_alloc/memory_reclaimer.h"
#endif

#if BUILDFLAG(IS_MAC)
#include <malloc/malloc.h>

#include "chrome/browser/yukon/ac_memory_mac.h"
#include "third_party/skia/include/core/SkGraphics.h"
#endif

namespace yukon {
namespace {

std::atomic_bool g_trim_pending{false};

double ReclaimAllocatorMemory() {
  base::ElapsedTimer timer;
#if BUILDFLAG(IS_MAC)
  SkGraphics::PurgeResourceCache();
#endif
#if PA_BUILDFLAG(USE_PARTITION_ALLOC)
  ::partition_alloc::MemoryReclaimer::Instance()->ReclaimAll();
#endif
#if BUILDFLAG(IS_MAC)
  constexpr size_t kBoundedPressureReliefGoal = 16u << 20;
  malloc_zone_pressure_relief(nullptr, kBoundedPressureReliefGoal);
#endif
  g_trim_pending.store(false);
  return timer.Elapsed().InMillisecondsF();
}

}
}

AC_ARGS_CALL(ac_memory_trim) {
  yukon::Reply out = call.TakeReply();
  if (yukon::g_trim_pending.exchange(true)) {
    out.Send(base::DictValue().Set("ok", true).Set("coalesced", true));
    return;
  }
#if BUILDFLAG(IS_MAC)
  yukon::ScheduleMacCacheTrim();
#endif
  base::ThreadPool::PostTaskAndReplyWithResult(
      FROM_HERE,
      {base::TaskPriority::BEST_EFFORT,
       base::TaskShutdownBehavior::SKIP_ON_SHUTDOWN},
      base::BindOnce(&yukon::ReclaimAllocatorMemory),
      base::BindOnce(
          [](yukon::Reply out, double ms) {
            out.Send(base::DictValue().Set("ok", true).Set("ms", ms));
          },
          std::move(out)));
}
