#ifndef YUKON_WIN_MAIN_H_
#define YUKON_WIN_MAIN_H_

#include <string>

namespace yukon_win {

bool IsBackgroundLaunch();

void NoteForTest(const std::string& line);

void BeforeChromeMain();

void AfterChromeMain(int exit_code);

void QuitApp();

void QuitAppWithExitCode(int exit_code);

bool IsQuitting();

const char* TestGateDecision();

bool KeepAliveActive();

}

#endif
