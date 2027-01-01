package dev.natif

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.*
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.max
import kotlin.math.roundToInt

@Composable
internal fun ColView(children: List<Node>, style: Style, modifier: Modifier, gutter: Modifier = Modifier) {
    val stretch = style.align == null || style.align == "Stretch"
    val align = when (style.align) {
        "Center" -> Alignment.CenterHorizontally
        "End" -> Alignment.End
        else -> Alignment.Start
    }
    val justify = when (style.justify) {
        "Center" -> Arrangement.spacedBy(style.gap, Alignment.CenterVertically)
        "End" -> Arrangement.spacedBy(style.gap, Alignment.Bottom)
        "Between" -> Arrangement.SpaceBetween
        else -> Arrangement.spacedBy(style.gap)
    }
    Column(modifier, justify, align) {
        children.forEach { child ->
            key(child.id) {
                val own = child.style
                val grow = if (own?.grow == true || child.fills) Modifier.weight(1f) else Modifier
                val width = when {
                    child.kind in rigid || own?.width != null || own?.fit == "Natural" -> Modifier
                    stretch -> Modifier.widthIn(max = own?.maxWidth ?: Dp.Unspecified).fillMaxWidth()
                    else -> natural(child)
                }
                NodeView(child, grow.then(if (child.fills && child.kind != "Row") Modifier else gutter).then(width))
            }
        }
    }
}

private fun natural(node: Node) =
    if (node.kind in setOf("Col", "Layers", "Grid")) Modifier.width(IntrinsicSize.Max) else Modifier

@Composable
internal fun LayersView(children: List<Node>, modifier: Modifier) {
    Box(modifier, propagateMinConstraints = true) {
        children.forEachIndexed { index, child ->
            key(child.id) {
                val place = child.style?.place
                when {
                    index == 0 -> NodeView(child, Modifier)
                    place == null -> NodeView(child, Modifier.matchParentSize())
                    else -> Box(Modifier.matchParentSize(), place) { NodeView(child, natural(child)) }
                }
            }
        }
    }
}

@Composable
internal fun RowView(children: List<Node>, style: Style, modifier: Modifier) {
    Layout({ children.forEach { key(it.id) { NodeView(it, Modifier) } } }, modifier) { items, limits ->
        val gap = style.gap.roundToPx()
        val gaps = gap * (items.size - 1)
        val widths = widths(children, items, limits.maxWidth - gaps, limits.hasBoundedWidth)
        val tallest = if (style.align == "Stretch") heights(items, widths) else 0
        val cells = items.mapIndexed { index, item ->
            item.measure(Constraints(widths[index], widths[index], tallest, limits.maxHeight))
        }
        val used = widths.sum() + gaps
        val width = max(used, limits.minWidth)
        val height = max(cells.maxOfOrNull { it.height } ?: 0, limits.minHeight)
        val spare = width - used
        val align = style.align ?: if (children.any { it.hasList }) "Start" else "Center"
        layout(width, height) {
            var x = when (style.justify) {
                "Center" -> spare / 2
                "End" -> spare
                else -> 0
            }
            cells.forEach { cell ->
                val y = when (align) {
                    "Start", "Stretch" -> 0
                    "End" -> height - cell.height
                    else -> (height - cell.height) / 2
                }
                cell.placeRelative(x, y)
                x += cell.width + gap + if (style.justify == "Between") spare / max(1, cells.size - 1) else 0
            }
        }
    }
}

private fun widths(nodes: List<Node>, items: List<Measurable>, room: Int, bounded: Boolean): List<Int> {
    val growing = nodes.indices.filter { bounded && (nodes[it].style?.grow == true || nodes[it].hasList) }.toSet()
    val widths = items.mapIndexed { index, item ->
        if (index in growing) 0 else item.maxIntrinsicWidth(Constraints.Infinity)
    }.toMutableList()
    if (!bounded) return widths
    val (fixed, flexible) = (widths.indices - growing).partition { nodes[it].kind in rigid }
    var left = room - fixed.sumOf { widths[it] }
    flexible.sortedBy { widths[it] }.forEachIndexed { index, it ->
        widths[it] = widths[it].coerceIn(0, max(0, left / (flexible.size - index)))
        left -= widths[it]
    }
    growing.forEach { widths[it] = max(0, left / growing.size) }
    return widths
}

private fun heights(items: List<Measurable>, widths: List<Int>) =
    items.zip(widths) { item, width -> item.maxIntrinsicHeight(width) }.maxOrNull() ?: 0

@Composable
internal fun GridView(children: List<Node>, style: Style, modifier: Modifier) {
    Layout({ children.forEach { key(it.id) { NodeView(it, Modifier) } } }, modifier) { items, limits ->
        val gap = style.gap.roundToPx()
        val columns = style.columns
        val cell = if (limits.hasBoundedWidth) {
            (limits.maxWidth - gap * (columns - 1)) / columns
        } else {
            items.maxOfOrNull { it.maxIntrinsicWidth(Constraints.Infinity) } ?: 0
        }
        val rows = items.chunked(columns).map { row ->
            val tallest = heights(row, row.map { cell })
            row.map { it.measure(Constraints(cell, cell, tallest)) }
        }
        val height = rows.sumOf { row -> row.maxOf { it.height } } + gap * max(0, rows.size - 1)
        layout(cell * columns + gap * (columns - 1), height) {
            var y = 0
            rows.forEach { row ->
                row.forEachIndexed { index, item -> item.placeRelative(index * (cell + gap), y) }
                y += row.maxOf { it.height } + gap
            }
        }
    }
}

internal object ListSize : LayoutModifier {
    override fun MeasureScope.measure(measurable: Measurable, constraints: Constraints): MeasureResult {
        val list = measurable.measure(constraints)
        return layout(list.width, list.height) { list.place(0, 0) }
    }

    override fun IntrinsicMeasureScope.minIntrinsicWidth(measurable: IntrinsicMeasurable, height: Int) = 320.dp.roundToPx()
    override fun IntrinsicMeasureScope.maxIntrinsicWidth(measurable: IntrinsicMeasurable, height: Int) = 320.dp.roundToPx()
    override fun IntrinsicMeasureScope.minIntrinsicHeight(measurable: IntrinsicMeasurable, width: Int) = 0
    override fun IntrinsicMeasureScope.maxIntrinsicHeight(measurable: IntrinsicMeasurable, width: Int) = 0
}

@Composable
internal fun FlowingList(list: Node, modifier: Modifier) {
    val page = list.page
    val heights = list.heights
    var top by remember { mutableStateOf<Int?>(null) }
    val placed = Modifier.onGloballyPositioned { top = page.content?.localPositionOf(it)?.y?.roundToInt() }
    SubcomposeLayout(modifier.then(placed)) { limits ->
        val side = 16.dp.roundToPx()
        val width = Constraints.fixedWidth(limits.maxWidth + 2 * side)
        val typical = if (heights.isEmpty()) 56.dp.roundToPx() else heights.values.average().roundToInt()
        val window = page.scroll.viewportSize
        val near = top?.let { page.scroll.value - it }?.let { it - window / 2..it + window * 3 / 2 }
        var end = 0
        val rows = list.keys.mapIndexedNotNull { index, key ->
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
        layout(limits.maxWidth, end) { rows.forEach { (start, row) -> row.placeRelative(-side, start) } }
    }
}

private val rigid = setOf("Button", "Icon", "Spinner", "Toggle")
