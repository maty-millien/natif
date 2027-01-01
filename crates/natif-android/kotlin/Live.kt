package dev.natif

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.lazy.LazyListState

object Live {
    private var before = listOf<List<Node>>()

    @JvmStatic fun keep() {
        before = Natif.tabs.map { it.stack.map(Page::node) }
        Natif.tabs.clear()
    }

    @JvmStatic fun restore() {
        before.zip(Natif.tabs).flatMap { (old, tab) -> old.zip(tab.stack) }.forEach { (old, page) ->
            page.node.scroll = ScrollState(old.scroll.value)
            lists(old).zip(lists(page.node)).forEach { (old, new) ->
                new.list = LazyListState(old.list.firstVisibleItemIndex, old.list.firstVisibleItemScrollOffset)
            }
        }
        before = listOf()
    }

    private fun lists(node: Node): List<Node> = if (node.kind == "List") listOf(node) else node.children.flatMap(::lists)
}
