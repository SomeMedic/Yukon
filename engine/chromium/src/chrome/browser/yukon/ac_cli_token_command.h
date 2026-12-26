// Copyright 2026 Yukon. Apache-2.0.

#ifndef CHROME_BROWSER_YUKON_AC_CLI_TOKEN_COMMAND_H_
#define CHROME_BROWSER_YUKON_AC_CLI_TOKEN_COMMAND_H_

#include <optional>
#include <string>
#include <string_view>

#include "base/values.h"

namespace yukon {

std::optional<base::DictValue> ReadTokenCommand(std::string_view message);

std::optional<std::string> CanonicalTokenCommand(
    const base::DictValue& command);

}

#endif
