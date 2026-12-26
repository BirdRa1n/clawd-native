# Growing Tantrums Implementation Plan

**Goal:** Clawd Alive's tantrums grow from a warning to an explosion and a sulk.

**Architecture:** `core::Temper` decides which outburst is due (pure). `app/tantrum/moves.rs` says what each shows and where the pet is at any moment (pure). `app/tantrum.rs` plays it.

**Spec:** [growing-tantrums-design](../specs/2026-12-26-growing-tantrums-design.md)

## Review focus

- Teased during the warning: it still counts, and the tantrum takes the warning's place.
- An agent asks during any part: it ends at once, and the mouse is free.
- Dragged during the warning or the sulk: the effect follows, and the pet is not put back.
- Reduce Motion: no movement and no mouse taken.
- At the edge of the display: it never leaves the work area.

## Tasks

- [x] **1. Which outburst** (`crates/core/src/temper.rs`, `tests/temper.rs`): `Temper::annoy(..) -> Option<Outburst>`, with `Outburst::{Warning, Stomp, Steal, Explode}`; one warning per build-up at half the limit; starts over after `Explode` or 120 s.
- [x] **2. Effects** (`assets/effects`): `steam.svg`, `dust.svg`, `bang.svg`, `cloud.svg`; the build fails if the converter loses anything.
- [x] **3. Moves** (`app/tantrum/moves.rs`): `Part::{lasts, looks, offset}`; tests for room, both ends, and at most 4 s with the mouse.
- [x] **4. Playing them** (`app/tantrum.rs`, `app.rs`): faces, effects that follow, sulk after the explosion, clicks ignored in the sulk.
- [x] **5. Words and guide** (`crates/ui/src/lib.rs`, `docs/guide/pets-and-themes.md`, `CONTINUE-HERE.md`).
