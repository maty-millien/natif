package dev.natif

import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityManager.FLAG_CONTENT_CONTROLS
import android.view.accessibility.AccessibilityManager.FLAG_CONTENT_TEXT
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.animate
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import org.json.JSONObject

private class Rise(start: Float, private val locked: Boolean, private val leave: () -> Boolean) : NestedScrollConnection {
    var height by mutableFloatStateOf(start)
    var sizes = listOf(start)
    var size = 0
    var isFresh = true
    private var motion: Job? = null

    fun grow(by: Float): Float {
        motion?.cancel()
        val next = (height + by).coerceIn(if (locked) sizes.min() else 0f, max(height, sizes.max()))
        return (next - height).also { height = next }
    }

    suspend fun goTo(goal: Int) = coroutineScope {
        size = goal
        motion?.cancel()
        motion = launch { animate(height, sizes[goal]) { value, _ -> height = value } }
    }

    suspend fun settle(speed: Float) {
        val guess = height - speed * 0.15f
        val nearest = sizes.minBy { abs(it - guess) }
        if (!locked && guess < abs(nearest - guess) && leave()) return
        goTo(sizes.indexOf(nearest))
    }

    override fun onPreScroll(available: Offset, source: NestedScrollSource) =
        if (source != NestedScrollSource.UserInput || available.y >= 0f || height >= sizes.max()) Offset.Zero
        else Offset(0f, -grow(-available.y))

    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource) =
        if (source != NestedScrollSource.UserInput || available.y <= 0f) Offset.Zero
        else Offset(0f, -grow(-available.y))

    override suspend fun onPreFling(available: Velocity): Velocity {
        if (height in sizes) return Velocity.Zero
        settle(available.y)
        return available
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Panel() {
    var shown by remember { mutableStateOf(Natif.panel) }
    fun mayClose(): Boolean {
        val panel = Natif.panel ?: return true
        if (panel.node.guarded && !panel.locked) Natif.leave()
        return !panel.locked && !panel.node.guarded
    }
    val sheet = rememberModalBottomSheetState(true) { it != SheetValue.Hidden || mayClose() }
    LaunchedEffect(Natif.panel) {
        if (Natif.panel == null) sheet.hide()
        shown = Natif.panel
    }
    val panel = shown ?: return
    val stays = panel.locked || panel.node.guarded
    ModalBottomSheet(
        { Natif.closePanel(panel) },
        sheetState = sheet,
        sheetGesturesEnabled = false,
        containerColor = MaterialTheme.colorScheme.background,
        dragHandle = null,
        contentWindowInsets = { WindowInsets(0) },
        properties = ModalBottomSheetProperties(shouldDismissOnBackPress = !stays),
    ) {
        BackHandler(stays) { mayClose() }
        key(panel.node.id) { PanelContent(panel, sheet, ::mayClose) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PanelContent(panel: Sheet, sheet: SheetState, mayClose: () -> Boolean) {
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current
    val screen = LocalWindowInfo.current.containerSize.height.toFloat()
    val full = screen - WindowInsets.statusBars.getTop(density)
    val keyboard = WindowInsets.ime.getBottom(density)
    val handle = with(density) { HANDLE.toPx() }
    var content by remember { mutableStateOf<Float?>(null) }
    val sizes = panel.sizes.map {
        when (it) {
            "Full" -> full
            "Fit" -> min(full, handle + (content ?: (screen / 2)))
            else -> min(full, screen * (it as JSONObject).getDouble("Share").toFloat())
        }
    }
    fun close(): Boolean {
        if (!mayClose()) return false
        scope.launch { sheet.hide() }.invokeOnCompletion { Natif.closePanel(panel) }
        return true
    }
    val rise = remember { Rise(sizes[0], panel.locked, ::close) }
    rise.sizes = sizes
    LaunchedEffect(sizes) {
        if (rise.isFresh) rise.height = sizes[0] else rise.goTo(rise.size)
        rise.isFresh = "Fit" in panel.sizes && content == null
    }
    val fitted = Modifier.layout { view, limits ->
        val height = min(full, rise.height + keyboard).roundToInt()
        val inner = min(full, max(rise.height, rise.sizes.min()) + keyboard).roundToInt()
        val placed = view.measure(Constraints.fixed(limits.maxWidth, inner))
        layout(placed.width, height) { placed.place(0, 0) }
    }
    val drag = rememberDraggableState { rise.grow(-it) }
    Box(fitted.nestedScroll(rise).draggable(drag, Orientation.Vertical, onDragStopped = { rise.settle(it) })) {
        Column {
            Box(
                Modifier.fillMaxWidth().height(HANDLE).clickable(panel.sizes.size > 1, role = null) {
                    scope.launch { rise.goTo((rise.size + 1) % rise.sizes.size) }
                },
                Alignment.Center,
            ) { BottomSheetDefaults.DragHandle() }
            Box(Modifier.weight(1f)) {
                val fit: ((Int) -> Unit)? = if ("Fit" in panel.sizes) ({ content = it.toFloat() }) else null
                PageView(panel.node, WindowInsets.navigationBars.only(WindowInsetsSides.Bottom), fit) {
                    if (!panel.locked) IconButton({ close() }) { Icon(icon("Close"), Languages.word("Close")) }
                }
            }
        }
        Toast(Modifier.align(Alignment.BottomCenter))
    }
}

private val HANDLE = 48.dp

@Composable
internal fun ToastTime() {
    val toast = Natif.toast ?: return
    val context = LocalContext.current
    LaunchedEffect(toast) {
        val time = if (toast.isNull("button")) 4000 else 8000
        val flags = FLAG_CONTENT_TEXT or if (toast.isNull("button")) 0 else FLAG_CONTENT_CONTROLS
        delay(context.getSystemService(AccessibilityManager::class.java).getRecommendedTimeoutMillis(time, flags).toLong())
        Natif.endToast(toast, 1)
    }
}

@Composable
internal fun Toast(modifier: Modifier) {
    AnimatedContent(Natif.toast, modifier.windowInsetsPadding(WindowInsets.safeDrawing).widthIn(max = 600.dp)) { toast ->
        if (toast == null) return@AnimatedContent
        Snackbar(
            Modifier.padding(12.dp).semantics { liveRegion = LiveRegionMode.Polite },
            action = toast.text("button")?.let { title ->
                {
                    val colors = ButtonDefaults.textButtonColors(contentColor = SnackbarDefaults.actionColor)
                    TextButton({ Natif.endToast(toast, 0) }, colors = colors) { Text(title) }
                }
            },
        ) { Text(toast.getString("text")) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ActionSheet(alert: JSONObject) {
    val buttons = alert.getJSONArray("buttons").items<JSONObject>()
    val cancel = buttons.indexOfFirst { it.getString("role") == "Cancel" }
    val sheet = rememberModalBottomSheetState(true)
    val scope = rememberCoroutineScope()
    val theme = MaterialTheme.colorScheme
    ModalBottomSheet({ Natif.answer(alert, cancel) }, sheetState = sheet, containerColor = theme.background) {
        Column(Modifier.padding(16.dp, 0.dp, 16.dp, 8.dp)) {
            Text(alert.getString("title"), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
            val message = alert.getString("message")
            if (message.isNotEmpty()) Text(message, color = theme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
        }
        buttons.forEachIndexed { index, button ->
            val color = if (button.getString("role") == "Danger") theme.error else theme.onBackground
            val choose = { scope.launch { sheet.hide() }.invokeOnCompletion { Natif.answer(alert, index) } }
            Box(
                Modifier.fillMaxWidth().clickable { choose() }.heightIn(min = 56.dp).padding(16.dp, 8.dp),
                Alignment.CenterStart,
            ) { Text(button.getString("title"), color = color) }
        }
    }
}
