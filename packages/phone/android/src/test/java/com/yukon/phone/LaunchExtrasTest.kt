package com.yukon.phone

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LaunchExtrasTest {
    private val extras = mapOf<String, Any?>(
        "YukonDemo" to true,
        "BrowseQuery" to "otters",
        "BrowseTab" to 2,
        "BrowseDelay" to 1.5f,
        "BrowseDeckOpen" to 3L,
        "YukonColor" to "  green ",
        "com.yukon.phone.PAGE_LAB" to true,
        "unrelated" to "x",
        "BrowseOverlay" to null,
    )

    @Test
    fun aLabOrTestBuildPassesEveryYukonAndBrowseExtraAsItCame() {
        assertEquals(
            mapOf("YukonDemo" to true, "BrowseQuery" to "otters", "BrowseTab" to 2.0, "BrowseDelay" to 1.5, "BrowseDeckOpen" to 3.0, "YukonColor" to "  green "),
            LaunchExtras.arguments(extras, allowed = true),
        )
    }

    @Test
    fun aStoreBuildPassesNone() {
        assertEquals(emptyMap<String, Any>(), LaunchExtras.arguments(extras, allowed = false))
        assertFalse(LaunchExtras.isDemo(extras, allowed = false))
    }

    @Test
    fun yukonDemoTurnsTheSyncDemoOnAsTheComposeAppReadsTheFlag() {
        assertTrue(LaunchExtras.isDemo(mapOf("YukonDemo" to true), allowed = true))
        assertTrue(LaunchExtras.isDemo(mapOf("YukonDemo" to "1"), allowed = true))
        assertFalse(LaunchExtras.isDemo(mapOf("YukonDemo" to "false"), allowed = true))
        assertFalse(LaunchExtras.isDemo(mapOf("YukonDemo" to "no"), allowed = true))
        assertFalse(LaunchExtras.isDemo(emptyMap(), allowed = true))
        assertTrue(LaunchExtras.isDemo(mapOf(PhoneSync.DEMO_EXTRA to true), allowed = true))
    }
}
