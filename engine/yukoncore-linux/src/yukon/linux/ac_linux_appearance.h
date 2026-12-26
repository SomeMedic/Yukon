#ifndef YUKON_LINUX_AC_LINUX_APPEARANCE_H_
#define YUKON_LINUX_AC_LINUX_APPEARANCE_H_

#include <optional>
#include <string_view>

namespace yukon::linux_appearance {

inline constexpr char kSetAppearanceCall[] = "YukonShell.setAppearance";

enum class Appearance { kAuto, kLight, kDark };

inline std::optional<Appearance> ParseAppearance(std::string_view mode) {
  if (mode == "auto") return Appearance::kAuto;
  if (mode == "light") return Appearance::kLight;
  if (mode == "dark") return Appearance::kDark;
  return std::nullopt;
}

}

#endif
