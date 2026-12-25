package com.criapix.fm1droid.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp

/** A control's choices as Native.options gives them. */
data class Choices(val chosen: Int, val names: List<String>) {
  /** the choices whose name holds [text], with their numbers, those of [first] before the others */
  fun matching(text: String, first: Set<String> = emptySet()): List<IndexedValue<String>> =
    names.withIndex().filter { it.value.contains(text.trim(), ignoreCase = true) }.sortedByDescending { it.value in first }

  companion object {
    fun parse(s: String): Choices? {
      val lines = s.split('\n')
      val at = lines[0].toIntOrNull() ?: return null
      return if (lines.size < 2) null else Choices(at, lines.drop(1))
    }
  }
}

/** Every choice of a control, big enough to tap; a long list can be searched. With [onStar], each has a star to tap. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PickSheet(
  title: String, choices: Choices, onChoose: (Int) -> Unit, onDismiss: () -> Unit,
  favourites: Set<String> = emptySet(), onStar: ((String) -> Unit)? = null,
) {
  var search by remember { mutableStateOf("") }
  val stars = remember { favourites } // (the order stays put while the list is open)
  val shown = remember(search, choices) { choices.matching(search, stars) }
  val at = remember { shown.indexOfFirst { it.index == choices.chosen } }
  val grid = rememberLazyGridState(initialFirstVisibleItemIndex = if (stars.isEmpty()) (at - 4).coerceAtLeast(0) else 0)
  ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
    Column(Modifier.fillMaxSize().padding(horizontal = 16.dp)) {
      Text(title, style = MaterialTheme.typography.titleLarge)
      if (choices.names.size > 40 && choices.names.any { it.toFloatOrNull() == null }) {
        OutlinedTextField(search, { search = it }, Modifier.fillMaxWidth().padding(top = 8.dp), label = { Text("Search") }, singleLine = true)
      }
      LazyVerticalGrid(GridCells.Adaptive(if (onStar != null) 200.dp else 150.dp), Modifier.padding(top = 8.dp), state = grid) {
        itemsIndexed(shown) { _, (i, name) ->
          val on = i == choices.chosen
          Surface(
            color = if (on) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surfaceVariant,
            shape = RoundedCornerShape(12.dp),
            modifier = Modifier.padding(4.dp).semantics { selected = on }.clickable { onChoose(i); onDismiss() },
          ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
              Text(name, Modifier.weight(1f).heightIn(min = 48.dp).padding(horizontal = 14.dp, vertical = 14.dp), maxLines = 1, overflow = TextOverflow.Ellipsis)
              if (onStar != null) {
                val star = name in favourites
                Text(
                  if (star) "★" else "☆",
                  Modifier.clickable(onClickLabel = if (star) "Remove from favourites" else "Add to favourites") { onStar(name) }
                    .size(48.dp).wrapContentSize(),
                  color = if (star) Color(0xFFFFB52E) else LocalContentColor.current,
                )
              }
            }
          }
        }
      }
    }
  }
}
