package dev.natif

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.*
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.semantics.*
import org.json.JSONObject
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

private const val PRESSED = 0
private const val HOVERED = 1
private const val FOCUSED = 2
private val controls =
    setOf("Button", "Field", "Toggle", "Slider", "Select", "Date", "Checkbox", "Radio", "Segments", "Menu")

internal fun Modifier.touchable(node: Node): Modifier {
    val target = generateSequence(node) { it.parent }.firstOrNull { it.tappable }
    return combinedClickable(
        role = if (node.tappable) Role.Button else null,
        onLongClick = if (node.longPressable) ({ Natif.longPressed(node.id) }) else null,
        onDoubleClick = if (node.doubleTappable) ({ Natif.doubleTapped(node.id) }) else null,
    ) { target?.let { Natif.tap(it.id) } }
}

@Composable
internal fun clicks(node: Node): () -> Unit {
    val scope = rememberCoroutineScope()
    val pause = LocalViewConfiguration.current.doubleTapTimeoutMillis
    var first by remember { mutableStateOf<Job?>(null) }
    if (!node.doubleTappable) return { Natif.tap(node.id) }
    return {
        if (first?.isActive == true) {
            first?.cancel()
            Natif.doubleTapped(node.id)
        } else {
            first = scope.launch {
                delay(pause)
                Natif.tap(node.id)
            }
        }
    }
}

@Composable
internal fun Modifier.holdable(node: Node): Modifier {
    val haptics = LocalHapticFeedback.current
    if (!node.longPressable) return this
    return pointerInput(node) {
        awaitEachGesture {
            awaitFirstDown(false, PointerEventPass.Initial)
            val ended = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                do {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                } while (event.changes.any { it.pressed && !it.isOutOfBounds(size, extendedTouchPadding) })
                true
            }
            if (ended != null) return@awaitEachGesture
            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
            Natif.longPressed(node.id)
            do {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                event.changes.forEach { it.consume() }
            } while (event.changes.any { it.pressed })
        }
    }
}

@Composable
internal fun Modifier.about(node: Node): Modifier {
    val watched = if (node.props["Watched"] == true) watched(node) else this
    val about = node.props["Described"] as JSONObject?
    val tag = node.props["TestId"] as String?
    val grouped = node.props["Grouped"] == true
    val identified: SemanticsPropertyReceiver.() -> Unit = {
        tag?.let {
            testTagsAsResourceId = true
            testTag = it
        }
    }
    if (node.props["Unread"] == true) return watched.clearAndSetSemantics(identified)
    if (node.label == null && about == null && tag == null && !grouped) return watched
    return watched.semantics(grouped) {
        identified()
        node.label?.let { contentDescription = it }
        about?.let { describe(node, it) }
    }
}

private fun SemanticsPropertyReceiver.describe(node: Node, about: JSONObject) {
    when (about.text("part")) {
        "Button", "Link" -> role = Role.Button
        "Heading" -> heading()
        "Image" -> role = Role.Image
        "Checkbox" -> role = Role.Checkbox
        "Tab" -> role = Role.Tab
    }
    val hint = about.text("hint")
    val acts = node.tappable || node.kind == "Button"
    if (acts && hint != null) onClick(hint, null)
    val state = listOfNotNull(about.text("value"), hint.takeUnless { acts })
    if (state.isNotEmpty()) stateDescription = state.joinToString(", ")
    if (!about.isNull("selected")) selected = about.getBoolean("selected")
    if (about.isNull("expanded")) return
    val change = {
        Natif.tap(node.id)
        true
    }
    if (about.getBoolean("expanded")) collapse(action = change) else expand(action = change)
}

@Composable
private fun Modifier.watched(node: Node): Modifier {
    DisposableEffect(node) { onDispose { listOf(PRESSED, HOVERED, FOCUSED).forEach { node.touch(it, false) } } }
    val takesFocus = node.touchable || node.kind in controls
    return onFocusChanged { node.touch(FOCUSED, takesFocus && it.hasFocus) }
        .pointerInput(node) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    if (event.changes.none { it.type == PointerType.Mouse }) continue
                    if (event.type == PointerEventType.Enter) node.touch(HOVERED, true)
                    if (event.type == PointerEventType.Exit) node.touch(HOVERED, false)
                }
            }
        }
        .pointerInput(node) {
            awaitEachGesture {
                val down = awaitFirstDown(false, PointerEventPass.Initial)
                node.touch(PRESSED, true)
                try {
                    do {
                        val change = awaitPointerEvent(PointerEventPass.Final).changes.firstOrNull { it.id == down.id } ?: break
                        val moved = (change.position - down.position).getDistance() > viewConfiguration.touchSlop
                        if (moved && change.isConsumed) break
                        node.touch(PRESSED, change.pressed && !change.isOutOfBounds(size, extendedTouchPadding))
                    } while (change.pressed)
                } finally {
                    node.touch(PRESSED, false)
                }
            }
        }
}
