package com.yukon.browser

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PageMediaControllersTest {
    @Test
    fun onlyYukonItselfAndTheSystemsTrustedControllersMayConnect() {
        val yukon = 10_207
        assertTrue(PageMediaControllers.accepts(controllerUid = yukon, ownUid = yukon, trusted = false))
        assertTrue(PageMediaControllers.accepts(controllerUid = 1_000, ownUid = yukon, trusted = true))
        assertTrue(PageMediaControllers.accepts(controllerUid = 10_150, ownUid = yukon, trusted = true))
        assertFalse(PageMediaControllers.accepts(controllerUid = 10_300, ownUid = yukon, trusted = false))
        assertFalse(PageMediaControllers.accepts(controllerUid = -1, ownUid = yukon, trusted = false))
    }
}
