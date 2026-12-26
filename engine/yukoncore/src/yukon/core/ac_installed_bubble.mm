#include "yukon/core/ac_installed_bubble.h"

#include "yukon/core/ac_hooks.h"
#include "base/values.h"
#include "chrome/browser/yukon/ac_engine.h"
#include "chrome/browser/profiles/profile.h"
#include "extensions/common/extension.h"

namespace yukoncore {

namespace {

bool ExtensionInstalled(Profile* profile,
                        scoped_refptr<const extensions::Extension> extension,
                        const SkBitmap*) {
  if (profile && extension && !extension->is_app()) {
    Profile* original_profile = profile->GetOriginalProfile();
    yukon::WatchExtensionActions(original_profile);
    yukon::Emit("extensionInstalled", original_profile,
                base::DictValue()
                    .Set("id", extension->id())
                    .Set("name", extension->name()));
  }
  return true;
}

}

void InstallExtensionInstalledHook() {
  g_yukon_extension_installed = &ExtensionInstalled;
  download_crx_util::g_yukon_prompts_without_tab = true;
}

}
