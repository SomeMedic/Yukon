#pragma once
#include <optional>
#include <string>
#include <string_view>
namespace yukoncore {
inline std::optional<std::string> TestValue(std::string_view) { return std::nullopt; }
}
