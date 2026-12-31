package dev.natif

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import kotlin.math.max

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
                    child.kind in rigid || own?.width != null -> Modifier
                    stretch -> Modifier.widthIn(max = own?.maxWidth ?: Dp.Unspecified).fillMaxWidth()
                    else -> natural(child)
                }
                NodeView(child, grow.then(if (child.fills) Modifier else gutter).then(width))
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
        val widths = widths(children, items, limits.maxWidth - gap * (items.size - 1), limits.hasBoundedWidth)
        val tallest = if (style.align == "Stretch") heights(items, widths) else 0
        val cells = items.mapIndexed { index, item ->
            item.measure(Constraints(widths[index], widths[index], tallest, limits.maxHeight))
        }
        val used = widths.sum() + gap * (items.size - 1)
        val width = max(used, limits.minWidth)
        val height = max(cells.maxOfOrNull { it.height } ?: 0, limits.minHeight)
        val spare = width - used
        layout(width, height) {
            var x = when (style.justify) {
                "Center" -> spare / 2
                "End" -> spare
                else -> 0
            }
            cells.forEach { cell ->
                val y = when (style.align) {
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
    val growing = nodes.indices.filter { bounded && nodes[it].style?.grow == true }.toSet()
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

private val rigid = setOf("Button", "Icon", "Spinner", "Toggle")
