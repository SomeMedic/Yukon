// Copyright 2026 Yukon. Apache-2.0.

#include <cassert>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <system_error>
#include <unistd.h>

#if !defined(_WIN32)
#include <sys/stat.h>
#endif

#include "yukon/core/ac_page_script_report.h"
#include "base/values.h"
#include "chrome/browser/yukon/ac_cli_page_script_id.h"
#include "chrome/browser/yukon/ac_cli_tab_interceptors_policy.h"

namespace {

void TestPathValidationAndDownloadResolution() {
  std::string error;
  assert(!yukon::ValidateInterceptorPathSyntax("", &error));
  assert(!yukon::ValidateInterceptorPathSyntax("relative/file.txt", &error));
  assert(!yukon::ValidateInterceptorPathSyntax("/tmp/../etc/passwd", &error));
  assert(!yukon::ValidateInterceptorPathSyntax("/tmp/bad\nname", &error));
  assert(yukon::ValidateInterceptorPathSyntax("/tmp/ok.txt", &error));
  assert(yukon::ValidateInterceptorPathSyntax("C:\\temp\\ok.txt", &error));

  const std::filesystem::path dir =
      std::filesystem::temp_directory_path() /
      ("yukon-track-c-test-" + std::to_string(getpid()));
  std::error_code ec;
  std::filesystem::remove_all(dir, ec);
  const std::filesystem::path real_sub = dir / "real_sub";
  const std::filesystem::path dl_dir = dir / "downloads";
  assert(std::filesystem::create_directories(real_sub));
  assert(std::filesystem::create_directories(dl_dir));

  const std::filesystem::path real_file = real_sub / "sample.txt";
  { std::ofstream out(real_file); out << "hello"; }
  const std::filesystem::path link_file = real_sub / "link.txt";
  std::filesystem::create_symlink(real_file, link_file, ec);
  assert(!ec);
  const std::filesystem::path link_dir = dir / "sym_ancestor";
  std::filesystem::create_directory_symlink(real_sub, link_dir, ec);
  assert(!ec);

  std::string canonical;
  assert(yukon::ResolveValidatedInterceptorRegularFile(
      real_file.string(), &canonical, &error));
  assert(!canonical.empty());
  assert(!yukon::ValidateInterceptorRegularFile(link_file.string(), &error));
  assert(!yukon::ValidateInterceptorRegularFile(
      (link_dir / "sample.txt").string(), &error));
  assert(!yukon::ValidateInterceptorRegularFile(real_sub.string(), &error));
  assert(!yukon::ValidateInterceptorRegularFile(
      (real_sub / "missing.txt").string(), &error));

#if !defined(_WIN32)
  const std::filesystem::path fifo_path = dir / "nonblocking.fifo";
  assert(::mkfifo(fifo_path.c_str(), 0600) == 0);
  assert(!yukon::ResolveValidatedInterceptorRegularFile(
      fifo_path.string(), &canonical, &error));
#endif

  assert(yukon::ValidateInterceptorDirectory(dl_dir.string(), &error));
  assert(!yukon::ValidateInterceptorDirectory(link_dir.string(), &error));
  assert(!yukon::ValidateInterceptorDirectory(real_file.string(), &error));

  yukon::DownloadPolicy dl_policy;
  dl_policy.mode = yukon::DownloadPolicyMode::kRecord;
  assert(yukon::ResolveAgentDownloadTarget(dl_policy).action ==
         yukon::DownloadTargetAction::kDefault);
  dl_policy.mode = yukon::DownloadPolicyMode::kCancel;
  assert(yukon::ResolveAgentDownloadTarget(dl_policy).action ==
         yukon::DownloadTargetAction::kCancel);
  dl_policy.mode = yukon::DownloadPolicyMode::kRedirect;
  dl_policy.directory = dl_dir.string();
  const auto redirected = yukon::ResolveAgentDownloadTarget(dl_policy);
  assert(redirected.action == yukon::DownloadTargetAction::kRedirect);
  assert(redirected.directory == dl_dir.string());
  dl_policy.directory.clear();
  assert(yukon::ResolveAgentDownloadTarget(dl_policy).action ==
         yukon::DownloadTargetAction::kDefault);

  assert(yukon::ShouldSuppressRedirectConfirmation(true, true));
  assert(!yukon::ShouldSuppressRedirectConfirmation(false, true));
  assert(!yukon::ShouldSuppressRedirectConfirmation(true, false));
  assert(yukon::ShouldBypassRedirectOpenDownload(
      yukon::DownloadTargetAction::kRedirect, true));
  assert(!yukon::ShouldBypassRedirectOpenDownload(
      yukon::DownloadTargetAction::kRedirect, false));
  assert(!yukon::ShouldBypassRedirectOpenDownload(
      yukon::DownloadTargetAction::kDefault, true));
  assert(!yukon::ShouldBypassRedirectOpenDownload(
      yukon::DownloadTargetAction::kCancel, false));

  const std::string long_msg(5000, 'a');
  assert(yukon::ClipUtf8Text(long_msg, yukon::kMaxCapturedDialogTextBytes).size() ==
         yukon::kMaxCapturedDialogTextBytes);
  std::filesystem::remove_all(dir, ec);
}

void TestPolicyParsingPermissionsAndOriginPinning() {
  assert(yukon::IsNonSensitivePermissionKind("sensors"));
  assert(yukon::IsNonSensitivePermissionKind("keyboardLock"));
  for (const char* forbidden : {"camera", "microphone", "location", "clipboard",
                                "notifications", "fileSystem", "midi"}) {
    assert(!yukon::IsNonSensitivePermissionKind(forbidden));
  }

  yukon::TabInterceptorPolicy policy = yukon::OwnedTabDefaultInterceptorPolicy();
  assert(policy.AnyEnabled());
  assert(policy.dialog.mode == yukon::DialogPolicyMode::kQueue && !policy.dialog.accept);
  assert(policy.dialog.timeout_ms == yukon::kDefaultDialogTimeoutMs);
  assert(policy.dialog.Queues(true) && !policy.dialog.Queues(false));
  assert(policy.file_chooser.mode == yukon::FileChooserPolicyMode::kCancel);
  assert(policy.download.mode == yukon::DownloadPolicyMode::kRecord);
  assert(policy.permission.mode == yukon::PermissionPolicyMode::kDeny);

  std::string error;
  base::DictValue patch;
  patch.Set("dialogs", base::DictValue()
                           .Set("mode", "queue")
                           .Set("accept", true)
                           .Set("promptText", "yes")
                           .Set("timeoutMs", 5000));
  patch.Set("permissions",
            base::DictValue()
                .Set("mode", "allowlist")
                .Set("allow",
                     base::ListValue().Append("sensors").Append("keyboardLock")));
  assert(yukon::ParseInterceptorPolicyPatch(patch, &policy, false, &error));
  assert(policy.dialog.mode == yukon::DialogPolicyMode::kQueue);
  assert(policy.dialog.Queues(false) && policy.dialog.Queues(true));
  assert(policy.permission.mode == yukon::PermissionPolicyMode::kAllowlist);

  base::DictValue bad_perm;
  bad_perm.Set("permissions",
               base::DictValue()
                   .Set("mode", "allowlist")
                   .Set("allow", base::ListValue().Append("camera")));
  assert(!yukon::ParseInterceptorPolicyPatch(bad_perm, &policy, false, &error));

  base::DictValue bad_timeout;
  bad_timeout.Set("dialogs",
                  base::DictValue().Set("mode", "queue").Set("timeoutMs", 50));
  assert(!yukon::ParseInterceptorPolicyPatch(bad_timeout, &policy, false, &error));

  base::DictValue bad_redirect;
  bad_redirect.Set("downloads", base::DictValue().Set("mode", "redirect"));
  assert(!yukon::ParseInterceptorPolicyPatch(bad_redirect, &policy, false, &error));

  const std::string full_prompt(3000, 'p');
  base::DictValue long_prompt;
  long_prompt.Set("dialogs",
                  base::DictValue().Set("mode", "auto").Set("promptText", full_prompt));
  assert(yukon::ParseInterceptorPolicyPatch(long_prompt, &policy, false, &error));
  assert(policy.dialog.prompt_text.size() == 3000);
  base::DictValue too_long_prompt;
  too_long_prompt.Set("dialogs", base::DictValue().Set(
                                     "promptText", std::string(4097, 'x')));
  assert(!yukon::ParseInterceptorPolicyPatch(too_long_prompt, &policy, false, &error));

  yukon::InterceptorPolicyGate gate;
  const uint64_t seq1 = gate.BeginUpdate();
  const uint64_t seq2 = gate.BeginUpdate();
  assert(!gate.IsCurrentRequest(seq1) && gate.IsCurrentRequest(seq2));
  const uint64_t ver1 = gate.MarkApplied();
  const uint64_t ver2 = gate.MarkApplied();
  assert(!gate.IsCurrentApplied(ver1) && gate.IsCurrentApplied(ver2));

  assert(yukon::FileChooserOriginAllowed(true, false, false, true));
  assert(yukon::FileChooserOriginAllowed(false, false, false, true));
  assert(!yukon::FileChooserOriginAllowed(false, false, false, false));
  assert(!yukon::FileChooserOriginAllowed(false, true, false, true));

  yukon::ArmedFileChooserBinding armed_a{true, false, "https://a.example", 1};
  assert(armed_a.Matches(false, "https://a.example", 2));
  assert(!armed_a.Matches(false, "https://b.example", 2));
  assert(!armed_a.Matches(true, "", 2));

  yukon::ArmedFileChooserBinding armed_opaque{true, true, "", 3};
  assert(armed_opaque.Matches(true, "", 3));
  assert(!armed_opaque.Matches(true, "", 4));
  assert(!armed_opaque.Matches(false, "https://a.example", 4));

  const std::vector<std::string> files = {"/tmp/a.txt"};
  yukon::FileChooserPolicy consumed{yukon::FileChooserPolicyMode::kCancel, {}, true};
  assert(yukon::ShouldFinishFileChooser(true, false, true, true, true, consumed, files));
  assert(!yukon::ShouldFinishFileChooser(true, false, false, true, true, consumed, files));
  assert(!yukon::ShouldFinishFileChooser(false, false, true, true, true, consumed, files));
  assert(!yukon::ShouldFinishFileChooser(true, true, true, true, true, consumed, files));

  yukon::FileChooserPolicy persistent{yukon::FileChooserPolicyMode::kFiles, files, false};
  assert(yukon::ShouldFinishFileChooser(true, false, true, true, false, persistent, files));
  persistent.files = {"/tmp/b.txt"};
  assert(!yukon::ShouldFinishFileChooser(true, false, true, true, false, persistent, files));
}

void TestPageScriptReportAndReply() {
  yukoncore::PageScriptReport<std::string> report;
  report.Installed("doc-1", 123);
  assert(!report.Ready("doc-1"));
  report.Committed("doc-1");
  assert(report.Ready("doc-1"));
  auto taken = report.Take();
  assert(taken.first == "doc-1" && taken.second == 123);
  assert(report.Released() == std::optional<std::string>("doc-1"));

  std::string expected = "doc-1";
  auto matched = yukon::PageScriptIdReply(std::string("doc-1"), 123, &expected);
  assert(matched.has_value() && *matched->FindString("scriptId") == "123");
  std::string wrong = "doc-2";
  assert(!yukon::PageScriptIdReply(std::string("doc-1"), 123, &wrong).has_value());
}

}

int main() {
  TestPathValidationAndDownloadResolution();
  TestPolicyParsingPermissionsAndOriginPinning();
  TestPageScriptReportAndReply();
  std::cout << "track c interceptor scenarios passed\n";
  return 0;
}
