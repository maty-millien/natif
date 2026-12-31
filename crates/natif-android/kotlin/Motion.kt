package dev.natif

import android.animation.ValueAnimator
import android.util.Log
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.material3.Typography
import androidx.compose.runtime.*
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.text.font.FontFamily
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.withContext

internal val still get() = !ValueAnimator.areAnimatorsEnabled()

private object FullSpeed : MotionDurationScale {
    override val scaleFactor = 1f
}

@Composable
internal fun Motion(node: Node) {
    LaunchedEffect(node.style) {
        withContext(if (still) FullSpeed else EmptyCoroutineContext) {
            animate(node.motion, 1f, animationSpec = tween(node.style?.animate ?: 250)) { value, _ -> node.motion = value }
        }
    }
}

@Composable
internal fun family(name: String?): FontFamily? {
    fonts[name ?: return null]?.let { return it }
    LaunchedEffect(name) { Log.e("natif", "No font family is named $name in assets/fonts/") }
    return FontFamily.Default
}

@Composable
internal fun typography(): Typography {
    val theme = if (Natif.theme.isNull("family")) null else Natif.theme.getString("family")
    val family = family(theme) ?: return Typography()
    return with(Typography()) {
        copy(
            displaySmall = displaySmall.copy(fontFamily = family),
            headlineSmall = headlineSmall.copy(fontFamily = family),
            titleLarge = titleLarge.copy(fontFamily = family),
            bodyLarge = bodyLarge.copy(fontFamily = family),
            bodyMedium = bodyMedium.copy(fontFamily = family),
            bodySmall = bodySmall.copy(fontFamily = family),
            labelLarge = labelLarge.copy(fontFamily = family),
            labelMedium = labelMedium.copy(fontFamily = family),
        )
    }
}
