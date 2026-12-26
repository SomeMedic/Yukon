#ifndef YUKON_LINUX_AC_LINUX_FD_WATCH_H_
#define YUKON_LINUX_AC_LINUX_FD_WATCH_H_

#include <cstdint>
#include <map>
#include <memory>

#include "yukon/linux/public/yukon_engine_api.h"

namespace yukoncore::linux_app {

class LinuxFdWatchRegistry {
 public:
  LinuxFdWatchRegistry();
  LinuxFdWatchRegistry(const LinuxFdWatchRegistry&) = delete;
  LinuxFdWatchRegistry& operator=(const LinuxFdWatchRegistry&) = delete;
  ~LinuxFdWatchRegistry();

  uint64_t Watch(int32_t fd,
                 uint32_t interest,
                 YukonEngineFdReady ready,
                 void* context);
  void Unwatch(uint64_t watch_id);
  void StopAll();
  size_t Count() const;

 private:
  struct Entry;
  uint64_t next_id_ = 0;
  std::map<uint64_t, std::unique_ptr<Entry>> entries_;
};

}

#endif
