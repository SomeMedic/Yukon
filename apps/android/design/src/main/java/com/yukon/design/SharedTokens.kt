package com.yukon.design

import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

object Spacing {
    val none = 0.dp
    val micro = 2.dp
    val hairline = 4.dp
    val tight = 8.dp
    val small = 12.dp
    val page = 16.dp
    val medium = 20.dp
    val large = 24.dp
    val section = 32.dp
    val scale: List<Dp> = listOf(none, micro, hairline, tight, small, page, medium, large, section)
}

internal object SharedColors {
    val formAccent = adaptive(yukonColor(0x007AFF), yukonColor(0x0A84FF))
    val destructive = adaptive(yukonColor(0xFF3B30), yukonColor(0xFF453A))
}
