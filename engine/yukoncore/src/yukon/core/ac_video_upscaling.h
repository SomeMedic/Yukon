// Copyright 2026 Yukon. Apache-2.0.

#ifndef YUKON_CORE_AC_VIDEO_UPSCALING_H_
#define YUKON_CORE_AC_VIDEO_UPSCALING_H_

#include <optional>

@class NSDictionary;

namespace yukoncore {

void StartVideoUpscaling();

void StopVideoUpscaling();

void SetVideoUpscalingEnabled(bool enabled);

void SetVideoUpscalingTestConditions(std::optional<bool> on_battery,
                                     std::optional<bool> low_power,
                                     std::optional<bool> thermal_pressure,
                                     std::optional<bool> capturing);

void VideoUpscalingInputsChanged();

NSDictionary* VideoUpscalingState();

}

#endif
