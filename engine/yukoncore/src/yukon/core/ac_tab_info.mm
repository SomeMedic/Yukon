#include "yukon/core/ac_tab_info.h"

#include "base/json/json_writer.h"
#include "base/strings/sys_string_conversions.h"
#include "chrome/browser/yukon/ac_tab_info_shared.h"
#include "url/gurl.h"

namespace yukoncore {

namespace {

NSDictionary* DictionaryFromValue(base::DictValue value) {
  const std::optional<std::string> json = base::WriteJson(value);
  if (!json) {
    return @{};
  }
  NSData* data = [base::SysUTF8ToNSString(*json)
      dataUsingEncoding:NSUTF8StringEncoding];
  if (!data) {
    return @{};
  }
  id result = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
  return [result isKindOfClass:NSDictionary.class] ? result : @{};
}

}

NSDictionary* SecurityInfoFor(content::WebContents* contents) {
  return DictionaryFromValue(yukon::SecurityInfoFor(contents));
}

NSString* OriginOf(const GURL& url) {
  const std::string origin = yukon::OriginOf(url);
  return origin.empty() ? nil : base::SysUTF8ToNSString(origin);
}

}
