#ifndef YUKON_WIN_START_FAILURE_H_
#define YUKON_WIN_START_FAILURE_H_

#include <cstdint>
#include <string>

namespace yukon_win::start_failure {

inline constexpr uint32_t kFileMissing = 126;
inline constexpr uint32_t kInvalidImageHash = 577;
inline constexpr uint32_t kDisabledBySaferPolicy = 786;
inline constexpr uint32_t kDisabledByPolicy = 1260;
inline constexpr uint32_t kIntegrityPolicyViolation = 4551;
inline constexpr uint32_t kReputationMalicious = 4556;
inline constexpr uint32_t kReputationUnwanted = 4557;
inline constexpr uint32_t kReputationDangerousExtension = 4558;
inline constexpr uint32_t kReputationOffline = 4559;
inline constexpr uint32_t kReputationUnfriendlyFile = 4580;
inline constexpr uint32_t kReputationUnattainable = 4581;
inline constexpr uint32_t kReputationDenied = 4582;

inline constexpr wchar_t kInstallAgain[] =
    L"Installing Yukon again from yukon.invalid usually fixes this.";
inline constexpr wchar_t kBlockedHelp[] =
    L"Installing Yukon again won't help. See "
    L"https://yukon.invalid/docs/windows-blocked for what you can do.";
inline constexpr wchar_t kInstallOrBlockedHelp[] =
    L"If installing Yukon again from yukon.invalid doesn't help, see "
    L"https://yukon.invalid/docs/windows-blocked for what you can do.";

inline bool BlockedByPolicy(uint32_t error) {
  switch (error) {
    case kDisabledBySaferPolicy:
    case kDisabledByPolicy:
    case kIntegrityPolicyViolation:
    case kReputationMalicious:
    case kReputationUnwanted:
    case kReputationDangerousExtension:
    case kReputationOffline:
    case kReputationUnfriendlyFile:
    case kReputationUnattainable:
    case kReputationDenied:
      return true;
    default:
      return false;
  }
}

inline std::wstring LibraryReason(uint32_t error) {
  const std::wstring what =
      BlockedByPolicy(error)
          ? L"Windows blocked Yukon because of a security policy on this PC, "
            L"such as Smart App Control or one set by your organization"
      : error == kInvalidImageHash
          ? L"Windows couldn't verify Yukon's app library. The file may be "
            L"damaged, or a security policy on this PC may be blocking it"
      : error == kFileMissing
          ? L"A file Yukon needs is missing from its folder"
          : L"Yukon's app library could not be loaded";
  return what + L" (Windows error " + std::to_wstring(error) + L").";
}

inline std::wstring LibraryAdvice(uint32_t error) {
  return BlockedByPolicy(error)        ? kBlockedHelp
         : error == kInvalidImageHash ? kInstallOrBlockedHelp
                                      : kInstallAgain;
}

inline std::wstring DialogText(const std::wstring& reason,
                               const std::wstring& advice,
                               const std::wstring& log) {
  std::wstring text =
      L"Yukon couldn't start.\n\n" + reason + L"\n\n" + advice;
  if (!log.empty()) {
    text += L" The details are in " + log + L".";
  }
  return text;
}

}

#endif
