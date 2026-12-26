package com.yukon.design

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import kotlin.math.min

object LogoGeometry {
    val canvas = Rect(102f, 102f, 922f, 922f)
    val aspectRatio: Float get() = canvas.width / canvas.height

    class LogoShape(val path: Path, val top: Color, val bottom: Color) {
        val bounds: Rect = path.getBounds()
        val brush: Brush = Brush.verticalGradient(listOf(top, bottom), startY = bounds.top, endY = bounds.bottom)
    }

    val sun: Path by lazy { PathParser().parsePathString("M320.7 425.4 C337.4 441.3 356.1 442.7 377.6 428.8 C442 388.6 555.7 268.1 618 191.8 C633.3 173.8 647.8 170.4 663.1 189.1 C710.2 245.9 803.1 348.5 856.4 409.4 L834.9 444.1 L692.9 409.4 L477.4 525.9 Z").toPath() }

    val backHill: Path by lazy { PathParser().parsePathString("M108 545.3 C130.9 506.5 208.5 433 250.7 405.3 C266 395.6 278.5 397.7 295.1 406.7 L337.4 432.3 C365.1 450.3 378.3 451 438.5 424 C523.8 385.2 638.1 328.4 687.3 311 C699.8 306.2 703.3 308.3 714.4 314.5 C772.6 349.8 833.6 390.7 856.4 409.4 L893.8 472.5 C880 462.1 850.9 467 815.5 476 C700.5 506.5 573.7 542.5 506.5 563.3 C491.2 568.1 481.5 565.4 464.2 559.1 C392.1 531.4 286.8 494 234.1 476.7 C229.9 519.6 360.2 556.4 407.4 613.9 L257 583.4 L144 551.5 Z").toPath() }

    val frontHill: Path by lazy { PathParser().parsePathString("M108 545.3 C133.6 512.7 171.7 526.6 229.3 548.7 C278.5 566.7 354.7 590.3 407.4 613.9 C440.6 644.4 355.4 665.2 272.2 730.3 C220.2 692.9 160 656.1 121.8 613.2 C104.5 593.1 96.2 570.9 108 545.3 Z M496.1 846 C455.2 833.6 504.4 661.7 558.4 613.2 C597.9 575.1 794.7 496.8 854.3 486.4 C882.8 481.5 902.2 484.3 909.8 503.7 C943 584.8 904.9 609.7 874.4 631.9 C789.2 696.3 557.7 855.7 496.1 846 Z").toPath() }

    val shapes: List<LogoShape> by lazy {
        listOf(
            LogoShape(sun, yukonColor(0xC4E7FF), yukonColor(0x517BDC)),
            LogoShape(backHill, yukonColor(0x00C5FF), yukonColor(0x0658EB)),
            LogoShape(frontHill, yukonColor(0x142ED1), yukonColor(0x080555)),
        )
    }

    internal fun fit(size: Size, inset: Float): Pair<Float, Offset> {
        val scale = min((size.width - inset * 2) / canvas.width, (size.height - inset * 2) / canvas.height)
        return scale to Offset(inset - canvas.left * scale, inset - canvas.top * scale)
    }
}

@Composable
fun YukonLogoMark(modifier: Modifier = Modifier, outline: Boolean = true, outlineWeight: Float = 0.075f) {
    Canvas(modifier.aspectRatio(LogoGeometry.aspectRatio).clearAndSetSemantics {}) { drawLogo(outline, outlineWeight) }
}

internal fun DrawScope.drawLogo(outline: Boolean, outlineWeight: Float) {
    val strokeWidth = if (outline) size.width * outlineWeight else 0f
    val inset = strokeWidth / 2 + 1.dp.toPx()
    val (scale, origin) = LogoGeometry.fit(size, inset)
    translate(origin.x, origin.y) {
        scale(scale, scale, pivot = Offset.Zero) {
            if (outline) {
                val stroke = Stroke(width = strokeWidth / scale, cap = StrokeCap.Round, join = StrokeJoin.Round)
                for (shape in LogoGeometry.shapes) {
                    drawPath(shape.path, Color.White, style = stroke)
                    drawPath(shape.path, Color.White)
                }
            }
            for (shape in LogoGeometry.shapes) drawPath(shape.path, shape.brush)
        }
    }
}
