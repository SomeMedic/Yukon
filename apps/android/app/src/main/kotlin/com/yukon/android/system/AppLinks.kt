package com.yukon.android.system

import com.yukon.android.browse.NightShadeController
import com.yukon.android.core.CoreStore
import com.yukon.browser.NightShadeMode
import com.yukon.browser.SitePreferences
import com.yukon.mobile.SettingKey
import com.yukon.mobile.SettingValue

object AppLinks {
    const val IN_YUKON = "yukon"
    const val IN_APP = "app"

    fun choice(stored: String?, explicit: Boolean): String = if (explicit && stored == IN_APP) IN_APP else IN_YUKON

    fun choice(values: Map<SettingKey, SettingValue>, explicit: Set<SettingKey>): String =
        choice((values[SettingKey.APP_LINKS] as? SettingValue.Text)?.v1, SettingKey.APP_LINKS in explicit)

    fun choice(store: CoreStore): String = choice(store.text(SettingKey.APP_LINKS), store.isExplicit(SettingKey.APP_LINKS))

    fun opensInApps(store: CoreStore): Boolean = choice(store) == IN_APP
}

class AppLinkPreferences(private val store: CoreStore) : SitePreferences by SitePreferences.Defaults {
    override fun opensLinksInApps(host: String?, isPrivate: Boolean): Boolean = AppLinks.opensInApps(store)

    override fun nightShade(host: String?, isPrivate: Boolean): NightShadeMode = NightShadeController.of(store).mode(host, isPrivate)
}
