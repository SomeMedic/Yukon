package com.yukon.android.sync

import com.yukon.android.core.CoreStore
import com.yukon.mobile.CoreException
import com.yukon.mobile.SyncSession
import com.yukon.mobile.SyncView
import com.yukon.sync.LoginSyncLink
import com.yukon.sync.SyncController
import com.yukon.sync.SyncedLogin
import com.yukon.sync.SyncedLoginOwner
import com.yukon.sync.SyncedProfile
import com.yukon.sync.TabProfile
import com.yukon.sync.core.SyncKeys
import java.util.Arrays
import kotlinx.coroutines.CancellationException

internal class AndroidLoginLink(
    val session: SyncSession,
    private val deviceId: String,
    private val vault: SyncKeyVault,
    private val store: CoreStore,
    private val isCurrent: (SyncSession) -> Boolean,
    private val cycleCurrent: suspend (SyncSession) -> Unit,
) : LoginSyncLink {
    private val keysLock = Any()
    private var derived: SyncKeys? = null

    @Volatile
    var lastView: SyncView? = null
        private set

    val current: Boolean get() = isCurrent(session)

    override fun keys(): SyncKeys? {
        if (!current) return null
        synchronized(keysLock) {
            derived?.let { return it }
            val read = vault.read(deviceId) as? SyncKeyRead.Found ?: return null
            val made = try {
                SyncKeys(read.entropy)
            } finally {
                Arrays.fill(read.entropy, 0)
            }
            if (!current) return null
            derived = made
            return made
        }
    }

    override fun tabProfile(tabId: String): TabProfile? {
        if (!current) return null
        val tab = store.currentTabsSnapshot().open.firstOrNull { it.id == tabId } ?: return null
        if (tab.isPrivate) return null
        return TabProfile(tab.spaceId)
    }

    override suspend fun saveLogin(owner: String, origin: String, username: String, sealed: String, profileSyncId: String): Boolean {
        if (!current) return false
        return try {
            session.saveLogin(owner, origin, username, sealed, profileSyncId)
            true
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: CoreException) {
            false
        }
    }

    override suspend fun cycle() {
        if (current) cycleCurrent(session)
    }

    fun show(controller: SyncController, view: SyncView, fresh: Boolean) {
        if (!current) return
        lastView = view
        controller.viewed(owners(view), view.loginsTruncated, profiles(view), fresh)
    }

    fun confirm(controller: SyncController) {
        val view = lastView ?: return
        show(controller, view, fresh = true)
    }

    fun forget() {
        synchronized(keysLock) { derived = null }
        lastView = null
    }

    private fun owners(view: SyncView): List<SyncedLoginOwner> = view.logins.map { owner ->
        SyncedLoginOwner(owner.owner, owner.logins.map { SyncedLogin(it.origin, it.username, it.sealed) })
    }

    private fun profiles(view: SyncView): List<SyncedProfile> = view.profiles.map { profile ->
        SyncedProfile(
            syncId = profile.syncId,
            name = profile.name,
            isDefault = profile.isDefault,
            loginsOwner = profile.loginsOwner.ifEmpty { null },
        )
    }
}
