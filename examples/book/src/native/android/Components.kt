package dev.natif

import androidx.compose.material3.Slider
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

val components: Map<String, @Composable (value: String, send: (String) -> Unit, modifier: Modifier) -> Unit> = mapOf(
    "Slider" to { value, send, modifier ->
        Slider(value.toFloatOrNull() ?: 0f, { send(it.toString()) }, modifier)
    },
)
