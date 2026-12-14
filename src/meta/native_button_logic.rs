//! Pure logic for CLEO's native on-screen buttons (2.2.21.7).
//!
//! This module has no dependencies (not even on other CLEO modules) so that it is compiled and
//! unit-tested on the host by `tools/port-tests`. Everything that talks to UIKit or to scripts lives
//! in `native_button.rs`; that file only feeds touch phases and clock readings into the types here.
//!
//! Times are in seconds from one monotonic clock. On the device that is the UITouch timestamp base
//! (`NSProcessInfo.systemUptime`), used both for touch events and for the periodic `tick`.

use std::collections::VecDeque;

/// A release within this time (and without a drag) is a tap.
pub const TAP_MAX_SECONDS: f64 = 0.35;

/// Holding still for this long produces one hold event, fired while the finger is still down.
pub const HOLD_SECONDS: f64 = 2.0;

/// Moving further than this (in points) from the touch-down position turns the touch into a
/// drag. A drag never produces a tap or hold.
pub const DRAG_THRESHOLD_POINTS: f64 = 12.0;

/// Number of button slots. Turbo is slot 0. Slots 1.. are reserved for later use and are refused
/// by the script commands in 2.2.21.7.
pub const SLOT_COUNT: usize = 8;

/// The only slot that scripts may use in 2.2.21.7.
pub const TURBO_SLOT: usize = 0;

/// At most this many unread events are kept per slot; older ones are dropped first.
pub const EVENT_QUEUE_LIMIT: usize = 16;

/// A slot is hidden when no script has requested it for this long. Scripts request every frame
/// (about 0.033 s at 30 fps), so this only triggers when the script stops running: it ended, the
/// game is paused, or the CLEO menu is open.
pub const REQUEST_TIMEOUT_SECONDS: f64 = 0.25;

/// Event codes returned to scripts by `0E01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonEvent {
    /// Quick tap on the main button.
    Tap = 1,
    /// The main button was held still for `HOLD_SECONDS`.
    Hold = 2,
    /// Tap on the slot's close (✕) button.
    Close = 3,
}

impl ButtonEvent {
    pub fn code(self) -> i32 {
        self as i32
    }
}

/// What a touch-move did to the button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MoveResult {
    /// Nothing visible changes.
    None,
    /// The button is being dragged: move its centre by this offset from where it was at touch-down.
    Drag { dx: f64, dy: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    /// Finger down, not moved past the threshold, hold not yet fired.
    Pressed {
        start: f64,
        x: f64,
        y: f64,
    },
    /// The hold event has fired; the rest of this touch produces nothing.
    HoldFired,
    /// The touch became a drag; it produces no tap or hold.
    Dragging {
        x: f64,
        y: f64,
    },
}

/// Turns the phases of one touch into tap, hold and drag results.
///
/// The main button and the close button each have one tracker. UIKit delivers every phase of a
/// touch that began on a view to that view, so the tracker never sees fingers that began elsewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GestureTracker {
    phase: Phase,
    /// When false (close button), drags are ignored and only taps count.
    draggable: bool,
}

impl GestureTracker {
    pub fn new(draggable: bool) -> GestureTracker {
        GestureTracker {
            phase: Phase::Idle,
            draggable,
        }
    }

    pub fn is_down(&self) -> bool {
        !matches!(self.phase, Phase::Idle)
    }

    pub fn is_dragging(&self) -> bool {
        matches!(self.phase, Phase::Dragging { .. })
    }

    /// A finger touched the button. A second finger while one is down is ignored by the view (it
    /// is not multi-touch), so this always starts a fresh gesture.
    pub fn down(&mut self, time: f64, x: f64, y: f64) {
        self.phase = Phase::Pressed { start: time, x, y };
    }

    /// The finger moved.
    pub fn moved(&mut self, time: f64, x: f64, y: f64) -> MoveResult {
        // A hold that became due before this move must win over a drag that starts now.
        if let Phase::Pressed { start, .. } = self.phase {
            if time - start >= HOLD_SECONDS {
                return MoveResult::None;
            }
        }

        match self.phase {
            Phase::Pressed { x: x0, y: y0, .. } => {
                let (dx, dy) = (x - x0, y - y0);

                if dx * dx + dy * dy > DRAG_THRESHOLD_POINTS * DRAG_THRESHOLD_POINTS {
                    if self.draggable {
                        self.phase = Phase::Dragging { x: x0, y: y0 };
                        MoveResult::Drag { dx, dy }
                    } else {
                        // The close button: sliding off cancels the tap, nothing else.
                        self.phase = Phase::HoldFired;
                        MoveResult::None
                    }
                } else {
                    MoveResult::None
                }
            }

            Phase::Dragging { x: x0, y: y0 } => MoveResult::Drag {
                dx: x - x0,
                dy: y - y0,
            },

            Phase::Idle | Phase::HoldFired => MoveResult::None,
        }
    }

    /// Periodic check while the finger may be down. Returns `Hold` exactly once per touch, at the
    /// first tick at or after `HOLD_SECONDS`, if the touch has not become a drag. The close button
    /// never produces a hold.
    pub fn tick(&mut self, time: f64) -> Option<ButtonEvent> {
        if let Phase::Pressed { start, .. } = self.phase {
            if self.draggable && time - start >= HOLD_SECONDS {
                self.phase = Phase::HoldFired;
                return Some(ButtonEvent::Hold);
            }
        }

        None
    }

    /// The finger lifted. Returns `Tap` for a short press without a drag or hold. Also returns
    /// `Hold` if the hold time passed but no tick fired before the release (so a hold is never lost
    /// and never turned into a tap). `was_drag` is true when a drag just finished, so the caller can
    /// save the new position.
    pub fn up(&mut self, time: f64) -> (Option<ButtonEvent>, bool) {
        let phase = self.phase;
        self.phase = Phase::Idle;

        match phase {
            Phase::Pressed { start, .. } => {
                let held = time - start;

                if self.draggable && held >= HOLD_SECONDS {
                    (Some(ButtonEvent::Hold), false)
                } else if held <= TAP_MAX_SECONDS {
                    (Some(ButtonEvent::Tap), false)
                } else {
                    (None, false)
                }
            }

            Phase::Dragging { .. } => (None, true),
            Phase::HoldFired | Phase::Idle => (None, false),
        }
    }

    /// The system cancelled the touch (for example an incoming call). Nothing is reported; a drag
    /// in progress is reported as finished so its position can still be kept.
    pub fn cancel(&mut self) -> bool {
        let was_drag = self.is_dragging();
        self.phase = Phase::Idle;
        was_drag
    }
}

/// Bounded queue of events waiting to be read by a script.
#[derive(Debug, Default, Clone)]
pub struct EventQueue {
    events: VecDeque<ButtonEvent>,
}

impl EventQueue {
    pub fn push(&mut self, event: ButtonEvent) {
        if self.events.len() >= EVENT_QUEUE_LIMIT {
            self.events.pop_front();
        }

        self.events.push_back(event);
    }

    /// Returns the oldest event code, or 0 when there is none.
    pub fn pop_code(&mut self) -> i32 {
        self.events.pop_front().map(ButtonEvent::code).unwrap_or(0)
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

/// True when a slot that was last requested at `last_request` should now be hidden.
pub fn request_expired(now: f64, last_request: Option<f64>) -> bool {
    match last_request {
        Some(time) => now - time > REQUEST_TIMEOUT_SECONDS || now < time,
        None => true,
    }
}

/// Button centre as a fraction of the screen (0..1 on each axis), so that the stored position is
/// independent of the screen's point/pixel size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

/// Top centre, a little below the top edge.
pub const DEFAULT_POSITION: Position = Position { x: 0.5, y: 0.12 };

/// Size of the main button and close button in points.
pub const BUTTON_WIDTH: f64 = 128.0;
pub const BUTTON_HEIGHT: f64 = 46.0;
pub const CLOSE_SIZE: f64 = 34.0;
pub const CLOSE_GAP: f64 = 6.0;

/// Width of the whole group (main button, gap, close button).
pub fn group_width() -> f64 {
    BUTTON_WIDTH + CLOSE_GAP + CLOSE_SIZE
}

/// Keeps the whole group (main and close button) fully on screen. `screen_w`/`screen_h` are in
/// points. Returns a position whose group lies inside the screen with `margin` points to spare.
pub fn clamp_position(pos: Position, screen_w: f64, screen_h: f64) -> Position {
    let margin = 4.0;

    if !(screen_w > 0.0 && screen_h > 0.0) {
        return DEFAULT_POSITION;
    }

    let fix = |v: f64| if v.is_finite() { v } else { 0.5 };

    // The group's reference point is the main button's centre. The close button sits to its right.
    let min_x = margin + BUTTON_WIDTH / 2.0;
    let max_x = screen_w - margin - (BUTTON_WIDTH / 2.0 + CLOSE_GAP + CLOSE_SIZE);
    let min_y = margin + BUTTON_HEIGHT / 2.0;
    let max_y = screen_h - margin - BUTTON_HEIGHT / 2.0;

    if max_x < min_x || max_y < min_y {
        return DEFAULT_POSITION;
    }

    let x = (fix(pos.x) * screen_w).clamp(min_x, max_x);
    let y = (fix(pos.y) * screen_h).clamp(min_y, max_y);

    Position {
        x: x / screen_w,
        y: y / screen_h,
    }
}

/// Frames (x, y, width, height in points) of the main button and the close button for a position.
pub fn frames(pos: Position, screen_w: f64, screen_h: f64) -> ([f64; 4], [f64; 4]) {
    let pos = clamp_position(pos, screen_w, screen_h);
    let cx = pos.x * screen_w;
    let cy = pos.y * screen_h;

    let main = [
        (cx - BUTTON_WIDTH / 2.0).round(),
        (cy - BUTTON_HEIGHT / 2.0).round(),
        BUTTON_WIDTH,
        BUTTON_HEIGHT,
    ];

    let close = [
        (cx + BUTTON_WIDTH / 2.0 + CLOSE_GAP).round(),
        (cy - CLOSE_SIZE / 2.0).round(),
        CLOSE_SIZE,
        CLOSE_SIZE,
    ];

    (main, close)
}

/// Applies a drag offset (points) to the position the button had when the drag began.
pub fn dragged_position(
    start: Position,
    dx: f64,
    dy: f64,
    screen_w: f64,
    screen_h: f64,
) -> Position {
    if !(screen_w > 0.0 && screen_h > 0.0) {
        return start;
    }

    clamp_position(
        Position {
            x: start.x + dx / screen_w,
            y: start.y + dy / screen_h,
        },
        screen_w,
        screen_h,
    )
}

/// Label text for the main button. `level` is shown as given (scripts pass 1..10); anything out of
/// that range is clamped so the label never shows nonsense.
pub fn label_text(level: i32, active: bool) -> String {
    let level = level.clamp(1, 10);

    if active {
        format!("TURBO {level}X")
    } else {
        format!("TURBO {level}X IDLE")
    }
}

/// Text of the settings file (`cleo_native_buttons.txt` in Documents). One line per slot that has
/// a stored position: `slot <n> <x> <y>`.
pub fn serialise_positions(positions: &[Option<Position>; SLOT_COUNT]) -> String {
    let mut text =
        String::from("# CLEO native button positions (fractions of the screen). Safe to delete.\n");

    for (slot, pos) in positions.iter().enumerate() {
        if let Some(pos) = pos {
            text.push_str(&format!("slot {} {:.5} {:.5}\n", slot, pos.x, pos.y));
        }
    }

    text
}

/// Parses the settings file. Lines that are malformed, out of range or for unknown slots are
/// ignored, so a damaged file can only lose positions, never break anything.
pub fn parse_positions(text: &str) -> [Option<Position>; SLOT_COUNT] {
    let mut positions = [None; SLOT_COUNT];

    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();

        if parts.len() != 4 || parts[0] != "slot" {
            continue;
        }

        let slot = match parts[1].parse::<usize>() {
            Ok(slot) if slot < SLOT_COUNT => slot,
            _ => continue,
        };

        let (x, y) = match (parts[2].parse::<f64>(), parts[3].parse::<f64>()) {
            (Ok(x), Ok(y)) => (x, y),
            _ => continue,
        };

        if x.is_finite() && y.is_finite() && (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) {
            positions[slot] = Some(Position { x, y });
        }
    }

    positions
}

/// Validates a slot number coming from a script. Only Turbo's slot is accepted in 2.2.21.7.
pub fn script_slot(value: i32) -> Option<usize> {
    if value == TURBO_SLOT as i32 {
        Some(TURBO_SLOT)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main_tracker() -> GestureTracker {
        GestureTracker::new(true)
    }

    #[test]
    fn quick_tap_is_a_tap() {
        let mut t = main_tracker();
        t.down(10.0, 50.0, 20.0);
        assert_eq!(t.moved(10.1, 53.0, 21.0), MoveResult::None);
        assert_eq!(t.tick(10.2), None);
        assert_eq!(t.up(10.25), (Some(ButtonEvent::Tap), false));
        assert!(!t.is_down());
    }

    #[test]
    fn slow_release_between_tap_and_hold_is_nothing() {
        let mut t = main_tracker();
        t.down(0.0, 0.0, 0.0);
        assert_eq!(t.tick(1.0), None);
        assert_eq!(t.up(1.2), (None, false));
    }

    #[test]
    fn hold_fires_once_at_two_seconds_and_release_is_not_a_tap() {
        let mut t = main_tracker();
        t.down(5.0, 0.0, 0.0);
        assert_eq!(t.tick(6.95), None);
        assert_eq!(t.tick(7.0), Some(ButtonEvent::Hold));
        assert_eq!(t.tick(7.5), None);
        assert_eq!(t.tick(9.0), None);
        assert_eq!(t.up(9.1), (None, false));
    }

    #[test]
    fn hold_is_not_lost_when_no_tick_ran_before_release() {
        let mut t = main_tracker();
        t.down(0.0, 0.0, 0.0);
        assert_eq!(t.up(2.3), (Some(ButtonEvent::Hold), false));
    }

    #[test]
    fn drag_never_gives_tap_or_hold() {
        let mut t = main_tracker();
        t.down(0.0, 100.0, 100.0);
        assert_eq!(t.moved(0.05, 105.0, 100.0), MoveResult::None);
        assert_eq!(
            t.moved(0.1, 120.0, 100.0),
            MoveResult::Drag { dx: 20.0, dy: 0.0 }
        );
        assert_eq!(
            t.moved(0.2, 90.0, 140.0),
            MoveResult::Drag {
                dx: -10.0,
                dy: 40.0
            }
        );
        assert_eq!(t.tick(3.0), None);
        assert_eq!(t.up(3.1), (None, true));
    }

    #[test]
    fn quick_drag_released_fast_is_not_a_tap() {
        let mut t = main_tracker();
        t.down(0.0, 0.0, 0.0);
        assert!(matches!(t.moved(0.05, 30.0, 0.0), MoveResult::Drag { .. }));
        assert_eq!(t.up(0.1), (None, true));
    }

    #[test]
    fn moving_after_hold_does_not_drag() {
        let mut t = main_tracker();
        t.down(0.0, 0.0, 0.0);
        assert_eq!(t.tick(2.0), Some(ButtonEvent::Hold));
        assert_eq!(t.moved(2.1, 200.0, 0.0), MoveResult::None);
        assert_eq!(t.up(2.2), (None, false));
    }

    #[test]
    fn hold_due_before_a_late_move_is_not_turned_into_a_drag() {
        let mut t = main_tracker();
        t.down(0.0, 0.0, 0.0);
        assert_eq!(t.moved(2.05, 100.0, 0.0), MoveResult::None);
        assert_eq!(t.tick(2.06), Some(ButtonEvent::Hold));
        assert_eq!(t.up(2.1), (None, false));
    }

    #[test]
    fn small_wobble_below_threshold_is_still_a_tap() {
        let mut t = main_tracker();
        t.down(0.0, 0.0, 0.0);
        assert_eq!(t.moved(0.1, 8.0, 8.0), MoveResult::None); // 11.3 points
        assert_eq!(t.up(0.2), (Some(ButtonEvent::Tap), false));
    }

    #[test]
    fn cancel_reports_nothing() {
        let mut t = main_tracker();
        t.down(0.0, 0.0, 0.0);
        assert!(!t.cancel());
        assert_eq!(t.up(0.1), (None, false));

        t.down(1.0, 0.0, 0.0);
        let _ = t.moved(1.1, 50.0, 0.0);
        assert!(t.cancel());
    }

    #[test]
    fn close_button_only_taps() {
        let mut c = GestureTracker::new(false);
        c.down(0.0, 0.0, 0.0);
        assert_eq!(c.tick(5.0), None);
        assert_eq!(c.up(5.1), (None, false));

        c.down(10.0, 0.0, 0.0);
        assert_eq!(c.up(10.2), (Some(ButtonEvent::Tap), false));

        c.down(20.0, 0.0, 0.0);
        assert_eq!(c.moved(20.1, 40.0, 0.0), MoveResult::None);
        assert_eq!(c.up(20.15), (None, false));
    }

    #[test]
    fn event_queue_is_bounded_and_fifo() {
        let mut q = EventQueue::default();
        assert_eq!(q.pop_code(), 0);
        q.push(ButtonEvent::Tap);
        q.push(ButtonEvent::Hold);
        assert_eq!(q.pop_code(), 1);
        assert_eq!(q.pop_code(), 2);
        assert_eq!(q.pop_code(), 0);

        for _ in 0..(EVENT_QUEUE_LIMIT + 5) {
            q.push(ButtonEvent::Tap);
        }
        q.push(ButtonEvent::Close);
        assert_eq!(q.len(), EVENT_QUEUE_LIMIT);
        let mut last = 0;
        while !q.is_empty() {
            last = q.pop_code();
        }
        assert_eq!(last, 3);
    }

    #[test]
    fn request_timeout() {
        assert!(request_expired(1.0, None));
        assert!(!request_expired(1.0, Some(0.9)));
        assert!(!request_expired(1.0, Some(0.75)));
        assert!(request_expired(1.0, Some(0.74)));
        assert!(request_expired(1.0, Some(2.0))); // clock went backwards: hide
    }

    #[test]
    fn positions_stay_on_screen() {
        let (w, h) = (1024.0, 768.0);
        let (main, close) = frames(DEFAULT_POSITION, w, h);
        assert_eq!(main[2], BUTTON_WIDTH);
        assert!((main[0] + main[2] / 2.0 - w / 2.0).abs() <= 1.0);
        assert!(close[0] >= main[0] + main[2]);

        for &(x, y) in &[
            (-1.0, -1.0),
            (2.0, 2.0),
            (0.0, 1.0),
            (1.0, 0.0),
            (f64::NAN, f64::INFINITY),
        ] {
            let (m, c) = frames(Position { x, y }, w, h);
            assert!(m[0] >= 0.0 && m[1] >= 0.0, "{x} {y}");
            assert!(
                c[0] + c[2] <= w && m[1] + m[3] <= h && c[1] + c[3] <= h,
                "{x} {y}"
            );
        }

        assert_eq!(
            clamp_position(Position { x: 0.3, y: 0.3 }, 0.0, 768.0),
            DEFAULT_POSITION
        );
    }

    #[test]
    fn drag_moves_and_clamps() {
        let (w, h) = (1000.0, 500.0);
        let p = dragged_position(Position { x: 0.5, y: 0.5 }, 100.0, -50.0, w, h);
        assert!((p.x - 0.6).abs() < 1e-9 && (p.y - 0.4).abs() < 1e-9);
        let far = dragged_position(Position { x: 0.5, y: 0.5 }, 5000.0, 5000.0, w, h);
        let (m, c) = frames(far, w, h);
        assert!(c[0] + c[2] <= w && m[1] + m[3] <= h);
    }

    #[test]
    fn settings_round_trip_and_reject_garbage() {
        let mut positions = [None; SLOT_COUNT];
        positions[0] = Some(Position { x: 0.25, y: 0.75 });
        let text = serialise_positions(&positions);
        assert_eq!(
            parse_positions(&text)[0],
            Some(Position { x: 0.25, y: 0.75 })
        );
        assert_eq!(parse_positions(&text)[1], None);

        let bad =
            "slot 0 nan 0.5\nslot 0 1.5 0.5\nslot 99 0.5 0.5\nslot 0 0.5\nhello\nslot x 0.1 0.1\n";
        assert_eq!(parse_positions(bad), [None; SLOT_COUNT]);

        let later_wins = "slot 0 0.1 0.1\nslot 0 0.2 0.3\n";
        assert_eq!(
            parse_positions(later_wins)[0],
            Some(Position { x: 0.2, y: 0.3 })
        );
    }

    #[test]
    fn labels() {
        assert_eq!(label_text(1, true), "TURBO 1X");
        assert_eq!(label_text(4, true), "TURBO 4X");
        assert_eq!(label_text(10, true), "TURBO 10X");
        assert_eq!(label_text(15, true), "TURBO 10X");
        assert_eq!(label_text(0, true), "TURBO 1X");
        assert_eq!(label_text(4, false), "TURBO 4X IDLE");
    }

    #[test]
    fn only_turbo_slot_is_accepted() {
        assert_eq!(script_slot(0), Some(0));
        assert_eq!(script_slot(1), None);
        assert_eq!(script_slot(-1), None);
        assert_eq!(script_slot(7), None);
    }
}
