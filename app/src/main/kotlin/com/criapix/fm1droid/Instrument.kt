package com.criapix.fm1droid

import android.app.Application
import android.net.Uri
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.criapix.fm1droid.data.Prefs
import com.criapix.fm1droid.data.SaveStore
import com.criapix.fm1droid.ui.Choices
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File
import java.io.InputStream

data class PlayerState(
  /** time spent making sound over the time it lasts */
  val load: Float = 0f,
  val starvedPerSec: Long = 0,
  val lead: Int = 768,
  val autoLead: Boolean = true,
  val audio: AudioInfo? = null,
  /** minutes left of the sleep timer; null: off */
  val sleepLeft: Int? = null,
  /** the sleep timer ran out and nobody has touched the app since: the screen may go dark */
  val asleep: Boolean = false,
  /** one line for the person, gone after a while */
  val notice: String? = null,
  val favourites: Set<String> = emptySet(),
)

/** The instrument for as long as the app lives: power, sound, settings on disk, and what the menu does. */
class Instrument(app: Application) : AndroidViewModel(app) {
  private val saves = SaveStore(File(app.filesDir, "saves"))
  val prefs = Prefs(app)

  private val _state = MutableStateFlow(PlayerState(
    lead = if (prefs.lead > 0) prefs.lead else 768, autoLead = prefs.lead == 0, favourites = prefs.favourites,
  ))
  val state: StateFlow<PlayerState> = _state

  private val disk = Mutex()
  private var savedRev = 0
  private var monitor: Job? = null
  private var sleep: Job? = null
  private var noticeJob: Job? = null
  /** the automatic lead in effect; recomputed when the audio stream opens */
  @Volatile private var autoLead = 768
  /** monitor ticks to ignore: the ring is empty at the start, that is not a dropout */
  @Volatile private var settle = 0

  init {
    saves.adopt(File(app.filesDir, "firmwares"))
    if (saves.candidates().none(Native::boot)) Native.boot(ByteArray(0))
    savedRev = Native.flashRev()
    Native.pot(prefs.pot)
  }

  // ---- sound

  private fun effectiveLead() = if (prefs.lead > 0) prefs.lead else autoLead

  /** A new stream (the first, or after the output device changed): start the automatic lead over. */
  private fun resetAutoLead() {
    val a = AudioInfo.of(Native.audioInfo())
    autoLead = if (a != null) LeadPolicy.initial(a.burst, a.rate) else 768
    settle = 2
    Native.setLead(effectiveLead())
    _state.update { it.copy(lead = effectiveLead(), autoLead = prefs.lead == 0, audio = a) }
  }

  /** [frames] 0 = automatic. */
  fun setLead(frames: Int) {
    prefs.lead = frames
    Native.setLead(effectiveLead())
    _state.update { it.copy(lead = effectiveLead(), autoLead = frames == 0) }
  }

  fun onStart() {
    Native.audioStart()
    resetAutoLead()
    monitor?.cancel()
    monitor = viewModelScope.launch(Dispatchers.IO) {
      var lastStarved = Native.starved()
      while (isActive) {
        delay(1000)
        val info = AudioInfo.of(Native.audioInfo()) // also the AAudio buffer's tuning step
        // no stream: another app held the sound, or the headphones went; tried again each second until it opens
        if (Native.audioLost() || info == null) { Native.audioStop(); Native.audioStart(); resetAutoLead() }
        val s = Native.starved()
        val per = s - lastStarved
        lastStarved = s
        if (settle > 0) settle--
        else if (per > 0 && prefs.lead == 0 && autoLead < LeadPolicy.MAX) {
          autoLead = LeadPolicy.raised(autoLead)
          Native.setLead(autoLead)
        }
        _state.update { it.copy(load = Native.load(), starvedPerSec = per, lead = effectiveLead(), audio = info) }
        flush()
      }
    }
  }

  fun onStop() {
    monitor?.cancel()
    prefs.pot = Native.potNow().takeIf { sleep?.isActive != true || !fading } ?: prefs.pot
    Native.releaseAll()
    viewModelScope.launch(Dispatchers.IO) { flush() }
    Native.audioStop()
  }

  // ---- settings on disk

  private suspend fun flush() = disk.withLock {
    val rev = Native.flashRev()
    if (rev == savedRev) return@withLock
    val records = Native.flashSnapshot() ?: return@withLock
    runCatching { saves.write(records) }
      .onSuccess { savedRev = rev }
      .onFailure { notice("The settings could not be saved: is the storage full?") }
  }

  fun eraseSaved() {
    viewModelScope.launch(Dispatchers.IO) {
      disk.withLock { saves.clear(); Native.boot(ByteArray(0)); savedRev = Native.flashRev() }
      Native.pot(prefs.pot)
      notice("Saved data erased")
    }
  }

  fun backUp(to: Uri) = io("The backup could not be written") {
    val bytes = Native.backup() ?: error("no answer")
    getApplication<Application>().contentResolver.openOutputStream(to, "wt")!!.use { it.write(bytes) }
    "Backup saved"
  }

  fun restore(from: Uri) = io("The file could not be read") {
    val bytes = getApplication<Application>().contentResolver.openInputStream(from)!!.use { it.readAtMost(BACKUP_BYTES) }
    if (bytes == null || !Native.restore(bytes)) "This is not a FM1 Carnatic backup. Nothing was changed."
    else "Backup restored"
  }

  private fun io(problem: String, work: suspend () -> String) {
    viewModelScope.launch(Dispatchers.IO) { notice(runCatching { work() }.getOrDefault(problem)) }
  }

  // ---- the menu

  fun notice(text: String?) {
    noticeJob?.cancel()
    _state.update { it.copy(notice = text) }
    if (text != null) noticeJob = viewModelScope.launch { delay(5000); _state.update { it.copy(notice = null) } }
  }

  private fun tap(id: Int) { Native.key(id, true); Native.key(id, false) }

  /** The list of ragas, from any page: the concert page has it. */
  suspend fun ragas(): Choices? = withContext(Dispatchers.Default) {
    fun list() = if (Native.encName(Panel.RAGA) == "RAGA") Choices.parse(Native.options(Panel.RAGA)) else null
    list()?.let { return@withContext it }
    tap(Panel.HOME)
    repeat(25) { delay(20); list()?.let { return@withContext it } }
    null
  }

  fun surprise() {
    viewModelScope.launch {
      val c = ragas() ?: return@launch
      val i = c.names.indices.filter { it != c.chosen }.randomOrNull() ?: return@launch
      Native.choose(Panel.RAGA, i, c.names[i])
      notice(c.names[i])
    }
  }

  fun star(raga: String) {
    val all = prefs.favourites.let { if (raga in it) it - raga else it + raga }
    prefs.favourites = all
    _state.update { it.copy(favourites = all) }
  }

  /** Let go of everything and end the music. */
  fun quiet() {
    Native.releaseAll()
    if (Native.playing()) tap(Panel.PLAY)
  }

  @Volatile private var fading = false

  /** The music fades out and stops after [minutes]; null: never. */
  fun sleepAfter(minutes: Int?) {
    val volume = if (fading) prefs.pot else Native.potNow()
    if (fading) Native.pot(volume)
    fading = false
    sleep?.cancel()
    _state.update { it.copy(sleepLeft = minutes, asleep = false) }
    if (minutes == null) return
    val end = android.os.SystemClock.elapsedRealtime() + minutes * 60_000L
    sleep = viewModelScope.launch {
      while (true) {
        val left = end - android.os.SystemClock.elapsedRealtime()
        if (left <= 0) break
        _state.update { it.copy(sleepLeft = ((left + 59_999) / 60_000).toInt()) }
        delay(minOf(left, 5000))
      }
      val from = Native.potNow()
      prefs.pot = from
      fading = true
      for (step in FADE_STEPS downTo 0) { Native.pot(from * step / FADE_STEPS); delay(100) }
      quiet()
      delay(500)
      Native.pot(from)
      fading = false
      _state.update { it.copy(sleepLeft = null, asleep = true) }
    }
  }

  fun touched() { if (_state.value.asleep) _state.update { it.copy(asleep = false) } }

  companion object {
    /** core/fm1_native.h, FM1_SAVE_SIZE */
    const val BACKUP_BYTES = 4 + 56 * 4096
    private const val FADE_STEPS = 80 // of 100 ms
  }
}

/** All of a stream of at most [max] bytes; null when there is more. */
fun InputStream.readAtMost(max: Int): ByteArray? {
  val out = java.io.ByteArrayOutputStream()
  val buf = ByteArray(8192)
  while (true) {
    val n = read(buf)
    if (n < 0) return out.toByteArray()
    out.write(buf, 0, n)
    if (out.size() > max) return null
  }
}
