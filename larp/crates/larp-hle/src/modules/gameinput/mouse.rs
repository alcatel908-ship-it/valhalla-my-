//! The mouse for the keyboard's stand-in pad, PC style (`LARP_KBM_PC=1`):
//! a left click into the window captures the mouse (F2 or `` ` `` toggles
//! it, Esc and P let it go), moving it turns the camera (the right stick),
//! the left button is the right trigger (shoot), the right button the left
//! trigger (aim), the middle button the right stick's press (look behind).
//!
//! Taken from VIctory-xmem (GPL-3.0, like this fork): the cursor capture,
//! [`MouseButtons`] and the PC key table (`super::PC_BUTTONS`) by lobomfz
//! (xmem commit 2773fdf), the per-frame turn ([`MouseLook`], [`StickCurve`])
//! and the click that captures from the Valhalla fork, as Valhalla-xmem has
//! them (commit 23c507b).

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ClipCursor, GetCursorPos, GetForegroundWindow, GetWindowInfo, GetWindowThreadProcessId,
    HTCLIENT, PostMessageW, SetCursorPos, WINDOWINFO, WM_MOUSEMOVE, WM_SETCURSOR,
};

use super::{PadState, RIGHT_STICK};

/// An on/off variable: `1`, `true`, `yes` or `on` (any case) is on.
fn flag(name: &str) -> Option<bool> {
    std::env::var(name).ok().map(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// A number from `name`, if it is one and `ok` takes it.
fn number(name: &str, ok: fn(f32) -> bool, default: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|&v| v.is_finite() && ok(v))
        .unwrap_or(default)
}

/// PC controls: the PC key table for the stand-in pad and the mouse
/// (`LARP_KBM_PC=1`; off unless set, so the plain table stays as it was).
pub(super) fn pc_kbm() -> bool {
    static ON: LazyLock<bool> = LazyLock::new(|| {
        let on = flag("LARP_KBM_PC").unwrap_or(false);
        if on {
            tracing::info!(
                sens = sens(),
                invert_y = invert_y(),
                autolock = autolock(),
                "input: PC controls (LARP_KBM_PC=1): mouse look on a left click into the window, F2 or ` toggles, Esc/P frees"
            );
        }
        on
    });
    *ON
}

/// Mouse-look speed, a factor (`LARP_MOUSE_SENS`, default 1).
fn sens() -> f32 {
    static SENS: LazyLock<f32> = LazyLock::new(|| number("LARP_MOUSE_SENS", |v| v > 0.0, 1.0));
    *SENS
}

/// Mouse up looks up unless `LARP_MOUSE_INVERT_Y=1`.
fn invert_y() -> bool {
    static INVERT: LazyLock<bool> = LazyLock::new(|| flag("LARP_MOUSE_INVERT_Y").unwrap_or(false));
    *INVERT
}

/// A left click into the window captures the mouse (`LARP_MOUSE_AUTOLOCK=0`:
/// only F2 or `` ` `` does).
fn autolock() -> bool {
    static ON: LazyLock<bool> = LazyLock::new(|| flag("LARP_MOUSE_AUTOLOCK").unwrap_or(true));
    *ON
}

/// The mouse is captured: the window hides the cursor over its client area
/// (`super::super::lifecycle`, `WM_SETCURSOR`).
static LOCKED: AtomicBool = AtomicBool::new(false);

/// Whether the cursor is to be hidden over the window's client area.
pub(crate) fn cursor_locked() -> bool {
    LOCKED.load(Ordering::Acquire)
}

/// The title's stick response, measured on title 1.0.2.1 (Valhalla run 138,
/// 29.11.2026): the camera turns a fixed angle *per frame* for a stick
/// deflection, however long the frame; nothing below a dead zone of about
/// 0.2; above it about `3.67° * ((s - 0.2) / 0.8)^3.15` a frame.
/// `LARP_MOUSE_DEADZONE`, `LARP_MOUSE_CURVE` and `LARP_MOUSE_MAX_DEG`
/// override it (`LARP_MOUSE_DEADZONE=0 LARP_MOUSE_CURVE=1`: a linear stick).
#[derive(Clone, Copy)]
pub(super) struct StickCurve {
    deadzone: f32,
    exponent: f32,
    max_deg: f32,
}

impl StickCurve {
    const MEASURED: Self = Self {
        deadzone: 0.2,
        exponent: 3.15,
        max_deg: 3.67,
    };

    fn get() -> Self {
        static CURVE: LazyLock<StickCurve> = LazyLock::new(|| {
            let m = StickCurve::MEASURED;
            let curve = StickCurve {
                deadzone: number(
                    "LARP_MOUSE_DEADZONE",
                    |v| (0.0..0.9).contains(&v),
                    m.deadzone,
                ),
                exponent: number("LARP_MOUSE_CURVE", |v| (0.2..=8.0).contains(&v), m.exponent),
                max_deg: number("LARP_MOUSE_MAX_DEG", |v| v > 0.0, m.max_deg),
            };
            tracing::debug!(
                deadzone = curve.deadzone,
                exponent = curve.exponent,
                max_deg = curve.max_deg,
                "mouse look: the title's stick curve"
            );
            curve
        });
        *CURVE
    }

    /// The stick that turns `(x, y)` degrees in one frame (at most the
    /// fastest turn); the direction kept.
    fn stick(self, x: f32, y: f32) -> (f32, f32) {
        let length = x.hypot(y);
        if length < 1e-4 {
            return (0.0, 0.0);
        }
        let share = (length / self.max_deg).min(1.0);
        let deflection = self.deadzone + (1.0 - self.deadzone) * share.powf(1.0 / self.exponent);
        let k = deflection.min(1.0) / length;
        (x * k, y * k)
    }
}

/// Mouse movement to the right stick, frame by frame. A stick proportional
/// to the mouse's speed did nothing for slow movement (the title's dead
/// zone) and jumped to full turning for a little more. So the pixels moved
/// are summed, and when the title begins a frame the sum becomes the turn
/// that frame should make: [`MouseLook::DEG_PER_PX`] a pixel, put through
/// the inverse of the title's curve. The stick holds still for the whole
/// frame, so the title sees the same value however late it reads. A turn
/// beyond the title's fastest is carried into the next frames (at most
/// [`MouseLook::CARRY_FRAMES`]), so a quick flick still turns as far.
#[derive(Default)]
pub(super) struct MouseLook {
    /// Degrees (x right, y up) still to turn.
    pending: (f32, f32),
    /// The stick held for the current frame.
    out: (f32, f32),
    /// The frame `out` was made at.
    frame: u64,
    /// Time since `out` was made (no frames: loading or paused).
    since: Duration,
}

impl MouseLook {
    /// Degrees a pixel at `LARP_MOUSE_SENS=1`: about 5,540 pixels a full
    /// turn (8.8 cm at 1,600 dpi), as in Valhalla-xmem.
    pub(super) const DEG_PER_PX: f32 = 0.065;
    /// How many frames of the fastest turn a flick may still owe.
    const CARRY_FRAMES: f32 = 3.0;
    /// No frame for this long: the stick goes back to rest.
    const STALE: Duration = Duration::from_millis(250);

    fn reset(&mut self) {
        *self = Self {
            frame: self.frame,
            ..Self::default()
        };
    }

    /// One poll: `(dx, dy)` pixels moved over `dt`; `frame` the frames the
    /// title has begun so far.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn step(
        &mut self,
        dx: i32,
        dy: i32,
        dt: Duration,
        frame: u64,
        curve: StickCurve,
        sens: f32,
        invert_y: bool,
    ) -> (f32, f32) {
        let y_sign = if invert_y { 1.0 } else { -1.0 };
        let deg = Self::DEG_PER_PX * sens;
        let limit = curve.max_deg * (1.0 + Self::CARRY_FRAMES);
        let (px, py) = self.pending;
        let (px, py) = (px + dx as f32 * deg, py + dy as f32 * deg * y_sign);
        let length = px.hypot(py);
        let k = if length > limit { limit / length } else { 1.0 };
        self.pending = (px * k, py * k);
        self.since += dt;
        if frame != self.frame {
            self.frame = frame;
            self.since = Duration::ZERO;
            // This frame's turn: what is pending, at most the fastest; the
            // rest waits for the next frames.
            let (px, py) = self.pending;
            let length = px.hypot(py);
            let k = if length > curve.max_deg {
                curve.max_deg / length
            } else {
                1.0
            };
            let (tx, ty) = (px * k, py * k);
            self.pending = (px - tx, py - ty);
            self.out = curve.stick(tx, ty);
        } else if self.since >= Self::STALE {
            self.out = (0.0, 0.0);
            self.pending = (0.0, 0.0);
        }
        self.out
    }
}

/// `[left, right, middle]` buttons, taken only on a press that starts over
/// the window (or while captured): holding one on the title bar or in
/// another program and dragging into the window fires nothing.
#[derive(Default)]
pub(super) struct MouseButtons {
    seeded: bool,
    prev: [bool; 3],
    captured: [bool; 3],
}

impl MouseButtons {
    fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn update(&mut self, down: [bool; 3], eligible: bool) -> [bool; 3] {
        if !self.seeded {
            self.seeded = true;
            self.prev = down;
            self.captured = [false; 3];
            return self.captured;
        }
        for ((&is_down, prev), captured) in down.iter().zip(&mut self.prev).zip(&mut self.captured)
        {
            if !is_down {
                *captured = false;
            } else if !*prev && eligible {
                *captured = true;
            }
            *prev = is_down;
        }
        self.captured
    }
}

/// The mouse's share of the stand-in pad, read at each poll.
#[derive(Default)]
pub(super) struct Mouse {
    locked: bool,
    just_locked: bool,
    toggle_was_down: bool,
    /// Where the cursor was put back to after the last move.
    anchor: (i32, i32),
    last_poll: Option<Instant>,
    look: MouseLook,
    buttons: MouseButtons,
    /// The left button was down at the last poll (the edge that captures).
    lmb_was_down: bool,
    /// The click that captured the mouse: not a trigger until let go.
    capture_click: bool,
}

fn key_down(vk: i32) -> bool {
    // SAFETY: a plain query.
    unsafe { GetAsyncKeyState(vk) < 0 }
}

impl Mouse {
    fn set_locked(&mut self, locked: bool, hwnd: Option<HWND>) {
        if self.locked == locked {
            return;
        }
        self.locked = locked;
        LOCKED.store(locked, Ordering::Release);
        // The cursor stays inside the client area while captured: under
        // Wine on Wayland (XWayland) a cursor warp is only honoured reliably
        // while the pointer is confined; without it the cursor runs into the
        // screen's edge and the camera stops turning.
        let clip = if locked {
            hwnd.and_then(client_rect)
        } else {
            None
        };
        // SAFETY: a valid rectangle, or null (frees the cursor).
        unsafe {
            match clip {
                Some((left, top, right, bottom)) => {
                    ClipCursor(&RECT {
                        left,
                        top,
                        right,
                        bottom,
                    });
                }
                None => {
                    ClipCursor(std::ptr::null());
                }
            }
        }
        if let Some(hwnd) = hwnd {
            // The window's thread sets the cursor now, not at the next move.
            let lparam = (HTCLIENT as isize) | ((WM_MOUSEMOVE as isize) << 16);
            // SAFETY: an asynchronous post to our own window.
            unsafe {
                let _ = PostMessageW(hwnd, WM_SETCURSOR, hwnd as usize, lparam);
            }
        }
    }

    fn disarm(&mut self, hwnd: Option<HWND>, reason: &'static str) {
        if self.locked {
            self.set_locked(false, hwnd);
            tracing::info!(reason, "mouse look off");
        }
        self.just_locked = false;
        self.look.reset();
        self.last_poll = None;
        self.toggle_was_down = false;
        self.buttons.reset();
        self.lmb_was_down = false;
        self.capture_click = false;
    }

    /// The pad the mouse makes now. `active`: the stand-in pad counts (PC
    /// controls on); `quiet`: the title gets no input now (the settings
    /// menu is open, the layer holds it at its menu), so the mouse makes
    /// nothing but stays captured.
    pub(super) fn pad(&mut self, active: bool, quiet: bool) -> PadState {
        if !active {
            if self.locked {
                self.disarm(foreground_window(), "PC controls off");
            }
            return PadState::default();
        }
        let Some(hwnd) = foreground_window() else {
            self.disarm(None, "focus lost");
            return PadState::default();
        };
        if quiet {
            self.look.reset();
            self.last_poll = None;
            return PadState::default();
        }

        // F2 (layout-independent) or `` ` `` / `~` (US layout) toggles.
        let toggle_down = key_down(0x71) || key_down(0xC0);
        if toggle_down && !self.toggle_was_down {
            let next = !self.locked;
            self.set_locked(next, Some(hwnd));
            self.just_locked = next;
            self.look.reset();
            tracing::info!(on = next, "mouse look toggled");
        }
        self.toggle_was_down = toggle_down;

        // Esc or P opens the pause menu and frees the mouse: nobody is
        // trapped in mouse look.
        if self.locked && (key_down(0x1B) || key_down(i32::from(b'P'))) {
            self.set_locked(false, Some(hwnd));
            self.just_locked = false;
            self.look.reset();
            tracing::info!("mouse look off (menu key)");
        }

        let Some((left, top, right, bottom)) = client_rect(hwnd) else {
            self.disarm(Some(hwnd), "no client area");
            return PadState::default();
        };
        let mut pos = POINT::default();
        // SAFETY: room for the point.
        if unsafe { GetCursorPos(&mut pos) } == 0 {
            self.disarm(Some(hwnd), "cursor query failed");
            return PadState::default();
        }
        let in_client = (left..right).contains(&pos.x) && (top..bottom).contains(&pos.y);

        // A fresh left click into the client area captures.
        let lmb_down = key_down(0x01);
        if autolock() && !self.locked && lmb_down && !self.lmb_was_down && in_client {
            self.set_locked(true, Some(hwnd));
            self.just_locked = true;
            self.capture_click = true;
            self.look.reset();
            tracing::info!(
                "mouse look on (left click into the window; F2 or ` toggles, Esc frees)"
            );
        }
        self.lmb_was_down = lmb_down;
        if self.capture_click && !lmb_down {
            self.capture_click = false;
        }

        let now = Instant::now();
        let dt = self
            .last_poll
            .replace(now)
            .map_or(super::POLL, |prev| now.saturating_duration_since(prev));

        let (right_x, right_y) = if self.locked {
            let (cx, cy) = (left + (right - left) / 2, top + (bottom - top) / 2);
            let (dx, dy) = if self.just_locked {
                self.just_locked = false;
                match recenter(cx, cy) {
                    Some(anchor) => self.anchor = anchor,
                    None => {
                        self.set_locked(false, Some(hwnd));
                        tracing::warn!("mouse look off (the cursor could not be moved)");
                    }
                }
                (0, 0)
            } else {
                let (dx, dy) = (pos.x - self.anchor.0, pos.y - self.anchor.1);
                if dx == 0 && dy == 0 {
                    (0, 0)
                } else if let Some(anchor) = recenter(cx, cy) {
                    self.anchor = anchor;
                    (dx, dy)
                } else {
                    self.set_locked(false, Some(hwnd));
                    tracing::warn!("mouse look off (the cursor could not be moved)");
                    (0, 0)
                }
            };
            if self.locked {
                self.look.step(
                    dx,
                    dy,
                    dt,
                    larp_gpu::frame::current(),
                    StickCurve::get(),
                    sens(),
                    invert_y(),
                )
            } else {
                self.look.reset();
                (0.0, 0.0)
            }
        } else {
            self.look.reset();
            (0.0, 0.0)
        };

        let [mut lmb, rmb, mmb] = self.buttons.update(
            [lmb_down, key_down(0x02), key_down(0x04)],
            self.locked || in_client,
        );
        if self.capture_click {
            lmb = false;
        }
        let mut pad = PadState {
            right_x,
            right_y,
            ..Default::default()
        };
        if lmb {
            pad.right_trigger = 1.0; // shoot, accelerate (RT)
        }
        if rmb {
            pad.left_trigger = 1.0; // aim, brake (LT)
        }
        if mmb {
            pad.buttons |= RIGHT_STICK; // look behind (R3)
        }
        pad
    }
}

/// The foreground window if it is one of ours.
fn foreground_window() -> Option<HWND> {
    let mut process = 0;
    // SAFETY: plain queries; a null window gives process 0.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        GetWindowThreadProcessId(hwnd, &mut process);
        (process == GetCurrentProcessId()).then_some(hwnd)
    }
}

/// Puts the cursor at `(cx, cy)` and reads back where it is (with
/// fractional display scaling not quite there): `None` if either fails.
fn recenter(cx: i32, cy: i32) -> Option<(i32, i32)> {
    // SAFETY: moves the cursor within our own foreground window.
    if unsafe { SetCursorPos(cx, cy) } == 0 {
        return None;
    }
    let mut settled = POINT::default();
    // SAFETY: room for the point.
    if unsafe { GetCursorPos(&mut settled) } == 0 {
        return None;
    }
    Some((settled.x, settled.y))
}

/// The window's client area in screen coordinates (none below 64 pixels).
fn client_rect(hwnd: HWND) -> Option<(i32, i32, i32, i32)> {
    let mut info = WINDOWINFO {
        cbSize: size_of::<WINDOWINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: an initialized WINDOWINFO with its size set.
    if unsafe { GetWindowInfo(hwnd, &mut info) } == 0 {
        return None;
    }
    let rc = info.rcClient;
    if rc.right - rc.left < 64 || rc.bottom - rc.top < 64 {
        return None;
    }
    Some((rc.left, rc.top, rc.right, rc.bottom))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_mouse_turns_as_far_as_it_moved() {
        let curve = StickCurve::MEASURED;
        // The title's turn for a stick, the inverse of `StickCurve::stick`.
        let title_turn = |(x, y): (f32, f32)| {
            let s = x.hypot(y);
            if s <= curve.deadzone {
                0.0
            } else {
                curve.max_deg * ((s - curve.deadzone) / (1.0 - curve.deadzone)).powf(curve.exponent)
            }
        };
        let mut look = MouseLook::default();
        let mut turned = 0.0;
        // 3 pixels a frame for 100 frames, two polls a frame.
        for frame in 1..=100 {
            turned +=
                title_turn(look.step(3, 0, Duration::from_millis(8), frame, curve, 1.0, false));
            look.step(0, 0, Duration::from_millis(8), frame, curve, 1.0, false);
        }
        let want = 300.0 * MouseLook::DEG_PER_PX;
        assert!(
            (turned - want).abs() < 0.05 * want,
            "turned {turned} of {want}"
        );
    }

    #[test]
    fn a_flick_is_carried_into_later_frames() {
        let curve = StickCurve::MEASURED;
        let mut look = MouseLook::default();
        let first = look.step(200, 0, Duration::from_millis(8), 1, curve, 1.0, false);
        assert!(
            (first.0 - 1.0).abs() < 1e-4,
            "fastest turn first: {first:?}"
        );
        let second = look.step(0, 0, Duration::from_millis(8), 2, curve, 1.0, false);
        assert!(second.0 > curve.deadzone, "the rest next frame: {second:?}");
    }

    #[test]
    fn mouse_up_looks_up_unless_inverted() {
        let curve = StickCurve::MEASURED;
        let up = MouseLook::default().step(0, -50, Duration::from_millis(8), 1, curve, 1.0, false);
        assert!(up.1 > 0.0, "{up:?}");
        let inverted =
            MouseLook::default().step(0, -50, Duration::from_millis(8), 1, curve, 1.0, true);
        assert!(inverted.1 < 0.0, "{inverted:?}");
    }

    #[test]
    fn a_held_button_dragged_in_fires_nothing() {
        let mut b = MouseButtons::default();
        assert_eq!(b.update([true, false, false], false), [false; 3]);
        // Held from outside, now over the window: still nothing.
        assert_eq!(b.update([true, false, false], true), [false; 3]);
        assert_eq!(b.update([false, false, false], true), [false; 3]);
        assert_eq!(b.update([true, true, false], true), [true, true, false]);
    }
}
