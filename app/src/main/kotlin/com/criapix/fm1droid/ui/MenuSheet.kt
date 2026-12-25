package com.criapix.fm1droid.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.criapix.fm1droid.Instrument
import java.time.LocalDate

enum class Page { RAGAS, MIDI, SETTINGS, HELP, PRIVACY }

/** What the ⋮ button opens. */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun MenuSheet(
  player: Instrument, midiDevices: Int, knobs: Boolean, onKnobs: (Boolean) -> Unit, onOpen: (Page) -> Unit, onDismiss: () -> Unit,
) {
  val state by player.state.collectAsState()
  var confirm by remember { mutableStateOf(false) }
  val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
    if (uri != null) player.backUp(uri)
    onDismiss()
  }
  val open = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
    if (uri != null) player.restore(uri)
    onDismiss()
  }
  ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
      Row2 {
        Tile("Ragas", "All 151, search and favourites") { onOpen(Page.RAGAS) }
        Tile("Surprise me", "Any raga, by chance") { player.surprise(); onDismiss() }
        Tile("Stop all sound", "Ends the music and every note") { player.quiet(); onDismiss() }
      }
      Section("Controls")
      FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilterChip(selected = !knobs, onClick = { onKnobs(false) }, label = { Text("Sliders") })
        FilterChip(selected = knobs, onClick = { onKnobs(true) }, label = { Text("Knobs") })
      }
      Section("Sleep timer" + (state.sleepLeft?.let { ": $it min left" } ?: ""))
      FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilterChip(selected = state.sleepLeft == null, onClick = { player.sleepAfter(null) }, label = { Text("Off") })
        listOf(15, 30, 45, 60, 90).forEach { m ->
          FilterChip(selected = false, onClick = { player.sleepAfter(m) }, label = { Text("$m min") })
        }
      }
      Row2 {
        Tile("Back up", "All settings into a file") {
          runCatching { save.launch("fm1-carnatic-${LocalDate.now()}.fm1backup") }.onFailure { player.notice("This device has no file picker") }
        }
        Tile("Restore", "Settings from a backup file") { confirm = true }
        Tile("MIDI keyboard", if (midiDevices == 0) "None connected" else "$midiDevices connected") { onOpen(Page.MIDI) }
      }
      Row2 {
        Tile("Help", "How everything works") { onOpen(Page.HELP) }
        Tile("Settings", "Sound, touch, screen") { onOpen(Page.SETTINGS) }
        Tile("Privacy and about", "What this app can and cannot do") { onOpen(Page.PRIVACY) }
      }
      Text("")
    }
  }
  if (confirm) AlertDialog(
    onDismissRequest = { confirm = false },
    title = { Text("Restore a backup?") },
    text = { Text("The settings and ragas saved in the app now are replaced by the backup's.") },
    confirmButton = {
      TextButton(onClick = {
        confirm = false
        runCatching { open.launch(arrayOf("*/*")) }.onFailure { player.notice("This device has no file picker") }
      }) { Text("Choose the file") }
    },
    dismissButton = { TextButton(onClick = { confirm = false }) { Text("Cancel") } },
  )
}

@Composable
private fun Section(title: String) = Text(title, style = MaterialTheme.typography.titleSmall)

@Composable
private fun Row2(content: @Composable androidx.compose.foundation.layout.RowScope.() -> Unit) =
  androidx.compose.foundation.layout.Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), content = content)

@Composable
private fun androidx.compose.foundation.layout.RowScope.Tile(title: String, about: String, onClick: () -> Unit) {
  Surface(onClick = onClick, shape = RoundedCornerShape(14.dp), color = MaterialTheme.colorScheme.surfaceVariant, modifier = Modifier.weight(1f)) {
    Column(Modifier.heightIn(min = 72.dp).padding(12.dp)) {
      Text(title, style = MaterialTheme.typography.titleMedium)
      Text(about, style = MaterialTheme.typography.bodySmall)
    }
  }
}
