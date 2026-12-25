package com.criapix.fm1droid.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private val HELP = listOf(
  "Play" to "PLAY starts the concert, and stops it.",
  "Choose a raga" to "Tap the middle of the RAGA slider for the whole list. A star keeps a raga at the top. Or ⋮, Ragas, from any page.",
  "Sliders" to "Tap the name for the list, drag across it to run through the values, or use − and +; hold them to go on. With knobs, drag up or right.",
  "Keys" to "The lower row sings the raga's swaras; dots above or below mark the octave. The upper row plays its phrases, then UP and DOWN the scale. OCT− and OCT+ move the keys.",
  "FX" to "The sound of the lead and the accompanists.",
  "SEL" to "The mix: tanpura, mridangam, lead, reverb.",
  "ENV" to "The next letter in the list of ragas.",
  "LFO" to "Lessons.",
  "EDIT" to "The guide to the raga.",
  "GLO" to "The raga's phrases.",
  "ARP and SEQ" to "The tanpura and the tala by themselves.",
  "REC" to "Practice.",
  "HOME" to "Back to the concert.",
  "SAVE" to "Keeps this raga's setup: its knobs, mix, sound and octave come back with it.",
  "Sleep timer" to "In ⋮: the music fades out and stops, and the screen may go dark.",
  "MIDI keyboard" to "Plug it in: its keys from F3 to G5 are the FM-1's. In ⋮, MIDI keyboard, its knobs and buttons can work the panel too.",
)

@Composable
fun HelpSheet(onDismiss: () -> Unit) = TextSheet("Help", HELP, onDismiss)

@Composable
fun PrivacySheet(onDismiss: () -> Unit) {
  val context = LocalContext.current
  val assets = context.assets
  val version = remember { context.packageManager.getPackageInfo(context.packageName, 0).versionName }
  val licences by produceState(emptyList<Pair<String, String>>()) {
    value = withContext(Dispatchers.IO) {
      runCatching {
        fun read(name: String) = assets.open(name).bufferedReader().use { it.readText() }
        listOf("Built from" to read("SOURCE")) + assets.list("licenses").orEmpty().sorted().filter { it.endsWith(".txt") || it.endsWith(".md") }.map { it to read("licenses/$it") }
      }.getOrDefault(emptyList())
    }
  }
  TextSheet("Privacy and about", listOf(
    "Nothing leaves this device" to "The app has no Internet permission, so Android itself keeps it offline. No accounts, no ads, no tracking.",
    "What it may do" to "Vibrate. That is its only permission: it cannot see your files, camera, microphone, contacts or location. Back up and Restore see only the one file you pick.",
    "What is kept" to "Your settings, in the app's own private storage. They go when you uninstall it, and they are not in cloud backups.",
    "FM1 Carnatic for Android $version" to "Free software, GPL-3.0-only, with no warranty. The instrument is FM1 Carnatic, built on Felucca (Leo Kuroshita, " +
      "Hügelton Instruments) and the works its licence notes name. The app is based on fm1droid, © criapix, and draws the panel with code of fm1-emu, " +
      "© Joakim Eriksson and contributors, both under the MIT licence. M-VAVE and FM-1 are trademarks of their owners; this app is not affiliated with them.",
  ) + licences, onDismiss)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TextSheet(title: String, parts: List<Pair<String, String>>, onDismiss: () -> Unit) {
  ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
    LazyColumn(Modifier.padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
      item { Text(title, style = MaterialTheme.typography.titleLarge) }
      items(parts) { (head, text) ->
        Column {
          Text(head, style = MaterialTheme.typography.titleMedium)
          Text(text, style = MaterialTheme.typography.bodyMedium)
        }
      }
      item { Text("") }
    }
  }
}
