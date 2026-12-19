// Copyright (C) Jörg Schröder
//! Terminal mono mixdown stage of the microphone chain.
//!
//! Voice is mono by definition: no microphone produces meaningful
//! stereo speech content, yet the analog input jack presents two
//! channels where a mono capsule drives only one of them — the other
//! carries nothing but noise. As long as the virtual microphone stays
//! stereo, that imbalance travels the whole pipeline and remote
//! listeners hear the user in only one ear (a stereo stream whose
//! right channel is silence). This stage is the structural answer:
//! it is ALWAYS the last chain element, mixes the stereo sum down
//! with the textbook (L+R)/2 gains and presents `skald.mic.out` as a
//! one-channel source. Single-sided capsules, genuine stereo inputs
//! and future hardware all collapse onto one correct, ear-neutral
//! signal — and voice applications (Discord & co.) receive exactly
//! the channel count they internally use anyway.
//!
//! The stage owns the stable [`micfx::MIC_OUT_NODE`] name for every
//! chain configuration, so the effect stages upstream stay purely
//! stereo-internal and never care about the endpoint layout. Gains
//! are static 0.5/0.5: a sum at full gain could clip when both
//! channels carry loud correlated content; the virtual mic's
//! software volume is the intended place for level control.

use super::micfx;

/// Build the module `args` string (SPA-JSON) for the terminal mono
/// mixdown. `upstream` is the node name the capture stream attaches
/// to: the last effect stage's `*.out` source, or the real hardware
/// microphone when no effect stage is active.
///
/// The graph is a single builtin mixer with explicit wiring because
/// the channel layout is asymmetric — capture is stereo (FL/FR),
/// playback is mono — and asymmetric graphs cannot rely on the
/// engine's per-channel auto-duplication. Per-direction channel
/// counts live inside `capture.props`/`playback.props`; the top
/// level deliberately carries no `audio.channels` so neither side
/// inherits the other's width.
pub fn mono_module_args(upstream: &str) -> String {
    format!(
        "{{ node.description = \"Skald Mic: Mono Mixdown\" \
            filter.graph = {{ \
                nodes = [ {{ type = builtin name = fx label = mixer \
                    control = {{ \"Gain 1\" = 0.5 \"Gain 2\" = 0.5 }} }} ] ] \
                inputs = [ \"fx:In 1\" \"fx:In 2\" ] \
                outputs = [ \"fx:Out\" ] \
            }} \
            capture.props = {{ \
                node.name = \"{prefix}mono.in\" \
                node.passive = true \
                target.object = \"{upstream}\" \
                audio.channels = 2 \
                audio.position = [ FL FR ] \
            }} \
            playback.props = {{ \
                node.name = \"{mic_out}\" \
                node.description = \"Skald Mikrofon\" \
                media.class = Audio/Source \
                audio.channels = 1 \
                audio.position = [ MONO ] \
            }} \
        }}",
        prefix = micfx::MICFX_NODE_PREFIX,
        upstream = upstream,
        mic_out = micfx::MIC_OUT_NODE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_side_is_mono() {
        let args = mono_module_args("upstream");
        // Exactly one channel on the virtual microphone, positioned as
        // MONO — the whole point of the stage.
        assert!(args.contains("audio.channels = 1"));
        assert!(args.contains("audio.position = [ MONO ]"));
    }

    #[test]
    fn capture_side_stays_stereo() {
        let args = mono_module_args("upstream");
        // The upstream effect chain is stereo end to end; the capture
        // stream must ask for both channels so nothing is dropped
        // before the sum.
        assert!(args.contains("audio.channels = 2"));
        assert!(args.contains("audio.position = [ FL FR ]"));
    }

    #[test]
    fn mixdown_is_textbook_half_gains() {
        let args = mono_module_args("upstream");
        // (L+R)/2 — clip-safe for genuine stereo content, level control
        // belongs to the virtual mic's software volume.
        assert!(args.contains("\"Gain 1\" = 0.5"));
        assert!(args.contains("\"Gain 2\" = 0.5"));
        // Both capture channels wired into the mixer, one output out.
        assert!(args.contains("inputs = [ \"fx:In 1\" \"fx:In 2\" ]"));
        assert!(args.contains("outputs = [ \"fx:Out\" ]"));
    }

    #[test]
    fn owns_the_stable_virtual_mic_name() {
        let args = mono_module_args("upstream");
        assert!(args.contains("node.name = \"skald.mic.out\""));
        assert!(args.contains("media.class = Audio/Source"));
        // The capture node hides under the internal prefix so the UI
        // never lists the plumbing as a selectable input.
        assert!(args.contains("node.name = \"skald.micfx.mono.in\""));
    }

    #[test]
    fn attaches_to_the_given_upstream() {
        let args = mono_module_args("skald.micfx.echo.out");
        assert!(args.contains("target.object = \"skald.micfx.echo.out\""));
    }
}
