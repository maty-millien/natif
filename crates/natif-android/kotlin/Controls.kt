package dev.natif

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.json.JSONArray
import org.json.JSONObject

private fun choose(node: Node, index: Int) {
    node.props["Choice"] = index
    Natif.chosen(node.id, index)
}

@Composable
private fun ChoiceRow(node: Node, style: Style, modifier: Modifier, label: String, mark: @Composable (Color) -> Unit) {
    val theme = MaterialTheme.colorScheme
    val color = style.color?.now() ?: theme.onBackground
    Row(modifier.heightIn(min = 48.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        mark(if (node.error == null) theme.onSurfaceVariant else theme.error)
        Text(label, color = if (node.enabled || style.disabled) color else color.copy(alpha = 0.38f), style = font(style))
    }
}

@Composable
internal fun CheckboxView(node: Node, style: Style, modifier: Modifier) {
    val on = node.props["On"] == true
    Described(node, style, modifier) { inner ->
        val change = { value: Boolean ->
            node.props["On"] = value
            Natif.toggled(node.id, value)
        }
        val row = inner.toggleable(on, node.enabled, Role.Checkbox, onValueChange = change)
        ChoiceRow(node, style, row, node.text) { mark ->
            Checkbox(on, null, enabled = node.enabled, colors = CheckboxDefaults.colors(uncheckedColor = mark))
        }
    }
}

@Composable
internal fun RadioView(node: Node, style: Style, modifier: Modifier) {
    val options = (node.props["Options"] as JSONArray).items<String>()
    Described(node, style, modifier) { inner ->
        Column(inner.selectableGroup()) {
            options.forEachIndexed { index, label ->
                val on = index == node.props["Choice"]
                val row = Modifier.fillMaxWidth().selectable(on, node.enabled, Role.RadioButton) { choose(node, index) }
                ChoiceRow(node, style, row, label) { mark ->
                    RadioButton(on, null, enabled = node.enabled, colors = RadioButtonDefaults.colors(unselectedColor = mark))
                }
            }
        }
    }
}

@Composable
internal fun SegmentsView(node: Node, modifier: Modifier) {
    val options = (node.props["Options"] as JSONArray).items<String>()
    SingleChoiceSegmentedButtonRow(modifier) {
        options.forEachIndexed { index, label ->
            SegmentedButton(
                index == node.props["Choice"],
                { choose(node, index) },
                SegmentedButtonDefaults.itemShape(index, options.size),
                enabled = node.enabled,
            ) { Text(label, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        }
    }
}

@Composable
internal fun ProgressView(node: Node, style: Style, modifier: Modifier) {
    val part = (node.props["Number"] as? Number)?.toFloat() ?: 0f
    val color = style.color?.now() ?: MaterialTheme.colorScheme.primary
    LinearProgressIndicator({ part.coerceIn(0f, 1f) }, modifier, color)
}

@Composable
internal fun MenuView(node: Node, style: Style, modifier: Modifier) {
    var open by remember { mutableStateOf(false) }
    Box(modifier, propagateMinConstraints = true) {
        ButtonView(node, style, Modifier) { open = true }
        Choices(node, open) { open = false }
    }
}

@Composable
internal fun ActionView(action: Node) {
    var open by remember { mutableStateOf(false) }
    val badge = action.props["Badge"] as? String
    val tap = { if ("Items" in action.props) open = true else Natif.tap(action.id) }
    Box {
        IconButton(tap, enabled = action.enabled) {
            BadgedBox({ badge?.let { CountBadge(it) } }) { Icon(icon(action.icon!!), action.label) }
        }
        Choices(action, open) { open = false }
    }
}

@Composable
internal fun CountBadge(text: String) = if (text.isEmpty()) Badge() else Badge { Text(text) }

@Composable
private fun Choices(node: Node, open: Boolean, close: () -> Unit) {
    val items = (node.props["Items"] as JSONArray?)?.items<JSONObject>() ?: return
    var inside by remember(open) { mutableStateOf(emptyList<JSONObject>()) }
    val theme = MaterialTheme.colorScheme
    DropdownMenu(open, close) {
        inside.lastOrNull()?.let {
            DropdownMenuItem(
                { Text(it.getString("title"), color = theme.onSurfaceVariant) },
                { inside = inside.dropLast(1) },
                leadingIcon = { Icon(icon("Back"), Languages.word("Back")) },
            )
            HorizontalDivider()
        }
        (inside.lastOrNull()?.getJSONArray("items")?.items<JSONObject>() ?: items).forEach { item ->
            val nested = item.getJSONArray("items").length() > 0
            val colors = if (item.getBoolean("danger")) MenuDefaults.itemColors(theme.error, theme.error) else MenuDefaults.itemColors()
            val mark = if (nested) "Next" else if (item.getBoolean("checked")) "Check" else null
            DropdownMenuItem(
                { Text(item.getString("title")) },
                {
                    if (nested) {
                        inside = inside + item
                    } else {
                        close()
                        Natif.chosen(node.id, item.getInt("index"))
                    }
                },
                leadingIcon = if (item.isNull("icon")) null else ({ Icon(icon(item.get("icon")), null) }),
                trailingIcon = mark?.let { { Icon(icon(it), null) } },
                modifier = if (mark == "Check") Modifier.semantics { selected = true } else Modifier,
                enabled = item.getBoolean("enabled"),
                colors = colors,
            )
        }
    }
}
