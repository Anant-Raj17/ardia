package com.ardia.android.ui

import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import com.ardia.mobile.Tab
import com.ardia.mobile.TabOrigin
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DeckPullTest {
    private val tab = Tab(
        id = "t1", url = "https://example.com/", title = "Example", faviconUrl = null, themeColor = null, snapshotFile = null, isPrivate = false,
        pinnedKey = null, position = 0.0, createdMs = 0L, lastActiveMs = 0L, origin = TabOrigin.TYPED, archivedAtMs = null, spaceId = null,
        receivedKey = null, receivedFromDevice = null,
    )
    private val place = DeckPlace(tab, DeckRect(0f, 0f, 1000f, 2000f), DeckRect(150f, 300f, 700f, 1400f), 24f, 10f)
    private val transition = DeckTransitionController().apply { placeOfPulledPage = { place } }
    private val felt = mutableListOf<HapticFeedbackType>()
    private val haptics = object : HapticFeedback {
        override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {
            felt += hapticFeedbackType
        }
    }
    private val pictures = mutableListOf<() -> Unit>()
    private var opened = 0
    private val pull = DeckPull(transition, density = 2f, haptics, preparePicture = { pictures += it }, openDeck = { opened += 1 })

    private fun pictureIsReady() = pictures.removeAt(0)()

    @Test
    fun thePageFollowsTheFingerBothWays() {
        pull.begin()
        pull.by(100f)
        assertNull("nothing moves before the page has its picture", transition.active)
        pictureIsReady()
        assertEquals(DeckTransitionPhase.PullingDeck, transition.active?.phase)
        assertTrue(transition.keepDeckVisible && transition.isHandling("t1"))
        assertEquals("t1", transition.hiddenTabId)
        assertEquals(100f / 680f, transition.pullProgress, 0.001f)
        pull.by(5_000f)
        assertEquals(1f, transition.pullProgress, 0f)
        pull.by(-5_060f)
        assertEquals(40f / 680f, transition.pullProgress, 0.001f)
        pull.by(-90f)
        assertEquals(0f, transition.pullProgress, 0f)
    }

    @Test
    fun lettingGoOpensTheTabsPastTheSameDistanceAsBefore() {
        for ((travel, opens) in listOf(71f to false, 72f to false, 73f to true)) {
            opened = 0
            pull.begin()
            pictureIsReady()
            pull.by(travel)
            pull.end()
            assertEquals("$travel px", if (opens) 1 else 0, opened)
            assertEquals(if (opens) DeckTransitionPhase.PullingDeck else DeckTransitionPhase.ReturningToPage, transition.active?.phase)
            transition.cancel()
        }
    }

    @Test
    fun theTabsOpenFromWhereThePageWasLetGo() {
        pull.begin()
        pictureIsReady()
        pull.by(200f)
        pull.end()
        transition.prepareEnterDeck(place.tab, place.pageFrame, place.cardFrame, place.cardCornerDp, place.cardElevationDp)
        assertTrue(transition.isEnteringDeck)
        assertFalse(transition.isPulled)
    }

    @Test
    fun itVibratesWheneverLettingGoWouldDoSomethingElse() {
        pull.begin()
        pull.by(70f)
        assertEquals(emptyList<HapticFeedbackType>(), felt)
        pull.by(10f)
        pull.by(200f)
        assertEquals(listOf(HapticFeedbackType.GestureThresholdActivate), felt)
        pull.by(-240f)
        assertEquals(listOf(HapticFeedbackType.GestureThresholdActivate, HapticFeedbackType.SegmentFrequentTick), felt)
        pull.end()
        assertEquals(0, opened)
    }

    @Test
    fun aPictureThatComesTooLateMovesNothing() {
        pull.begin()
        pull.by(20f)
        pull.end()
        pictureIsReady()
        assertNull(transition.active)
        pull.begin()
        pull.cancel()
        pull.begin()
        pictureIsReady()
        assertNull("the picture of an earlier swipe", transition.active)
        pictureIsReady()
        assertEquals(DeckTransitionPhase.PullingDeck, transition.active?.phase)
    }

    @Test
    fun withReduceMotionNothingMovesAndTheTabsStillOpen() {
        transition.placeOfPulledPage = { null }
        pull.begin()
        pictureIsReady()
        pull.by(80f)
        assertNull(transition.active)
        assertEquals(listOf(HapticFeedbackType.GestureThresholdActivate), felt)
        pull.end()
        assertEquals(1, opened)
    }

    @Test
    fun anInterruptedSwipeGivesThePageBack() {
        pull.begin()
        pictureIsReady()
        pull.by(300f)
        pull.cancel()
        pull.end()
        assertEquals(0, opened)
        assertEquals(DeckTransitionPhase.ReturningToPage, transition.active?.phase)
        assertTrue(transition.keepDeckVisible)
        transition.finish(requireNotNull(transition.active).serial)
        assertFalse(transition.keepDeckVisible)
    }
}
