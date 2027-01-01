package dev.natif

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.*
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.constrainWidth
import androidx.compose.ui.unit.dp
import kotlin.math.max
import kotlin.math.roundToInt

private fun Density.boundWidth(style: Style, width: Int) =
    width.coerceIn(style.minWidth.roundToPx(), style.maxWidth.roundToPx())

private fun Density.boundHeight(style: Style, height: Int) =
    height.coerceIn(style.minHeight.roundToPx(), style.maxHeight.roundToPx())

private fun Density.bound(style: Style, widths: IntRange, heights: IntRange) = Constraints(
    boundWidth(style, widths.first),
    boundWidth(style, widths.last),
    boundHeight(style, heights.first),
    boundHeight(style, heights.last),
)

private fun Density.width(style: Style, room: Int) =
    style.percent?.let { (room * it / 100).roundToInt() } ?: style.width?.roundToPx()

private fun MeasureScope.within(limits: Constraints, width: Int, height: Int, view: Placeable) =
    layout(limits.constrainWidth(width), limits.constrainHeight(height)) { view.placeRelative(0, 0) }

internal fun Modifier.boundedWidth(style: Style) = layout { view, limits ->
    val (min, max) = boundWidth(style, limits.minWidth) to boundWidth(style, limits.maxWidth)
    val placed = view.measure(limits.copy(minWidth = min, maxWidth = max))
    within(limits, boundWidth(style, placed.width), placed.height, placed)
}

internal fun Modifier.boundedHeight(style: Style) = layout { view, limits ->
    val (min, max) = boundHeight(style, limits.minHeight) to boundHeight(style, limits.maxHeight)
    val placed = view.measure(limits.copy(minHeight = min, maxHeight = max))
    within(limits, placed.width, boundHeight(style, placed.height), placed)
}

internal fun Modifier.spilling() = layout { view, limits ->
    val placed = view.measure(limits.copy(maxHeight = Constraints.Infinity))
    within(limits, placed.width, placed.height, placed)
}

private fun Modifier.filling(style: Style) = layout { view, limits ->
    val width = boundWidth(style, width(style, limits.maxWidth) ?: limits.maxWidth)
    val placed = view.measure(if (limits.hasBoundedWidth) limits.copy(minWidth = width, maxWidth = width) else limits)
    within(limits, placed.width, placed.height, placed)
}

internal class Ratio(private val ratio: Float) : LayoutModifier {
    override fun MeasureScope.measure(measurable: Measurable, constraints: Constraints): MeasureResult {
        val width = if (constraints.hasFixedWidth) constraints.maxWidth
        else constraints.constrainWidth(measurable.maxIntrinsicWidth(constraints.maxHeight))
        val height = if (constraints.hasFixedHeight) constraints.maxHeight else (width / ratio).roundToInt()
        val placed = measurable.measure(Constraints.fixed(width, height))
        return within(constraints, placed.width, placed.height, placed)
    }

    override fun IntrinsicMeasureScope.minIntrinsicHeight(measurable: IntrinsicMeasurable, width: Int) = (width / ratio).roundToInt()
    override fun IntrinsicMeasureScope.maxIntrinsicHeight(measurable: IntrinsicMeasurable, width: Int) = (width / ratio).roundToInt()
}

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
                val own = child.look
                val share = own.grow ?: if (child.fills) 1f else null
                val grow = when {
                    share == null -> Modifier
                    own.maxHeight == Dp.Infinity -> Modifier.weight(share)
                    else -> Modifier.weight(share, fill = false).heightIn(max = own.maxHeight).fillMaxHeight()
                }
                val width = when {
                    own.percent != null -> Modifier.filling(own)
                    child.kind in rigid || own.width != null || own.fit == "Natural" -> Modifier
                    stretch || own.stretch -> Modifier.filling(own)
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
                val style = child.look
                when {
                    index > 0 -> FreeView(child, fills = style.place == null)
                    style.percent != null -> NodeView(child, Modifier.filling(style))
                    else -> NodeView(child, Modifier)
                }
            }
        }
    }
}

@Composable
internal fun BoxScope.FreeView(node: Node, fills: Boolean) {
    val style = node.look
    val covers = fills && listOf(style.top, style.end, style.bottom, style.start).all { it == null }
    val free = Modifier.matchParentSize().layout { view, limits ->
        val area = IntSize(limits.maxWidth, limits.maxHeight)
        val (top, end, bottom, start) = listOf(style.top, style.end, style.bottom, style.start).map { it?.roundToPx() }
        fun span(size: Int?, room: Int, from: Int?, to: Int?): IntRange {
            val most = max(0, room - (from ?: 0) - (to ?: 0))
            return size?.let { it..it } ?: if (covers || from != null && to != null) most..most else 0..most
        }
        val widths = span(width(style, area.width), area.width, start, end)
        val tall = style.height?.takeUnless { node.kind in described }
        val heights = span(tall?.roundToPx(), area.height, top, bottom)
        val placed = view.measure(bound(style, widths, heights))
        val size = IntSize(placed.width, placed.height)
        val spot = (style.place ?: Alignment.TopStart).align(size, area, LayoutDirection.Ltr)
        layout(area.width, area.height) {
            placed.placeRelative(
                start ?: end?.let { area.width - it - size.width } ?: spot.x,
                top ?: bottom?.let { area.height - it - size.height } ?: spot.y,
            )
        }
    }
    NodeView(node, if (covers) free else free.then(natural(node)))
}

@Composable
internal fun RowView(children: List<Node>, style: Style, modifier: Modifier) {
    Layout({ children.forEach { key(it.id) { NodeView(it, Modifier) } } }, modifier) { items, limits ->
        val gap = style.gap.roundToPx()
        val bounded = limits.hasBoundedWidth
        val room = if (bounded) limits.maxWidth else limits.minWidth
        val all = children.zip(items) { node, item ->
            val own = node.look
            val share = (own.grow ?: if (node.hasList) 1f else null).takeIf { bounded }
            val fixed = if (own.percent != null && room == 0) null else width(own, room)
            val sides = own.padding.run { calculateStartPadding(layoutDirection) + calculateEndPadding(layoutDirection) }
            val basis = if (share != null && !style.wrap) sides.roundToPx()
            else boundWidth(own, fixed ?: item.maxIntrinsicWidth(Constraints.Infinity))
            Cell(node, item, share, basis)
        }
        val lines = if (style.wrap && bounded) lines(all, room, gap) else listOf(all)
        val rows = lines.map { line ->
            val gaps = gap * (line.size - 1)
            val widths = if (bounded) widths(line, room - gaps) else line.map { it.basis }
            val tallest = if (style.align == "Stretch") heights(line.map { it.item }, widths) else 0
            val cells = line.zip(widths).associateTo(LinkedHashMap()) { (cell, width) ->
                cell to if (cell.stretches) null else cell.item.measure(Constraints(width, width, tallest, max(tallest, limits.maxHeight)))
            }
            val tall = max(cells.values.maxOfOrNull { it?.height ?: 0 } ?: 0, if (lines.size == 1) limits.minHeight else 0)
            val all = line.zip(widths) { cell, width -> cells[cell] ?: cell.item.measure(Constraints.fixed(width, tall)) }
            all to widths.sum() + gaps
        }
        val tall = rows.map { (cells, _) -> cells.maxOfOrNull { it.height } ?: 0 }
        val width = limits.constrainWidth(rows.maxOf { it.second })
        val height = max(tall.sum() + gap * (rows.size - 1), limits.minHeight)
        val align = style.align ?: if (children.any { it.hasList }) "Start" else "Center"
        layout(width, height) {
            var top = 0
            rows.forEachIndexed { index, (cells, used) ->
                val line = if (rows.size == 1) height else tall[index]
                val spare = width - used
                var x = when (style.justify) {
                    "Center" -> spare / 2
                    "End" -> spare
                    else -> 0
                }
                cells.forEach { cell ->
                    val y = when (align) {
                        "Start", "Stretch" -> 0
                        "End" -> line - cell.height
                        else -> (line - cell.height) / 2
                    }
                    cell.placeRelative(x, top + y)
                    x += cell.width + gap + if (style.justify == "Between") max(0, spare) / max(1, cells.size - 1) else 0
                }
                top += line + gap
            }
        }
    }
}

private class Cell(val node: Node, val item: Measurable, val share: Float?, val basis: Int) {
    val shrinks = node.kind !in rigid && node.look.percent == null
    val stretches = node.look.stretch
}

private fun lines(cells: List<Cell>, room: Int, gap: Int): List<List<Cell>> {
    val lines = mutableListOf(mutableListOf<Cell>())
    var used = 0
    cells.forEach {
        if (lines.last().isNotEmpty() && used + it.basis > room) {
            lines.add(mutableListOf())
            used = 0
        }
        lines.last().add(it)
        used += it.basis + gap
    }
    return lines
}

private fun Density.widths(cells: List<Cell>, room: Int): List<Int> {
    val widths = cells.associateWith { it.basis }.toMutableMap()
    var (growing, still) = cells.partition { it.share != null }
    val (flexible, fixed) = still.partition { it.shrinks || cells.size == 1 }
    var left = room - (fixed + growing).sumOf { it.basis }
    flexible.sortedBy { it.basis }.forEachIndexed { index, cell ->
        val most = max(0, left / (flexible.size - index))
        widths[cell] = boundWidth(cell.node.look, cell.basis.coerceAtMost(most))
        left -= widths.getValue(cell)
    }
    while (growing.isNotEmpty()) {
        val total = growing.sumOf { it.share!!.toDouble() }
        val ideal = growing.associateWith { it.basis + (max(0, left) * it.share!! / total).toInt() }
        val bound = ideal.mapValues { (cell, width) -> boundWidth(cell.node.look, width) }
        val excess = bound.values.sum() - ideal.values.sum()
        val settled = growing.filter { excess == 0 || (bound.getValue(it) - ideal.getValue(it)) * excess > 0 }
        settled.forEach {
            widths[it] = bound.getValue(it)
            left -= bound.getValue(it) - it.basis
        }
        growing = growing - settled.toSet()
    }
    return cells.map(widths::getValue)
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
        val rows = children.zip(items).chunked(columns).map { row ->
            val widths = row.map { (node, _) -> boundWidth(node.look, width(node.look, cell) ?: cell) }
            val tallest = heights(row.map { it.second }, widths)
            row.zip(widths) { (_, item), width -> item.measure(Constraints(width, width, tallest)) }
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

private val rigid = setOf("Button", "Icon", "Spinner", "Toggle", "Menu")
private val described = setOf("Field", "Select", "Date", "Checkbox", "Radio")
