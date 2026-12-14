//! CLEO native on-screen buttons (2.2.21.7; labelled slots 1..=7 added in 2.2.21.8).
//!
//! A slot is a real iOS view (`CLEONativeButtonView`, a UIView subclass declared here) added to the
//! key window above GTA's view. Slot 0 (Turbo) also has a small close (✕) view and is unchanged from
//! 2.2.21.7. Slots 1..=7 are labelled buttons: the script sets their text (an FXT key) and colour
//! with 0E03, they have no close view, and they are placed so they never overlap another button.
//!
//! Touch isolation: GTA receives touches only through `touchesBegan/Moved/Ended/Cancelled` on its own
//! view (callers of the touch handler 0x100038ba4 at 0x10003308c/0x10003325c/0x100033428/
//! 0x1000335f4), and the executable uses no `allTouches`, gesture recognisers or `sendEvent:`.
//! UIKit delivers every phase of a touch to the view that was hit when it began. A finger that
//! begins on one of our views therefore never reaches GTA's view, GTA's touch handler or CLEO's
//! touch hook/zones. Our touch methods do not call `super`, so the touch is not forwarded along the
//! responder chain either. Fingers on the rest of the screen keep going to GTA's view as before
//! (our views are not exclusive-touch). This is source/binary analysis; it must be confirmed on the
//! device.
//!
//! Threads: scripts call `request`, `take_event`, `set_level` and `script_ended` from the game thread.
//! They only change state behind a mutex and queue work on the main queue with `exec_async`
//! (never `exec_sync`, so no deadlock is possible). Every UIKit call happens on the main queue, in
//! `watchdog_tick` and in the touch methods (which UIKit calls on the main thread).
//!
//! Visibility: a slot is shown only while its script requests it every frame. The watchdog (every
//! 50 ms on the main queue while any slot is requested or shown) hides a slot when requests stop for
//! `REQUEST_TIMEOUT_SECONDS`, when the CLEO menu is open, or when the game is user-paused. A script
//! that ends with 004E has its slots released at once.

use super::gui::{colours, CGPoint, CGRect};
use super::native_button_logic::{
    self as logic, ButtonEvent, GestureTracker, MoveResult, Position, SlotKind,
};
use objc::{
    declare::ClassDecl,
    runtime::{Class, Object, Sel, NO, YES},
    *,
};
use once_cell::sync::OnceCell;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

const CLASS_NAME: &str = "CLEONativeButtonView";
const PART_MAIN: i32 = 0;
const PART_CLOSE: i32 = 1;
const SETTINGS_FILE: &str = "cleo_native_buttons.txt";
const WATCHDOG_INTERVAL: Duration = Duration::from_millis(50);

/// Colours: solid (alpha 1.0), so the button is never see-through.
const ACTIVE_RGB: (u8, u8, u8) = colours::ORANGE;
const IDLE_RGB: (u8, u8, u8) = (70, 70, 70);
const CLOSE_RGB: (u8, u8, u8) = colours::RED;

static MENU_OPEN: AtomicBool = AtomicBool::new(false);

struct Slot {
    /// Last time (seconds on `now()`) a script requested this slot.
    last_request: Option<f64>,
    /// Identity of the script that requested it last (address of its `CleoScript`).
    owner: usize,
    level: i32,
    active: bool,
    /// Labelled slots only: text and colour (while active) set by 0E03.
    label_text: String,
    rgb: (u8, u8, u8),
    events: logic::EventQueue,

    // Main-thread state.
    shown: bool,
    main_tracker: GestureTracker,
    close_tracker: GestureTracker,
    drag_start: Position,
    position: Position,
    /// True once the position came from the settings file or a drag; otherwise a labelled slot
    /// starts at its default place in the left column.
    position_known: bool,
    /// UIKit objects, stored as addresses because raw pointers are not `Send`. Only used on the
    /// main thread. 0 = not created yet.
    main_view: usize,
    close_view: usize,
    label: usize,
}

impl Slot {
    fn new() -> Slot {
        Slot {
            last_request: None,
            owner: 0,
            level: 1,
            active: false,
            label_text: String::new(),
            rgb: ACTIVE_RGB,
            events: logic::EventQueue::default(),
            shown: false,
            main_tracker: GestureTracker::new(true),
            close_tracker: GestureTracker::new(false),
            drag_start: logic::DEFAULT_POSITION,
            position: logic::DEFAULT_POSITION,
            position_known: false,
            main_view: 0,
            close_view: 0,
            label: 0,
        }
    }
}

struct State {
    slots: Vec<Slot>,
    watchdog_running: bool,
    positions_loaded: bool,
}

fn state() -> MutexGuard<'static, State> {
    static STATE: OnceCell<Mutex<State>> = OnceCell::new();

    STATE
        .get_or_init(|| {
            Mutex::new(State {
                slots: (0..logic::SLOT_COUNT).map(|_| Slot::new()).collect(),
                watchdog_running: false,
                positions_loaded: false,
            })
        })
        .lock()
        // A panic while holding the lock must not disable the buttons for the rest of the session.
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Seconds since CLEO first needed the clock. Used for script requests only.
fn now() -> f64 {
    static START: OnceCell<Instant> = OnceCell::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// The clock that UITouch timestamps use. Main thread only (it is cheap, but only used there).
fn system_uptime() -> f64 {
    unsafe {
        let info: *mut Object = msg_send![class!(NSProcessInfo), processInfo];
        msg_send![info, systemUptime]
    }
}

fn game_user_paused() -> bool {
    crate::hook::deref_global::<bool>(crate::addr::TIMER_USER_PAUSE)
}

fn start_watchdog_if_needed(state: &mut State) {
    if !state.watchdog_running {
        state.watchdog_running = true;
        dispatch::Queue::main().exec_async(watchdog_tick);
    }
}

// ---------------------------------------------------------------------------------------------
// Script side (game thread)
// ---------------------------------------------------------------------------------------------

/// 0E00: keep `slot` visible for this frame.
pub fn request(slot: usize, owner: usize) {
    let mut state = state();
    let slot_state = &mut state.slots[slot];
    slot_state.last_request = Some(now());
    slot_state.owner = owner;
    start_watchdog_if_needed(&mut state);
}

/// 0E01: oldest unread event code for `slot` (0 = none, 1 = tap, 2 = hold, 3 = close).
pub fn take_event(slot: usize) -> i32 {
    state().slots[slot].events.pop_code()
}

/// 0E02: what the main button shows.
pub fn set_level(slot: usize, level: i32, active: bool) {
    let changed = {
        let mut state = state();
        let slot_state = &mut state.slots[slot];
        let changed = slot_state.level != level || slot_state.active != active;
        slot_state.level = level;
        slot_state.active = active;
        changed
    };

    if changed {
        dispatch::Queue::main().exec_async(move || refresh_label(slot));
    }
}

/// 0E03: label text and active colour of a labelled slot (1..). Ignored for Turbo's slot, whose
/// label stays "TURBO nX".
pub fn set_label(slot: usize, text: String, rgb: (u8, u8, u8)) {
    if logic::slot_kind(slot) != SlotKind::Labelled {
        log::warn!("0E03: slot {slot} keeps its own label");
        return;
    }

    let changed = {
        let mut state = state();
        let slot_state = &mut state.slots[slot];
        let changed = slot_state.label_text != text || slot_state.rgb != rgb;
        slot_state.label_text = text;
        slot_state.rgb = rgb;
        changed
    };

    if changed {
        dispatch::Queue::main().exec_async(move || refresh_label(slot));
    }
}

/// A script ended (004E): release the slots it requested, at once.
pub fn script_ended(owner: usize) {
    let mut state = state();

    for slot in state.slots.iter_mut() {
        if slot.owner == owner && slot.last_request.is_some() {
            slot.last_request = None;
            slot.events.clear();
        }
    }

    start_watchdog_if_needed(&mut state);
}

/// Scripts were reset (a game was loaded): release every slot.
pub fn reset_all() {
    let mut state = state();

    for slot in state.slots.iter_mut() {
        slot.last_request = None;
        slot.events.clear();
    }

    start_watchdog_if_needed(&mut state);
}

/// Called by the CLEO menu when it opens or closes. Buttons are hidden while it is open.
pub fn set_menu_open(open: bool) {
    MENU_OPEN.store(open, Ordering::SeqCst);

    if open {
        let mut state = state();
        start_watchdog_if_needed(&mut state);
    }
}

// ---------------------------------------------------------------------------------------------
// Main thread
// ---------------------------------------------------------------------------------------------

fn watchdog_tick() {
    let uptime = system_uptime();
    let time = now();
    let blocked = MENU_OPEN.load(Ordering::SeqCst) || game_user_paused();

    let mut state = state();

    if !state.positions_loaded {
        state.positions_loaded = true;
        let stored = load_positions();

        for (slot, pos) in state.slots.iter_mut().zip(stored.iter()) {
            if let Some(pos) = pos {
                slot.position = *pos;
                slot.position_known = true;
            }
        }
    }

    let mut keep_running = false;

    for index in 0..state.slots.len() {
        let slot = &mut state.slots[index];

        // A request that has expired is dropped, so the watchdog can stop until the script
        // requests the slot again.
        if slot.last_request.is_some() && logic::request_expired(time, slot.last_request) {
            slot.last_request = None;
        }

        let wanted = !blocked && slot.last_request.is_some();

        if wanted && !slot.shown {
            let occupied = occupied_by_others(&state.slots, index);
            let slot = &mut state.slots[index];
            show_slot(index, slot, &occupied);
        } else if !wanted && slot.shown {
            hide_slot(index, slot);
        }

        let slot = &mut state.slots[index];

        if slot.shown {
            if let Some(event) = slot.main_tracker.tick(uptime) {
                slot.events.push(event);
            }

            keep_running = true;
        }

        if slot.last_request.is_some() {
            keep_running = true;
        }
    }

    if keep_running || MENU_OPEN.load(Ordering::SeqCst) {
        drop(state);
        dispatch::Queue::main().exec_after(WATCHDOG_INTERVAL, watchdog_tick);
    } else {
        state.watchdog_running = false;
    }
}

fn key_window() -> *mut Object {
    unsafe {
        let application: *mut Object = msg_send![class!(UIApplication), sharedApplication];
        msg_send![application, keyWindow]
    }
}

fn window_size(window: *mut Object) -> (f64, f64) {
    if window.is_null() {
        return (0.0, 0.0);
    }

    let bounds: CGRect = unsafe { msg_send![window, bounds] };
    (bounds.size.width, bounds.size.height)
}

fn to_rect(frame: [f64; 4]) -> CGRect {
    CGRect::new(frame[0], frame[1], frame[2], frame[3])
}

/// Screen rectangles of every other slot that is on screen now (for overlap-free placement).
fn occupied_by_others(slots: &[Slot], index: usize) -> Vec<[f64; 4]> {
    let (w, h) = window_size(key_window());

    slots
        .iter()
        .enumerate()
        .filter(|(i, slot)| *i != index && slot.shown)
        .map(|(i, slot)| logic::occupied_rect(slot.position, logic::slot_kind(i), w, h))
        .collect()
}

fn show_slot(index: usize, slot: &mut Slot, occupied: &[[f64; 4]]) {
    let window = key_window();

    if window.is_null() {
        log::warn!("native button {index}: no key window yet");
        return;
    }

    unsafe {
        if slot.main_view == 0 {
            let (main, label, close) = create_views(index);
            slot.main_view = main as usize;
            slot.label = label as usize;
            slot.close_view = close as usize;
        }

        let (w, h) = window_size(window);
        let kind = logic::slot_kind(index);

        if !slot.position_known && kind == SlotKind::Labelled {
            slot.position = logic::default_position(index, w, h);
        }

        // Never on top of another button that is already on screen.
        slot.position = logic::free_position(slot.position, kind, occupied, w, h);
        place_views_at(index, slot, w, h);

        let main = slot.main_view as *mut Object;
        let _: () = msg_send![window, addSubview: main];
        let _: () = msg_send![window, bringSubviewToFront: main];

        if slot.close_view != 0 {
            let close = slot.close_view as *mut Object;
            let _: () = msg_send![window, addSubview: close];
            let _: () = msg_send![window, bringSubviewToFront: close];
        }
    }

    slot.main_tracker = GestureTracker::new(true);
    slot.close_tracker = GestureTracker::new(false);
    slot.shown = true;
    apply_label(index, slot);
    log::info!("native button {index} shown");
}

fn hide_slot(index: usize, slot: &mut Slot) {
    unsafe {
        if slot.main_view != 0 {
            let _: () = msg_send![slot.main_view as *mut Object, removeFromSuperview];
        }

        if slot.close_view != 0 {
            let _: () = msg_send![slot.close_view as *mut Object, removeFromSuperview];
        }
    }

    if slot.main_tracker.is_dragging() {
        save_positions_from(slot.position, index);
    }

    slot.main_tracker = GestureTracker::new(true);
    slot.close_tracker = GestureTracker::new(false);
    slot.events.clear();
    slot.shown = false;
    log::info!("native button {index} hidden");
}

fn place_views_at(index: usize, slot: &Slot, w: f64, h: f64) {
    if slot.main_view == 0 {
        return;
    }

    let (main, close) = logic::frames_kind(slot.position, logic::slot_kind(index), w, h);

    unsafe {
        let _: () = msg_send![slot.main_view as *mut Object, setFrame: to_rect(main)];

        if slot.close_view != 0 {
            let _: () = msg_send![slot.close_view as *mut Object, setFrame: to_rect(close)];
        }
    }
}

fn refresh_label(index: usize) {
    let mut state = state();

    if let Some(slot) = state.slots.get_mut(index) {
        if slot.shown {
            apply_label(index, slot);
        }
    }
}

fn apply_label(index: usize, slot: &Slot) {
    if slot.main_view == 0 {
        return;
    }

    let (text, rgb) = match logic::slot_kind(index) {
        SlotKind::Turbo => (
            logic::label_text(slot.level, slot.active),
            if slot.active { ACTIVE_RGB } else { IDLE_RGB },
        ),
        SlotKind::Labelled => (
            logic::labelled_text(&slot.label_text, index),
            if slot.active { slot.rgb } else { IDLE_RGB },
        ),
    };

    unsafe {
        let label = slot.label as *mut Object;
        let _: () = msg_send![label, setText: super::gui::ns_string(text)];
        let _: () =
            msg_send![slot.main_view as *mut Object, setBackgroundColor: colours::get(rgb, 1.0)];
    }
}

fn button_class() -> &'static Class {
    if let Some(class) = Class::get(CLASS_NAME) {
        return class;
    }

    let mut decl = ClassDecl::new(CLASS_NAME, class!(UIView))
        .expect("CLEONativeButtonView could not be declared");

    decl.add_ivar::<i32>("cleoSlot");
    decl.add_ivar::<i32>("cleoPart");

    unsafe {
        decl.add_method(
            sel!(touchesBegan:withEvent:),
            touches_began as extern "C" fn(&mut Object, Sel, *mut Object, *mut Object),
        );
        decl.add_method(
            sel!(touchesMoved:withEvent:),
            touches_moved as extern "C" fn(&mut Object, Sel, *mut Object, *mut Object),
        );
        decl.add_method(
            sel!(touchesEnded:withEvent:),
            touches_ended as extern "C" fn(&mut Object, Sel, *mut Object, *mut Object),
        );
        decl.add_method(
            sel!(touchesCancelled:withEvent:),
            touches_cancelled as extern "C" fn(&mut Object, Sel, *mut Object, *mut Object),
        );
    }

    decl.register()
}

unsafe fn new_view(slot: usize, part: i32, frame: CGRect) -> *mut Object {
    let view: *mut Object = msg_send![button_class(), alloc];
    let view: *mut Object = msg_send![view, initWithFrame: frame];

    (*view).set_ivar::<i32>("cleoSlot", slot as i32);
    (*view).set_ivar::<i32>("cleoPart", part);

    // One finger per view; other fingers elsewhere on the screen stay free for GTA.
    let _: () = msg_send![view, setMultipleTouchEnabled: NO];
    let _: () = msg_send![view, setExclusiveTouch: NO];
    let _: () = msg_send![view, setUserInteractionEnabled: YES];
    let _: () = msg_send![view, setAlpha: 1.0f64];
    let _: () = msg_send![view, setOpaque: NO];

    let layer: *mut Object = msg_send![view, layer];
    let _: () = msg_send![layer, setMasksToBounds: YES];
    let _: () = msg_send![layer, setBorderWidth: 2.0f64];
    let white: *mut Object = msg_send![class!(UIColor), whiteColor];
    let white_cg: *mut Object = msg_send![white, CGColor];
    let _: () = msg_send![layer, setBorderColor: white_cg];

    view
}

unsafe fn new_label(frame: CGRect, text: &str, size: f64) -> *mut Object {
    let label: *mut Object = msg_send![class!(UILabel), alloc];
    let label: *mut Object = msg_send![label, initWithFrame: frame];
    let font: *mut Object = msg_send![class!(UIFont), boldSystemFontOfSize: size];
    let white: *mut Object = msg_send![class!(UIColor), whiteColor];

    let _: () = msg_send![label, setFont: font];
    let _: () = msg_send![label, setTextColor: white];
    // NSTextAlignmentCenter is 1 on iOS.
    let _: () = msg_send![label, setTextAlignment: 1i64];
    let _: () = msg_send![label, setAdjustsFontSizeToFitWidth: YES];
    let _: () = msg_send![label, setUserInteractionEnabled: NO];
    let _: () = msg_send![label, setText: super::gui::ns_string(text)];

    label
}

/// Returns (main view, its label, close view). Labelled slots have no close view (0).
unsafe fn create_views(slot: usize) -> (*mut Object, *mut Object, *mut Object) {
    let kind = logic::slot_kind(slot);
    let (bw, bh) = logic::main_size(kind);
    let main_frame = CGRect::new(0.0, 0.0, bw, bh);
    let main = new_view(slot, PART_MAIN, main_frame);
    let main_layer: *mut Object = msg_send![main, layer];
    let _: () = msg_send![main_layer, setCornerRadius: if kind == SlotKind::Turbo { 12.0f64 } else { 10.0f64 }];
    let _: () = msg_send![main, setBackgroundColor: colours::get(IDLE_RGB, 1.0)];

    let initial = match kind {
        SlotKind::Turbo => logic::label_text(1, false),
        SlotKind::Labelled => logic::labelled_text("", slot),
    };
    let label = new_label(
        CGRect::new(6.0, 0.0, bw - 12.0, bh),
        &initial,
        if kind == SlotKind::Turbo { 18.0 } else { 16.0 },
    );
    let _: () = msg_send![main, addSubview: label];

    if kind == SlotKind::Labelled {
        return (main, label, std::ptr::null_mut());
    }

    let close_frame = CGRect::new(0.0, 0.0, logic::CLOSE_SIZE, logic::CLOSE_SIZE);
    let close = new_view(slot, PART_CLOSE, close_frame);
    let close_layer: *mut Object = msg_send![close, layer];
    let _: () = msg_send![close_layer, setCornerRadius: logic::CLOSE_SIZE / 2.0];
    let _: () = msg_send![close, setBackgroundColor: colours::get(CLOSE_RGB, 1.0)];

    let cross = new_label(
        CGRect::new(0.0, 0.0, logic::CLOSE_SIZE, logic::CLOSE_SIZE),
        "\u{2715}",
        18.0,
    );
    let _: () = msg_send![close, addSubview: cross];

    // Kept for the rest of the session and reused; they are only added to and removed from the
    // window.
    (main, label, close)
}

#[derive(Clone, Copy)]
enum Phase {
    Began,
    Moved,
    Ended,
    Cancelled,
}

extern "C" fn touches_began(this: &mut Object, _: Sel, touches: *mut Object, _: *mut Object) {
    handle_touch(this, touches, Phase::Began);
}

extern "C" fn touches_moved(this: &mut Object, _: Sel, touches: *mut Object, _: *mut Object) {
    handle_touch(this, touches, Phase::Moved);
}

extern "C" fn touches_ended(this: &mut Object, _: Sel, touches: *mut Object, _: *mut Object) {
    handle_touch(this, touches, Phase::Ended);
}

extern "C" fn touches_cancelled(this: &mut Object, _: Sel, touches: *mut Object, _: *mut Object) {
    handle_touch(this, touches, Phase::Cancelled);
}

/// UIKit calls this on the main thread. The touch is deliberately not passed to `super`, so it is
/// not forwarded to any other responder.
fn handle_touch(this: &mut Object, touches: *mut Object, phase: Phase) {
    let (slot_index, part) = unsafe {
        (
            *this.get_ivar::<i32>("cleoSlot") as usize,
            *this.get_ivar::<i32>("cleoPart"),
        )
    };

    if touches.is_null() || slot_index >= logic::SLOT_COUNT {
        return;
    }

    let (point, time, window) = unsafe {
        let touch: *mut Object = msg_send![touches, anyObject];

        if touch.is_null() {
            return;
        }

        let window: *mut Object = msg_send![this as *mut Object, superview];
        let point: CGPoint = msg_send![touch, locationInView: window];
        let time: f64 = msg_send![touch, timestamp];
        (point, time, window)
    };

    let mut state = state();
    let slot = &mut state.slots[slot_index];

    if !slot.shown {
        return;
    }

    if part == PART_CLOSE && slot.close_view != 0 {
        match phase {
            Phase::Began => slot.close_tracker.down(time, point.x, point.y),
            Phase::Moved => {
                let _ = slot.close_tracker.moved(time, point.x, point.y);
            }
            Phase::Ended => {
                if let (Some(ButtonEvent::Tap), _) = slot.close_tracker.up(time) {
                    slot.events.push(ButtonEvent::Close);
                }
            }
            Phase::Cancelled => {
                slot.close_tracker.cancel();
            }
        }

        return;
    }

    match phase {
        Phase::Began => {
            slot.main_tracker.down(time, point.x, point.y);
            slot.drag_start = slot.position;
        }

        Phase::Moved => {
            if let MoveResult::Drag { dx, dy } = slot.main_tracker.moved(time, point.x, point.y) {
                let (w, h) = window_size(window);
                let kind = logic::slot_kind(slot_index);
                slot.position = logic::dragged_position_kind(slot.drag_start, dx, dy, kind, w, h);
                place_views_at(slot_index, slot, w, h);
            }
        }

        Phase::Ended | Phase::Cancelled => {
            let (event, was_drag) = match phase {
                Phase::Ended => slot.main_tracker.up(time),
                _ => (None, slot.main_tracker.cancel()),
            };

            if let Some(event) = event {
                slot.events.push(event);
            }

            if was_drag {
                // Dropped on another button: back to where the drag began.
                let (w, h) = window_size(window);
                let occupied = occupied_by_others(&state.slots, slot_index);
                let slot = &mut state.slots[slot_index];
                let kind = logic::slot_kind(slot_index);
                slot.position =
                    logic::drop_position(slot.position, slot.drag_start, kind, &occupied, w, h);
                slot.position_known = true;
                place_views_at(slot_index, slot, w, h);
                let position = slot.position;
                drop(state);
                save_positions_from(position, slot_index);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Settings file (Documents/cleo_native_buttons.txt): only this file is ever written.
// ---------------------------------------------------------------------------------------------

fn settings_path() -> std::path::PathBuf {
    super::resources::get_documents_path(SETTINGS_FILE)
}

fn load_positions() -> [Option<Position>; logic::SLOT_COUNT] {
    match std::fs::read_to_string(settings_path()) {
        Ok(text) => logic::parse_positions(&text),
        Err(_) => [None; logic::SLOT_COUNT],
    }
}

/// Stores one slot's position, keeping the others from the file. Writes a temporary file next to
/// it first and renames it, so a crash never leaves a half-written settings file.
fn save_positions_from(position: Position, slot: usize) {
    let mut positions = load_positions();

    if slot < positions.len() {
        positions[slot] = Some(position);
    }

    let path = settings_path();
    let temp = path.with_extension("txt.tmp");
    let text = logic::serialise_positions(&positions);

    let result = std::fs::write(&temp, text).and_then(|_| std::fs::rename(&temp, &path));

    match result {
        Ok(()) => log::info!("native button {slot}: position saved"),
        Err(err) => log::warn!("native button {slot}: could not save position: {err}"),
    }
}
