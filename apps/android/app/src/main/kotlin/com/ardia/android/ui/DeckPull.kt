package com.ardia.android.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import com.ardia.android.browse.Browser

internal object DeckPullPhysics {
    const val OPENS_AT_DP = 36f
    private const val TRAVEL_SHARE = 0.34f

    fun opens(travelDp: Float): Boolean = travelDp > OPENS_AT_DP

    fun progress(travelPx: Float, heightPx: Float): Float =
        if (heightPx > 0f && travelPx.isFinite()) (travelPx / (heightPx * TRAVEL_SHARE)).coerceIn(0f, 1f) else 0f
}

@Stable
internal class DeckPull(
    private val transition: DeckTransitionController,
    private val density: Float,
    private val haptics: HapticFeedback,
    private val preparePicture: (() -> Unit) -> Unit,
    private val openDeck: () -> Unit,
) {
    private var gesture = 0
    private var pulling = false
    private var travel = 0f
    private var armed = false

    fun begin() {
        cancel()
        val mine = ++gesture
        pulling = true
        travel = 0f
        armed = false
        transition.pullTo(0f)
        preparePicture { if (pulling && gesture == mine) transition.beginPull() }
    }

    fun by(up: Float) {
        if (!pulling) return
        travel += up
        transition.pullTo(travel)
        val opens = DeckPullPhysics.opens(travel / density)
        if (opens == armed) return
        armed = opens
        haptics.performHapticFeedback(if (opens) HapticFeedbackType.GestureThresholdActivate else HapticFeedbackType.SegmentFrequentTick)
    }

    fun end() {
        if (!pulling) return
        pulling = false
        if (armed) openDeck() else transition.endPull()
    }

    fun cancel() {
        if (!pulling) return
        pulling = false
        transition.endPull()
    }
}

@Composable
internal fun rememberDeckPull(browser: Browser, transition: DeckTransitionController): DeckPull {
    val density = LocalDensity.current.density
    val haptics = LocalHapticFeedback.current
    return remember(browser, transition, density, haptics) {
        DeckPull(transition, density, haptics, browser::pictureShownPage, browser::showDeck)
    }
}
