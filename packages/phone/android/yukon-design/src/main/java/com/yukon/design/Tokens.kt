package com.yukon.design

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

object Palette {
    val accent = adaptive(yukonColor(0x6395FC), yukonColor(0x4A77D4))
    val formAccent = SharedColors.formAccent
    val primaryAction = adaptive(yukonColor(0x0F182C), yukonColor(0xDCCBD8))
    val onPrimaryAction = adaptive(Color.White, Color.Black)
    val success = adaptive(yukonColor(0x34C759), yukonColor(0x30D158))
    val panel = adaptive(Color.White, yukonColor(0x2A2A2A))
    val panelBorder = adaptive(Color.Black.copy(alpha = 0.1f), Color.White.copy(alpha = 0.1f))
    val toast = adaptive(Color.White.copy(alpha = 0.92f), yukonColor(0x2C2A2B, 0.9f))
    val toastShadow = adaptive(Color.Black.copy(alpha = 0.18f), Color.Black.copy(alpha = 0.5f))
}

object Radius {
    val none = 0.dp
    val control = 4.dp
    val tile = 12.dp
    val field = 16.dp
    val card = 20.dp
    val panel = 28.dp
    val sheet = 32.dp

    val tiers: List<Pair<String, Dp>> = listOf("control" to control, "tile" to tile, "field" to field, "card" to card, "panel" to panel)

    fun concentric(outer: Dp, inset: Dp): Dp = (outer - inset).coerceAtLeast(0.dp)
}

object SystemPalette {
    val label = adaptive(yukonColor(0x000000), yukonColor(0xFFFFFF))
    val secondaryLabel = adaptive(yukonColor(0x3C3C43, 0.6f), yukonColor(0xEBEBF5, 0.6f))
    val separator = adaptive(yukonColor(0x3C3C43, 0.29f), yukonColor(0x545458, 0.6f))
    val tertiaryFill = adaptive(yukonColor(0x767680, 0.12f), yukonColor(0x767680, 0.24f))
    val background = adaptive(yukonColor(0xFFFFFF), yukonColor(0x000000))
    val secondaryBackground = adaptive(yukonColor(0xF2F2F7), yukonColor(0x1C1C1E))
    val secondaryGroupedBackground = adaptive(yukonColor(0xFFFFFF), yukonColor(0x1C1C1E))
    val tertiaryGroupedBackground = adaptive(yukonColor(0xFFFFFF), yukonColor(0x2C2C2E))
    val green = adaptive(yukonColor(0x34C759), yukonColor(0x30D158))
    val red = SharedColors.destructive
}
