package com.criapix.fm1droid.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ChoicesTest {
  @Test fun readsTheChosenOneAndTheNames() {
    assertEquals(Choices(1, listOf("ABHERI", "MOHANAM")), Choices.parse("1\nABHERI\nMOHANAM"))
  }

  @Test fun noListIsNoSheet() { assertNull(Choices.parse("")); assertNull(Choices.parse("0")) }

  @Test fun aSearchKeepsEachChoicesOwnNumber() {
    val c = Choices(0, listOf("ABHERI", "KALYANI", "MOHANAKALYANI"))
    assertEquals(listOf(1, 2), c.matching(" kaly ").map { it.index })
    assertEquals(3, c.matching("").size)
    assertEquals("favourites first, the rest in order", listOf(2, 0, 1), c.matching("", setOf("MOHANAKALYANI")).map { it.index })
  }
}
