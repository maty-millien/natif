package dev.kit

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

class Element(val kind: String) {
    var text by mutableStateOf("")
    var count by mutableIntStateOf(0)
}

object Kit {
    val elements = mutableStateListOf<Element>()

    init {
        System.loadLibrary("recettes")
        start()
    }

    @JvmStatic external fun start()
    @JvmStatic external fun tap(id: Int)
    @JvmStatic external fun row(id: Int, index: Int): String

    @JvmStatic fun add(id: Int, kind: String) = elements.add(id, Element(kind))
    @JvmStatic fun text(id: Int, text: String) { elements[id].text = text }
    @JvmStatic fun count(id: Int, count: String) { elements[id].count = count.toInt() }
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val colors = if (isSystemInDarkTheme()) darkColorScheme(primary = Color(0xFF60A5FA), onPrimary = Color.Black)
                else lightColorScheme(primary = Color(0xFF2563EB))
            MaterialTheme(colors) { Screen() }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Screen() {
    val title = Kit.elements.firstOrNull { it.kind == "Title" }?.text.orEmpty()
    Scaffold(topBar = { TopAppBar(title = { Text(title) }) }) { padding ->
        Column(Modifier.padding(padding).padding(horizontal = 16.dp), Arrangement.spacedBy(12.dp)) {
            Kit.elements.forEachIndexed { id, element ->
                when (element.kind) {
                    "Text" -> Text(element.text)
                    "Button" -> Button({ Kit.tap(id) }) { Text(element.text) }
                    "List" -> LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
                        items(element.count) { Text(Kit.row(id, it), Modifier.padding(vertical = 12.dp)) }
                    }
                }
            }
        }
    }
}
