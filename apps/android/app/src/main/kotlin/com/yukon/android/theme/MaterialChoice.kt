package com.yukon.android.theme

import com.yukon.mobile.SettingKey
import com.yukon.mobile.SettingValue

fun materialYouOn(values: Map<SettingKey, SettingValue>): Boolean =
    (values[SettingKey.MATERIAL_YOU] as? SettingValue.Bool)?.v1 == true ||
        (values[SettingKey.INTERFACE_STYLE] as? SettingValue.Text)?.v1 != "classic"
