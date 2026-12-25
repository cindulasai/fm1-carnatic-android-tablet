package com.criapix.fm1droid.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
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

@OptIn(ExperimentalMaterial3Api::class, androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
fun SettingsSheet(player: Instrument, onAwake: (Boolean) -> Unit, onDismiss: () -> Unit) {
  val state by player.state.collectAsState()
  var confirmErase by remember { mutableStateOf(false) }

  ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
    Column(Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
      Text("Settings", style = MaterialTheme.typography.titleLarge)

      Text("Latency", style = MaterialTheme.typography.titleMedium)
      Text(
        "Automatic starts with the smallest audio reserve this device can handle and only raises it if the sound drops out. " +
          "Current reserve: ${"%.1f".format(state.lead * 1000f / 44_100f)} ms.",
        style = MaterialTheme.typography.bodySmall,
      )
      FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilterChip(selected = state.autoLead, onClick = { player.setLead(0) }, label = { Text("Automatic") })
        listOf("Low" to 384, "Normal" to 768, "Safe" to 1536).forEach { (label, frames) ->
          FilterChip(selected = !state.autoLead && state.lead == frames, onClick = { player.setLead(frames) }, label = { Text(label) })
        }
      }

      var haptics by remember { mutableStateOf(player.prefs.haptics) }
      var level by remember { mutableStateOf(player.prefs.hapticLevel) }
      Text("Touch feedback", style = MaterialTheme.typography.titleMedium)
      Text("Vibrates when you press keys and buttons, and on each step of a slider or knob (MASTER is continuous and does not vibrate).", style = MaterialTheme.typography.bodySmall)
      androidx.compose.foundation.layout.Row(
        verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
      ) {
        androidx.compose.material3.Switch(checked = haptics, onCheckedChange = { haptics = it; player.prefs.haptics = it })
        Text(if (haptics) "On" else "Off")
      }
      if (haptics) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        listOf("Light" to 0, "Normal" to 1, "Strong" to 2).forEach { (label, l) ->
          FilterChip(selected = level == l, onClick = { level = l; player.prefs.hapticLevel = l }, label = { Text(label) })
        }
      }

      var awake by remember { mutableStateOf(player.prefs.awake) }
      Text("Screen", style = MaterialTheme.typography.titleMedium)
      androidx.compose.foundation.layout.Row(
        verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
      ) {
        androidx.compose.material3.Switch(checked = awake, onCheckedChange = { awake = it; onAwake(it) })
        Text("Keep the screen on while the app is open")
      }

      Text("Saved data", style = MaterialTheme.typography.titleMedium)
      OutlinedButton(onClick = { confirmErase = true }) { Text("Erase saved data") }

      Text("Performance", style = MaterialTheme.typography.titleMedium)
      Text("Work: ${"%.1f".format(state.load * 100)}% of one processor core · audio dropouts: ${state.starvedPerSec}/s")
      state.audio?.let { a ->
        Text(
          "Audio output: ${a.rate} Hz · blocks of ${a.burst} · buffer of ${a.buffer} · " +
            (if (a.lowLatency) "low latency" else "normal latency") + " · underruns: ${a.xruns} · delay about " +
            "%.0f".format(state.lead * 1000f / 44_100f + maxOf(a.latencyUs, 0) / 1000f) + " ms",
          style = MaterialTheme.typography.bodySmall,
        )
      }
      Text("")
    }
  }

  if (confirmErase) {
    AlertDialog(
      onDismissRequest = { confirmErase = false },
      title = { Text("Erase saved data?") },
      text = { Text("Every raga's setup, the lessons' scores and the settings go back to how they first were. A backup made before can bring them back.") },
      confirmButton = { TextButton(onClick = { confirmErase = false; player.eraseSaved() }) { Text("Erase") } },
      dismissButton = { TextButton(onClick = { confirmErase = false }) { Text("Cancel") } },
    )
  }
}
