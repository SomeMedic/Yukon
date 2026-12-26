package com.yukon.android.browse

import com.yukon.browser.DownloadFailure
import com.yukon.browser.DownloadRefused
import com.yukon.browser.HttpDownloadTransport
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class DownloadCleanUpTest {
    private val url = "https://files.example/a"
    private val transport = HttpDownloadTransport(builder = { throw IllegalStateException("no TLS client") })

    @Test
    fun endingAPrivateDownloadNeverBuildsAClient() {
        val queued = transport.newCall("private")
        transport.endConnectionScope("private")
        val refused = assertThrows(DownloadRefused::class.java) { transport.open(url, emptyMap(), queued) }
        assertEquals(DownloadFailure.PrivateSessionEnded, refused.failure)
    }

    @Test
    fun aDownloadThatCouldNotConnectStillEnds() {
        val call = transport.newCall("private")
        assertThrows(IllegalStateException::class.java) { transport.open(url, emptyMap(), call) }
        transport.endConnectionScope("private")
        assertThrows(DownloadRefused::class.java) { transport.open(url, emptyMap(), call) }
    }
}
