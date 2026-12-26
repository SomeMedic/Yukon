// Copyright 2026 Yukon. Apache-2.0.

#ifndef CHROME_BROWSER_YUKON_AC_CLI_DEVTOOLS_SESSIONS_H_
#define CHROME_BROWSER_YUKON_AC_CLI_DEVTOOLS_SESSIONS_H_

#include <cstddef>
#include <string_view>

namespace yukon {

size_t LiveCliDevToolsSessions();

int CloseCliDevToolsSessionsOf(std::string_view owner);

void CloseAllCliDevToolsSessions();

}

#endif
