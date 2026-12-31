package dev.natif

import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject

@Composable
internal fun SearchField(page: Node, placeholder: String) {
    Typing(page)
    TextField(
        state = page.field,
        modifier = Modifier.fillMaxWidth().padding(16.dp, 0.dp, 16.dp, 8.dp),
        placeholder = { Text(placeholder) },
        leadingIcon = { Icon(icon("Search"), null) },
        trailingIcon = {
            if (page.field.text.isNotEmpty()) IconButton(page.field::clearText) { Icon(icon("Close"), "Clear") }
        },
        lineLimits = TextFieldLineLimits.SingleLine,
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        shape = CircleShape,
        colors = TextFieldDefaults.colors(
            focusedIndicatorColor = Color.Transparent,
            unfocusedIndicatorColor = Color.Transparent,
        ),
    )
}

@Composable
private fun Typing(node: Node) {
    LaunchedEffect(node) { snapshotFlow { node.field.text.toString() }.collect { node.typed() } }
}

@Composable
internal fun FieldView(node: Node, style: Style, modifier: Modifier) {
    Typing(node)
    val submit = KeyboardActionHandler { hideKeyboard ->
        node.typed()
        Natif.submitted(node.id)
        hideKeyboard()
    }
    val keyboard = when (node.props["Input"]) {
        "Email" -> KeyboardType.Email
        "Number" -> KeyboardType.Decimal
        "Url" -> KeyboardType.Uri
        "Password" -> KeyboardType.Password
        else -> KeyboardType.Text
    }
    val multiline = node.props["Input"] == "Multiline"
    val options = KeyboardOptions(
        keyboardType = keyboard,
        imeAction = if (multiline) ImeAction.Default else ImeAction.Done,
    )
    val touches = remember { MutableInteractionSource() }
    val focused by touches.collectIsFocusedAsState()
    val visible = remember { BringIntoViewRequester() }
    val keyboardHeight = WindowInsets.ime.getBottom(LocalDensity.current)
    LaunchedEffect(focused, keyboardHeight) { if (focused) visible.bringIntoView() }
    val shape = style.shapeOr(OutlinedTextFieldDefaults.shape)
    val stroke = style.stroke()?.takeUnless { focused }
    val bordered = modifier.bringIntoViewRequester(visible)
        .then(if (stroke == null) Modifier else Modifier.border(stroke, shape))
    val color = style.color?.now() ?: Color.Unspecified
    val background = style.background?.now() ?: Color.Unspecified
    val colors = OutlinedTextFieldDefaults.colors(
        focusedTextColor = color,
        unfocusedTextColor = color,
        focusedContainerColor = background,
        unfocusedContainerColor = background,
        disabledContainerColor = background,
        unfocusedBorderColor = if (stroke == null) Color.Unspecified else Color.Transparent,
        disabledBorderColor = if (stroke == null) Color.Unspecified else Color.Transparent,
    )
    val padding = style.paddingOr(OutlinedTextFieldDefaults.contentPadding())
    if (keyboard == KeyboardType.Password) {
        OutlinedSecureTextField(
            node.field,
            bordered.semantics { contentType = ContentType.Password },
            node.enabled,
            textStyle = font(style),
            placeholder = { Text(node.placeholder) },
            keyboardOptions = options,
            onKeyboardAction = submit,
            shape = shape,
            colors = colors,
            contentPadding = padding,
            interactionSource = touches,
        )
    } else {
        OutlinedTextField(
            node.field,
            if (keyboard == KeyboardType.Email) bordered.semantics { contentType = ContentType.EmailAddress } else bordered,
            node.enabled,
            textStyle = font(style),
            placeholder = { Text(node.placeholder) },
            keyboardOptions = options,
            onKeyboardAction = if (multiline) null else submit,
            lineLimits = if (multiline) TextFieldLineLimits.MultiLine(3, 8) else TextFieldLineLimits.SingleLine,
            shape = shape,
            colors = colors,
            contentPadding = padding,
            interactionSource = touches,
        )
    }
}

@Composable
private fun PickerButton(node: Node, style: Style, modifier: Modifier, value: String?, icon: String, open: () -> Unit) {
    val theme = MaterialTheme.colorScheme
    val muted = if (value == null && node.enabled) theme.onSurfaceVariant else Color.Unspecified
    OutlinedButton(
        open,
        modifier.heightIn(min = 56.dp).semantics { stateDescription = value ?: node.placeholder },
        node.enabled,
        style.shapeOr(OutlinedTextFieldDefaults.shape),
        ButtonDefaults.outlinedButtonColors(
            style.background?.now() ?: Color.Transparent,
            style.color?.now() ?: theme.onSurface,
            style.background?.now() ?: Color.Transparent,
        ),
        border = style.stroke() ?: BorderStroke(1.dp, theme.outline),
        contentPadding = style.paddingOr(PaddingValues(16.dp)),
    ) {
        Text(value ?: node.placeholder, Modifier.weight(1f), muted, style = font(style))
        Icon(icon(icon), null)
    }
}

@Composable
internal fun SelectView(node: Node, style: Style, modifier: Modifier) {
    var open by remember { mutableStateOf(false) }
    val options = (node.props["Options"] as JSONArray).items<String>()
    val choice = node.props["Choice"] as? Int
    Box(modifier, propagateMinConstraints = true) {
        PickerButton(node, style, Modifier, choice?.let(options::get), "Down") { open = true }
        DropdownMenu(open, { open = false }) {
            options.forEachIndexed { index, option ->
                DropdownMenuItem(
                    { Text(option) },
                    {
                        open = false
                        node.props["Choice"] = index
                        Natif.chosen(node.id, index)
                    },
                    trailingIcon = { if (index == choice) Icon(icon("Check"), null) },
                )
            }
        }
    }
}

private const val DAY = 86_400_000L

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun DateView(node: Node, style: Style, modifier: Modifier) {
    var open by rememberSaveable { mutableStateOf(false) }
    val date = (node.props["Value"] as String?)?.ifEmpty { null }?.let(LocalDate::parse)
    val text = date?.format(DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM))
    PickerButton(node, style, modifier, text, "Calendar") { open = true }
    if (!open) return
    val picker = rememberDatePickerState(date?.let { it.toEpochDay() * DAY })
    DatePickerDialog(
        onDismissRequest = { open = false },
        confirmButton = {
            TextButton({
                open = false
                picker.selectedDateMillis?.let { node.change(LocalDate.ofEpochDay(it.floorDiv(DAY)).toString()) }
            }) { Text(stringResource(android.R.string.ok)) }
        },
        dismissButton = {
            TextButton({ open = false }) { Text(stringResource(android.R.string.cancel)) }
        },
    ) { DatePicker(picker) }
}

@Composable
internal fun SliderView(node: Node, style: Style, modifier: Modifier) {
    val range = node.props["Range"] as? JSONObject ?: return
    val (min, max, step) = listOf("min", "max", "step").map(range::getDouble)
    var dragged by remember { mutableStateOf<Double?>(null) }
    val accent = style.color?.now() ?: MaterialTheme.colorScheme.primary
    Slider(
        value = (dragged ?: (node.props["Number"] as? Number)?.toDouble() ?: min).toFloat(),
        onValueChange = {
            val value = if (step == 0.0) it.toDouble() else min + ((it - min) / step).roundToInt() * step
            if (value != dragged) Natif.slid(node.id, value)
            dragged = value
        },
        modifier = modifier,
        enabled = node.enabled,
        valueRange = min.toFloat()..max.toFloat(),
        steps = if (step == 0.0) 0 else (((max - min) / step).roundToInt() - 1).coerceAtLeast(0),
        onValueChangeFinished = { dragged = null },
        colors = SliderDefaults.colors(thumbColor = accent, activeTrackColor = accent),
    )
}
