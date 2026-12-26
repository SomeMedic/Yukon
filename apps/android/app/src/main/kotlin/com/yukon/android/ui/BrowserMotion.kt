package com.yukon.android.ui

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.CubicBezierEasing
import com.yukon.design.YukonSpring
import com.yukon.design.YukonTween
import com.yukon.design.SwiftEasing
import kotlin.math.abs
import kotlin.math.sqrt

internal object BrowserMotion {
    val snap = YukonSpring(response = 0.2f, dampingFraction = 1f)
    val reveal = YukonTween(180, CubicBezierEasing(0.2f, 0.55f, 0.25f, 1f))
    val fade = YukonTween(150, SwiftEasing.easeOut)

    fun returnSpec(reduceMotion: Boolean): AnimationSpec<Float> =
        if (reduceMotion) fade.spec() else snap.spec(visibilityThreshold = 0.5f)

    fun landingVelocity(velocity: Float, remaining: Float, stiffness: Float): Float {
        if (!velocity.isFinite() || remaining == 0f) return 0f
        if (velocity * remaining < 0f) return velocity
        val limit = sqrt(stiffness) * abs(remaining)
        return velocity.coerceIn(-limit, limit)
    }
}
