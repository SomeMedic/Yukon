package com.yukon.phone

import com.yukon.chatgpt.ChatGPTConnection
import com.yukon.chatgpt.ChatGPTEndpoints
import com.yukon.chatgpt.ChatGPTIdentity
import com.yukon.chatgpt.ChatGPTTokens
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ChatGPTAccountStateTest {
    private val issuer = "https://auth.openai.com"

    @Test
    fun disconnectMakesTheAccountUnavailableWhileRetainingTheConnectionForRevocation() {
        val endpoints = ChatGPTEndpoints(issuer, issuer, issuer, null, issuer, ChatGPTEndpoints.OPENAI_API)
        val connection = ChatGPTConnection("oaiapp_abc", ChatGPTIdentity("user-1", null, null), ChatGPTTokens("a", "r", 0, emptyList(), null), endpoints)
        val connected = ChatGPTAccountState(connection = connection)
        val disconnecting = connected.copy(isDisconnecting = true)
        assertTrue(connected.isConnected)
        assertFalse(disconnecting.isConnected)
        assertEquals(connection, disconnecting.connection)
        assertEquals(null, disconnecting.accountLabel)
    }
}
