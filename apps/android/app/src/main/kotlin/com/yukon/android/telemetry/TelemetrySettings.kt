package com.yukon.android.telemetry

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.yukon.android.browse.Browser
import com.yukon.android.theme.MaterialType
import com.yukon.android.ui.SettingsBadgeTints
import com.yukon.android.ui.SettingsGroup
import com.yukon.android.ui.SettingsGroupScope
import com.yukon.android.ui.SettingsIconBadge
import com.yukon.android.ui.SettingsLayout
import com.yukon.android.ui.SettingsNavRow
import com.yukon.android.ui.SettingsToggleRow
import com.yukon.design.YukonSymbols

internal fun SettingsGroupScope.usageSharingRows(browser: Browser, openWhatsSent: () -> Unit) {
    item {
        val values by browser.store.settingValues.collectAsState()
        SettingsToggleRow(
            TelemetryWords.toggle,
            NativeTelemetry.sharingOf(values),
            leading = { SettingsIconBadge(YukonSymbols.checkmarkShieldFill, SettingsBadgeTints.blue) },
        ) { NativeTelemetry.setSharing(browser.store, it) }
    }
    item {
        SettingsNavRow(
            TelemetryWords.whatsSent,
            leading = { SettingsIconBadge(YukonSymbols.info, SettingsBadgeTints.blue) },
            onClick = openWhatsSent,
        )
    }
}

@Composable
internal fun WhatsSentPane() {
    val scheme = MaterialTheme.colorScheme
    Text(
        TelemetryWords.summary,
        modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp + SettingsLayout.rowInset),
        style = MaterialType.bodyMedium,
        color = scheme.onSurfaceVariant,
    )
    TelemetryWords.sections.forEachIndexed { index, section ->
        SettingsGroup(header = section.title, footer = if (index == TelemetryWords.sections.lastIndex) TelemetryWords.footnote else null) {
            section.items.forEach { item ->
                item {
                    SettingsNavRow(item.text)
                }
            }
        }
    }
}
