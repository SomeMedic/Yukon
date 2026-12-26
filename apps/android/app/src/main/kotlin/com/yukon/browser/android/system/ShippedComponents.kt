package com.yukon.browser.android.system

import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import com.yukon.android.system.YukonTileService
import com.yukon.android.system.MacTabsWidget
import com.yukon.android.system.SearchWidget
import com.yukon.android.telemetry.Counted
import com.yukon.appmodel.SystemLink

class SearchTileService : YukonTileService(SystemLink.Search(null), Counted.SearchTileTaps, 41)

class VoiceSearchTileService : YukonTileService(SystemLink.VoiceSearch, Counted.VoiceTileTaps, 42)

class IncognitoTileService : YukonTileService(SystemLink.Incognito, Counted.IncognitoTileTaps, 43)

class SearchWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = SearchWidget()
}

class MacTabsWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = MacTabsWidget()
}
