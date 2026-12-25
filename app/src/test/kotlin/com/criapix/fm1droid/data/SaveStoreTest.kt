package com.criapix.fm1droid.data

import com.criapix.fm1droid.readAtMost
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class SaveStoreTest {
  @get:Rule val tmp = TemporaryFolder()
  private val saves get() = File(tmp.root, "saves")
  private val fw get() = File(tmp.root, "firmwares")
  private fun store() = SaveStore(saves)

  @Test fun nothingSavedYet() = assertTrue(store().candidates().isEmpty())

  @Test fun theNewestComesFirstAndTheOneBeforeItIsKept() {
    store().apply { write(byteArrayOf(1)); write(byteArrayOf(2)); write(byteArrayOf(3)) }
    assertEquals(listOf(3, 2), store().candidates().map { it[0].toInt() })
  }

  @Test fun anEmptyAnswerNeverReplacesASave() {
    store().apply { write(byteArrayOf(1)); write(ByteArray(0)) }
    assertArrayEquals(byteArrayOf(1), store().candidates().single())
  }

  @Test fun clearForgetsBoth() {
    val s = store()
    s.write(byteArrayOf(1)); s.write(byteArrayOf(2)); s.clear()
    assertTrue(s.candidates().isEmpty())
  }

  private fun old(id: String, source: String) = """
    { "id": "$id", "name": "FM-1 Carnatic", "version": "2.0.0",
      "author": "Local firmware", "source": "$source", "addedAt": 5 }"""

  @Test fun theSaveOfVersion1IsTakenOver() {
    val (a, b, mine) = listOf("0123456789abcdef", "fedcba9876543210", "aaaaaaaaaaaaaaaa")
    saves.mkdirs(); fw.mkdirs()
    File(fw, "index.json").writeText("[" + listOf(old(mine, "file"), old(a, "bundled"), old(b, "bundled")).joinToString(",") + "]")
    File(fw, "last_used").writeText(b)
    for ((i, id) in listOf(mine, a, b).withIndex()) File(saves, "$id.flash").writeBytes(byteArrayOf(i.toByte()))
    val s = store()
    s.adopt(fw)
    assertArrayEquals(byteArrayOf(2), s.candidates().single())
    assertTrue("the old file went", File(saves, "$b.flash").isFile)
    s.write(byteArrayOf(9))
    s.adopt(fw)
    assertArrayEquals("a newer save was overwritten", byteArrayOf(9), s.candidates().first())
  }

  @Test fun aBrokenOrMissingIndexIsNoCrash() {
    store().adopt(fw)
    fw.mkdirs(); File(fw, "index.json").writeText("{ not json \"source\": \"bundled\" }")
    val s = store()
    s.adopt(fw)
    assertTrue(s.candidates().isEmpty())
  }

  @Test fun aFileTooBigIsNotReadToItsEnd() {
    assertEquals(10, ByteArray(10).inputStream().readAtMost(10)!!.size)
    assertNull(ByteArray(11).inputStream().readAtMost(10))
  }
}
