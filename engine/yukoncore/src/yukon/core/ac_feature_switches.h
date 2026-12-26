#ifndef YUKON_CORE_AC_FEATURE_SWITCHES_H_
#define YUKON_CORE_AC_FEATURE_SWITCHES_H_

#include <string>
#include <string_view>
#include <vector>

namespace base {
class CommandLine;
}

namespace yukoncore {

void MergeFeatures(base::CommandLine* command_line, const char* list, std::string_view features);

bool CommandLineDecidesFeature(const base::CommandLine& command_line, std::string_view feature);

void ConfigureLazyKeyedServices(base::CommandLine* command_line);

void SetExtensionMemoryDefaults(std::vector<std::string>& flags);

void ReportDanglingUnretainedWithoutCrashing(base::CommandLine* command_line);

}

#endif
