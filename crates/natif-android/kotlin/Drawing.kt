package dev.natif

import android.content.Context
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.painter.Painter
import com.caverock.androidsvg.SVG

class Drawing(context: Context, id: Int, width: Float, height: Float) : Painter() {
    private val picture = SVG.getFromResource(context.resources, id).renderToPicture()
    override val intrinsicSize = Size(width, height) * context.resources.displayMetrics.density

    override fun DrawScope.onDraw() {
        scale(size.width / picture.width, size.height / picture.height, Offset.Zero) {
            drawIntoCanvas { it.nativeCanvas.drawPicture(picture) }
        }
    }
}
