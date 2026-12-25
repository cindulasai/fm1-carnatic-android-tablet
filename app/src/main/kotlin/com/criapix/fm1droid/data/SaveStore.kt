package com.criapix.fm1droid.data

import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/** The instrument's settings on disk, and the ones before them in case a write went wrong. */
class SaveStore(private val dir: File) {
  init { dir.mkdirs() }

  private val file = File(dir, "carnatic.flash")
  private val prev = File(dir, "carnatic.flash.prev")

  /** The newest first; the reader takes the first that is sound. */
  fun candidates(): List<ByteArray> = listOf(file, prev).filter { it.isFile }.mapNotNull { runCatching { it.readBytes() }.getOrNull() }

  /** On the disk before it takes the old one's place: a power cut leaves the one or the other, whole. */
  fun write(records: ByteArray) {
    if (records.isEmpty()) return
    val tmp = File(dir, "carnatic.flash.tmp")
    FileOutputStream(tmp).use { it.write(records); it.fd.sync() }
    if (file.isFile) Files.move(file.toPath(), prev.toPath(), StandardCopyOption.REPLACE_EXISTING)
    Files.move(tmp.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
  }

  fun clear() { file.delete(); prev.delete() }

  /**
   * Versions before 2.0 kept a save per firmware, `<id>.flash`, and listed the firmwares in [firmwares]/index.json.
   * The one that came with the app is taken over (its sectors are the same); the old files stay as they are.
   */
  fun adopt(firmwares: File) {
    if (file.isFile) return
    val index = File(firmwares, "index.json").takeIf { it.isFile }?.runCatching { readText() }?.getOrNull() ?: return
    val last = File(firmwares, "last_used").takeIf { it.isFile }?.runCatching { readText().trim() }?.getOrNull()
    Regex("\\{[^{}]*\\}").findAll(index).map { it.value }
      .filter { Regex("\"source\"\\s*:\\s*\"bundled\"").containsMatchIn(it) }
      .mapNotNull { Regex("\"id\"\\s*:\\s*\"([0-9a-f]{16})\"").find(it)?.groupValues?.get(1) }
      .sortedByDescending { it == last }
      .map { File(dir, "$it.flash") }.firstOrNull { it.isFile && it.length() > 0 }
      ?.let { runCatching { write(it.readBytes()) } }
  }
}
