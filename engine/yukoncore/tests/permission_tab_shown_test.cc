#include <cassert>
#include <optional>

#include "yukon/core/ac_permission_tab_shown.h"

int main() {
  using yukoncore::PermissionTabShown;
  assert(PermissionTabShown(std::nullopt, false) == yukoncore::kChromeDecides);
  assert(PermissionTabShown(std::nullopt, true) == yukoncore::kChromeDecides);
  assert(PermissionTabShown(true, false) == 1);
  assert(PermissionTabShown(true, true) == 1);
  assert(PermissionTabShown(false, false) == 0);
  assert(PermissionTabShown(false, true) == 1);
}
