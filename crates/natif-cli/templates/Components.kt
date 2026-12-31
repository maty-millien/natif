package dev.natif

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

val components: Map<String, @Composable (value: String, send: (String) -> Unit, modifier: Modifier) -> Unit> = emptyMap()
