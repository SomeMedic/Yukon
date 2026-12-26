#ifndef YUKON_CORE_AC_EXTENSION_DROP_H_
#define YUKON_CORE_AC_EXTENSION_DROP_H_

namespace content {
struct DropData;
class WebContents;
}

namespace yukoncore {

bool InstallDroppedExtensions(content::WebContents* contents,
                              const content::DropData& drop);

}

#endif
