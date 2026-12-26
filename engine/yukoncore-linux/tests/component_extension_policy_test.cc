#include <cassert>
#include <cstdio>

#include "yukon/linux/ac_linux_component_extension_policy.h"

namespace policy = yukoncore::linux_app::component_extension;

void TestCanonicalPaths() {
  assert(policy::IsCanonical("/"));
  assert(policy::IsCanonical("/opt/yukon/lib/yukon/Resources/Extensions"));
  assert(!policy::IsCanonical(""));
  assert(!policy::IsCanonical("opt/yukon"));
  assert(!policy::IsCanonical("/opt/yukon/"));
  assert(!policy::IsCanonical("/opt//yukon"));
  assert(!policy::IsCanonical("/opt/./yukon"));
  assert(!policy::IsCanonical("/opt/../yukon"));
  assert(!policy::IsCanonical("/opt/yukon/.."));
  assert(!policy::IsCanonical("/opt/yukon/."));
}

void TestContainment() {
  const char* folder = "/opt/yukon/lib/yukon/Resources/Extensions";
  assert(policy::InsideFolder(folder,
                              "/opt/yukon/lib/yukon/Resources/Extensions/ublock"));
  assert(policy::InsideFolder(
      folder, "/opt/yukon/lib/yukon/Resources/Extensions/ublock/nested"));
  assert(!policy::InsideFolder(folder, folder));
  assert(!policy::InsideFolder(folder,
                               "/opt/yukon/lib/yukon/Resources/Extensions2/x"));
  assert(!policy::InsideFolder(folder,
                               "/opt/yukon/lib/yukon/Resources/extensions/x"));
  assert(!policy::InsideFolder(folder, "/home/someone/ublock"));
  assert(!policy::InsideFolder(
      folder, "/opt/yukon/lib/yukon/Resources/Extensions/../../../../etc"));
  assert(!policy::InsideFolder(
      folder, "/opt/yukon/lib/yukon/Resources/Extensions/./ublock"));
  assert(!policy::InsideFolder(
      folder, "/opt/yukon/lib/yukon/Resources/Extensions//ublock"));
  assert(!policy::InsideFolder("/", "/etc"));
  assert(!policy::InsideFolder("", "/etc"));
  assert(!policy::InsideFolder("relative/Extensions", "relative/Extensions/x"));
}

void TestManifestPlacement() {
  const char* root = "/opt/yukon/lib/yukon/Resources/Extensions/ublock";
  assert(policy::IsManifestOf(
      root, "/opt/yukon/lib/yukon/Resources/Extensions/ublock/manifest.json"));
  assert(!policy::IsManifestOf(
      root,
      "/opt/yukon/lib/yukon/Resources/Extensions/ublock/sub/manifest.json"));
  assert(!policy::IsManifestOf(root, "/home/someone/manifest.json"));
  assert(!policy::IsManifestOf(
      root, "/opt/yukon/lib/yukon/Resources/Extensions/ublock/Manifest.json"));
  assert(!policy::IsManifestOf("/", "//manifest.json"));
  assert(!policy::IsManifestOf("", "/manifest.json"));
  assert(policy::kManifestLimit == 1024 * 1024);
}

int main() {
  TestCanonicalPaths();
  TestContainment();
  TestManifestPlacement();
  std::puts("ok");
  return 0;
}
