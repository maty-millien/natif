package dev.natif

import androidx.compose.animation.core.animate
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sign
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject

private class LiveRow(val list: Node, val key: Long, index: Int) : RememberObserver {
    val node = Natif.build(list, key, index)

    override fun onRemembered() = Unit
    override fun onAbandoned() = onForgotten()
    override fun onForgotten() {
        node?.let { Natif.release(list, key, it) }
    }
}

internal fun Node.findList(): Node? = if (kind == "List") this else children.firstNotNullOfOrNull { it.findList() }

internal suspend fun Node.scrollTo(goal: () -> Int) {
    snapshotFlow { scroll.maxValue }.first { it != Int.MAX_VALUE }
    scroll.animateScrollTo(goal())
    repeat(5) {
        withFrameNanos {}
        val better = goal().coerceIn(0, scroll.maxValue)
        if (better == scroll.value) return
        scroll.scrollTo(better)
    }
}

@Composable
internal fun ListView(list: Node, modifier: Modifier) {
    val sized = modifier.then(ListSize)
    LaunchedEffect(list.jump) {
        val jump = list.jump?.takeIf { it.take() } ?: return@LaunchedEffect
        if (list.flows) list.flowTo(jump) else list.slideTo(jump)
    }
    if (list.flows) return FlowingList(list, sized)
    val groups = list.groups
    LazyColumn(sized.fillMaxSize(), list.list) {
        val starts = groups.map { it.getInt("start") } + list.keys.size
        rows(list, 0, starts[0])
        groups.forEachIndexed { index, group ->
            stickyHeader("group ${starts[index]}") { GroupTitle(list, group.getString("title")) }
            rows(list, starts[index], starts[index + 1])
        }
    }
}

private fun LazyListScope.rows(list: Node, from: Int, to: Int) {
    val keys = list.keys
    items(to - from, { keys[from + it] }) { ListRow(list, keys[from + it], from + it, Modifier.animateItem()) }
}

private suspend fun Node.slideTo(jump: Jump) {
    if (keys.isEmpty()) return
    val row = jump.row ?: if (jump.goal == "Top") return list.animateScrollToItem(0) else keys.lastIndex
    val place = row + groups.count { it.getInt("start") <= row }
    snapshotFlow { list.layoutInfo.totalItemsCount }.first { it > place }
    list.animateScrollToItem(place, if (jump.row == null) 0 else -titleHeight)
}

private suspend fun Node.flowTo(jump: Jump) {
    snapshotFlow { top }.first { it != null }
    page.scrollTo {
        val start = top!!
        when (val row = jump.row) {
            null -> if (jump.goal == "Top") start else start + start(keys.size) - page.scroll.viewportSize
            else -> start + start(row) - titleHeight
        }
    }
}

@Composable
private fun GroupTitle(list: Node, title: String) {
    Text(
        title,
        Modifier.fillMaxWidth().onSizeChanged { list.titleHeight = it.height }
            .background(MaterialTheme.colorScheme.background).padding(16.dp, 8.dp).semantics { heading() },
        MaterialTheme.colorScheme.onSurfaceVariant,
        style = MaterialTheme.typography.titleSmall,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

@Composable
private fun FlowingList(list: Node, modifier: Modifier) {
    val page = list.page
    val heights = list.heights
    val groups = list.groups
    val placed = Modifier.onGloballyPositioned { list.top = page.content?.localPositionOf(it)?.y?.roundToInt() }
    SubcomposeLayout(modifier.then(placed)) { limits ->
        val side = 16.dp.roundToPx()
        val width = Constraints.fixedWidth(limits.maxWidth + 2 * side)
        val typical = if (heights.isEmpty()) 56.dp.roundToPx() else heights.values.average().roundToInt()
        list.typical = typical
        val window = page.scroll.viewportSize
        val above = list.top?.let { page.scroll.value - it }
        val near = above?.let { it - window / 2..it + window * 3 / 2 }
        val sample = groups.firstOrNull()?.getString("title")
        val title = sample?.let { subcompose("title") { GroupTitle(list, it) }.first().measure(width).height } ?: 0
        val starts = groups.map { it.getInt("start") }.toSet()
        val tops = ArrayList<Int>()
        var end = 0
        val rows = list.keys.mapIndexedNotNull { index, key ->
            if (index in starts) {
                tops += end
                end += title
            }
            val start = end
            val height = heights[key] ?: typical
            val row = if (near != null && start <= near.last && start + height >= near.first) {
                subcompose(key) { ListRow(list, key, index) }.firstOrNull()?.measure(width)
            } else {
                null
            }
            if (row != null) heights[key] = row.height
            end += row?.height ?: height
            row?.let { start to it }
        }
        val titles = tops.mapIndexedNotNull { index, start ->
            val next = tops.getOrElse(index + 1) { end }
            if (near == null || start > near.last || next < near.first) return@mapIndexedNotNull null
            val name = groups[index].getString("title")
            val view = subcompose("group $start $index") { GroupTitle(list, name) }.first().measure(width)
            above.coerceIn(start, max(start, next - title)) to view
        }
        layout(limits.maxWidth, end) {
            rows.forEach { (start, row) -> row.placeRelative(-side, start) }
            titles.forEach { (start, view) -> view.placeRelative(-side, start, 1f) }
        }
    }
}

@Composable
private fun ListRow(list: Node, key: Long, index: Int, modifier: Modifier = Modifier) {
    val row = remember { LiveRow(list, key, index) }.node ?: return
    SwipeRow(list, row, modifier) { inner ->
        Column(if (row.touchable) inner.touchable(row) else inner) {
            Box(Modifier.heightIn(min = 56.dp).padding(16.dp, 12.dp), Alignment.CenterStart) {
                NodeView(row, Modifier.fillMaxWidth(), tappable = false)
            }
            HorizontalDivider()
        }
    }
}

private val BUTTON = 80.dp

@Composable
private fun SwipeRow(list: Node, row: Node, modifier: Modifier, content: @Composable (Modifier) -> Unit) {
    val swipes = (row.props["Swipes"] as JSONArray?)?.items<JSONObject>().orEmpty()
    if (swipes.isEmpty()) return content(modifier)
    val (starts, ends) = swipes.withIndex().partition { it.value.getBoolean("at_start") }
    val scope = rememberCoroutineScope()
    val button = with(LocalDensity.current) { BUTTON.toPx() }
    val way = if (LocalLayoutDirection.current == LayoutDirection.Ltr) 1 else -1
    var width by remember { mutableIntStateOf(0) }
    var shift by remember { mutableFloatStateOf(0f) }
    suspend fun move(goal: Float) = animate(shift, goal) { value, _ -> shift = value }
    fun act(index: Int) {
        scope.launch { move(0f) }
        Natif.swiped(row.id, index)
    }
    LaunchedEffect(list.opened) { if (list.opened !== row && shift != 0f) move(0f) }
    val drag = rememberDraggableState {
        shift = (shift + it * way).coerceIn(if (ends.isEmpty()) 0f else -width.toFloat(), if (starts.isEmpty()) 0f else width.toFloat())
    }
    Box(
        modifier.onSizeChanged { width = it.width }.clipToBounds().draggable(
            drag,
            Orientation.Horizontal,
            onDragStarted = { list.opened = row },
            onDragStopped = { speed ->
                val side = if (shift > 0) starts else ends
                val open = side.size * button
                val guess = abs(shift + speed * way * 0.1f)
                when {
                    side.isNotEmpty() && abs(shift) > max(width * 0.6f, open) -> act(side[0].index)
                    guess > open / 2 && sign(shift + speed * way * 0.1f) == sign(shift) -> move(sign(shift) * open)
                    else -> move(0f)
                }
            },
        ),
    ) {
        if (shift != 0f) {
            val side = if (shift > 0) starts else ends.reversed()
            val room = with(LocalDensity.current) { abs(shift).toDp() }
            Box(Modifier.matchParentSize(), if (shift > 0) Alignment.CenterStart else Alignment.CenterEnd) {
                Row(Modifier.width(room).fillMaxHeight()) {
                    side.forEach { (index, swipe) -> SwipeButton(swipe, Modifier.weight(1f)) { act(index) } }
                }
            }
        }
        val actions = swipes.mapIndexed { index, swipe ->
            CustomAccessibilityAction(swipe.getString("title")) {
                act(index)
                true
            }
        }
        val slid = Modifier.offset { IntOffset(shift.roundToInt() * way, 0) }
        Box(slid) {
            content(Modifier.semantics(mergeDescendants = true) { customActions = actions })
            if (shift != 0f) {
                Box(Modifier.matchParentSize().pointerInput(Unit) { detectTapGestures { scope.launch { move(0f) } } })
            }
        }
    }
}

@Composable
private fun SwipeButton(swipe: JSONObject, modifier: Modifier, action: () -> Unit) {
    val color = Rgb(swipe.getJSONObject("color")).now()
    val ink = if (color.luminance() > 0.18f) Color.Black else Color.White
    Column(
        modifier.fillMaxHeight().background(color).clickable(onClick = action).clipToBounds(),
        Arrangement.Center,
        Alignment.CenterHorizontally,
    ) {
        Icon(icon(swipe.get("icon")), null, Modifier.requiredSize(24.dp), ink)
        Text(swipe.getString("title"), color = ink, style = MaterialTheme.typography.labelMedium, maxLines = 1, softWrap = false)
    }
}
