//! When the event loop sleeps and which window redraws (plan v7 card K7-08, step a), with no OS in it.
//!
//! Ported from: eframe 0.37 `native/run.rs` `check_redraw_requests` (a window whose repaint time has come is asked to redraw and
//! leaves the table; the loop sleeps until the earliest time left). A window asks for its own frame, so another window's request
//! never makes this one redraw.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;

/// How the event loop waits for its next event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wake {
    /// Nothing is due: sleep until an event arrives.
    Wait,
    /// Sleep until this time, or an event.
    WaitUntil(Instant),
    /// Something is due now: do not sleep.
    Poll,
}

/// The next repaint time of every window that asked for one. `K` is the window key (egui's `ViewportId` in the host).
#[derive(Debug)]
pub struct Plan<K> {
    next: HashMap<K, Instant>,
}

impl<K> Default for Plan<K> {
    fn default() -> Self {
        Self { next: HashMap::new() }
    }
}

impl<K: Copy + Eq + Hash> Plan<K> {
    /// `window` wants a frame at `when`; an earlier request it already made stays (the window is drawn at its earliest time).
    pub fn request(&mut self, window: K, when: Instant) {
        let entry = self.next.entry(window).or_insert(when);
        // Only a sooner time replaces the one that is there
        if when < *entry {
            *entry = when;
        }
    }

    /// Makes the request of `window`, if it has one, no later than `when` (the loop throttles an invisible window with it).
    pub fn pull_earlier(&mut self, window: K, when: Instant) {
        // A window with no request stays without one: nothing asked for a frame
        if let Some(entry) = self.next.get_mut(&window) {
            *entry = (*entry).min(when);
        }
    }

    /// The earliest time any window asked for, if one did.
    pub fn next(&self) -> Option<Instant> {
        self.next.values().min().copied()
    }

    /// The window is gone: its request goes with it.
    pub fn forget(&mut self, window: K) {
        self.next.remove(&window);
    }

    /// Takes the windows whose time has come (they leave the table until they ask again), in no particular order.
    pub fn take_due(&mut self, now: Instant) -> Vec<K> {
        let mut due = Vec::new();
        // A time that has come is handed out once and removed
        self.next.retain(|window, when| {
            // Not yet: it stays
            if now < *when {
                return true;
            }
            due.push(*window);
            false
        });
        due
    }

    /// How the loop waits from `now`: not at all when a window is due, until the earliest time otherwise, for an event when
    /// no window asked.
    pub fn wake(&self, now: Instant) -> Wake {
        // The earliest request decides
        match self.next() {
            None => Wake::Wait,
            Some(when) if when <= now => Wake::Poll,
            Some(when) => Wake::WaitUntil(when),
        }
    }
}

/// ShareX: what an X11 window manager forgets about a window while it is hidden: where it was moved to and that it stays above the
/// others. Both are told once more right behind the command that shows the window. It also keeps the title, which cannot be read back.
#[derive(Default)]
pub struct HeldState {
    /// The last place set while the window was hidden.
    position: Option<egui::Pos2>,
    /// The level the window was made with, or the one set last.
    level: egui::WindowLevel,
    /// The title the window was made with, or the one set last.
    title: Option<String>,
}

impl HeldState {
    /// The state of a window made with this level.
    pub fn with_level(level: Option<egui::WindowLevel>) -> Self {
        Self {
            level: level.unwrap_or_default(),
            ..Self::default()
        }
    }

    /// The title a window was made with.
    pub fn set_title(&mut self, title: Option<String>) {
        self.title = title;
    }

    /// The title of the window: what the system `told`, or the one set last when it told an empty one (winit always does on Linux).
    pub fn title(&self, told: Option<String>) -> Option<String> {
        told.filter(|t| !t.is_empty())
            .or_else(|| self.title.clone().or_else(|| Some(String::new())))
    }

    /// The commands to send to a window that is `hidden` (or not) for the ones the app asked for.
    pub fn repeat_when_shown(
        &mut self,
        mut hidden: bool,
        commands: Vec<egui::ViewportCommand>,
    ) -> Vec<egui::ViewportCommand> {
        let mut out = Vec::with_capacity(commands.len() + 2);
        // In the order they were sent
        for command in commands {
            let shows = matches!(command, egui::ViewportCommand::Visible(true));
            // Only a move of a hidden window is lost
            if let (true, egui::ViewportCommand::OuterPosition(at)) = (hidden, &command) {
                self.position = Some(*at);
            }
            // The level counts whenever it was set
            if let egui::ViewportCommand::WindowLevel(level) = command {
                self.level = level;
            }
            // The system does not tell it again
            if let egui::ViewportCommand::Title(title) = &command {
                self.title = Some(title.clone());
            }
            // Later moves in the same batch meet the new state
            if let egui::ViewportCommand::Visible(visible) = command {
                hidden = !visible;
            }
            out.push(command);
            // An ordinary window has no level to lose
            if shows && self.level != egui::WindowLevel::Normal {
                out.push(egui::ViewportCommand::WindowLevel(self.level));
            }
            // Taken, so showing the window again later leaves it where the user moved it
            if shows && let Some(at) = self.position.take() {
                out.push(egui::ViewportCommand::OuterPosition(at));
            }
        }
        out
    }
}
