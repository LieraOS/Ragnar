// Copyright (C) Jörg Schröder
//! Notification-card animation clock — the pure timing decision,
//! extracted so the hover-pause matrix is unit-testable without a
//! display. The card animation runs on the frame clock: slide in,
//! hold, slide out. Hovering pauses the hold phase only — the
//! slides always complete, because a card frozen half-on or
//! half-off screen is worse than one that simply lingers.

/// One animation frame in milliseconds — the tick callback advances
/// in these steps.
pub const FRAME_MS: u64 = 16;
/// Slide-in and slide-out duration each.
pub const SLIDE_MS: u64 = 350;

/// Advance the animation clock by one frame — except while the card
/// sits in its hold phase under the pointer. `ms` is elapsed time
/// since map; the hold phase starts after slide-in and lasts
/// `hold` ms. Everything outside the hold phase always advances:
/// a hovered card still slides in fully, and once the user leaves,
/// the clock simply continues where it paused — the configured
/// duration therefore measures *unhovered* time, exactly what a
/// reader expects.
pub fn next_ms(ms: u64, hold: u64, hovered: bool) -> u64 {
    let in_hold = ms >= SLIDE_MS && ms < SLIDE_MS + hold;
    if in_hold && hovered {
        ms
    } else {
        ms + FRAME_MS
    }
}

/// Total lifetime of the card in milliseconds — both slides plus
/// the (unhovered) hold.
pub fn total_ms(hold: u64) -> u64 {
    SLIDE_MS * 2 + hold
}

/// Right-edge margin for the animation state — negative off-screen
/// at the ends, 8 px docked during the hold.
pub fn margin_right(ms: u64, hold: u64, width: i32) -> i32 {
    let off = if ms < SLIDE_MS {
        // ease in
        -width as f64 + (width as f64 + 8.0) * (ms as f64 / SLIDE_MS as f64)
    } else if ms < SLIDE_MS + hold {
        8.0
    } else {
        // ease out
        let t = (ms - SLIDE_MS - hold) as f64 / SLIDE_MS as f64;
        8.0 - (width as f64 + 8.0) * t.min(1.0)
    };
    off.round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOLD: u64 = 18_000;

    /// The core feature: inside the hold phase a hovered card's
    /// clock does not advance — the remaining display time is
    /// preserved, not consumed.
    #[test]
    fn hover_freezes_the_hold_phase() {
        let mid_hold = SLIDE_MS + 5000;
        assert_eq!(next_ms(mid_hold, HOLD, true), mid_hold);
    }

    /// Without hover the clock always advances — mid-hold included.
    #[test]
    fn unhovered_clock_always_advances() {
        assert_eq!(
            next_ms(SLIDE_MS + 5000, HOLD, false),
            SLIDE_MS + 5000 + FRAME_MS
        );
    }

    /// Hovering must not freeze the slides: a card sliding in or
    /// out keeps moving even under the pointer — half-visible
    /// frozen cards are the failure mode this guards.
    #[test]
    fn slides_never_pause() {
        let during_in = 100;
        assert_eq!(next_ms(during_in, HOLD, true), during_in + FRAME_MS);
        let during_out = SLIDE_MS + HOLD + 100;
        assert_eq!(next_ms(during_out, HOLD, true), during_out + FRAME_MS);
    }

    /// The boundary: the first hold frame is exactly SLIDE_MS — a
    /// hovered card arriving there stops dead until unhovered.
    #[test]
    fn freeze_starts_exactly_at_hold_entry() {
        assert_eq!(next_ms(SLIDE_MS, HOLD, true), SLIDE_MS);
        assert_eq!(next_ms(SLIDE_MS - FRAME_MS, HOLD, true), SLIDE_MS);
    }

    /// Margin geometry: fully docked during the hold, off-screen
    /// at birth, back off-screen at the end.
    #[test]
    fn margin_positions() {
        assert_eq!(margin_right(0, HOLD, 300), -300);
        assert_eq!(margin_right(SLIDE_MS + 1, HOLD, 300), 8);
        assert_eq!(margin_right(total_ms(HOLD), HOLD, 300), -300);
    }
}
