package com.yukon.android

import android.content.Context
import com.yukon.android.browse.AirTrafficStore
import com.yukon.android.browse.SitePermissions
import com.yukon.android.reading.ReadingChoices
import com.yukon.android.telemetry.PreferencesTelemetryStore
import com.yukon.browser.PageMediaSettingsStore

internal object SettingsFiles {
    private val readAtLaunch = listOf(
        ReadingChoices.FILE,
        AirTrafficStore.PREFERENCES,
        SitePermissions.PREFERENCES,
        PageMediaSettingsStore.FILE,
        PreferencesTelemetryStore.FILE,
    )

    fun load(context: Context) {
        val opened = readAtLaunch.map { name -> runCatching { context.getSharedPreferences(name, Context.MODE_PRIVATE) } }
        opened.forEach { file -> file.mapCatching { it.all } }
    }
}
