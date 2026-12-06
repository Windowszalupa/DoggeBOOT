//! Selection and countdown state of the boot menu.

/// Selected row in a list of `len` items. Moving past either end wraps around.
#[derive(Debug, Clone)]
pub struct Menu {
    len: usize,
    selected: usize,
}

impl Menu {
    #[must_use]
    pub fn new(len: usize, selected: usize) -> Self {
        Self {
            len,
            selected: selected.min(len.saturating_sub(1)),
        }
    }

    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn up(&mut self) {
        if self.len > 0 {
            self.selected = (self.selected + self.len - 1) % self.len;
        }
    }

    pub fn down(&mut self) {
        if self.len > 0 {
            self.selected = (self.selected + 1) % self.len;
        }
    }
}

/// Seconds left before the default entry boots. A timeout of 0 means no countdown.
#[derive(Debug, Clone)]
pub struct Countdown(Option<u32>);

impl Countdown {
    #[must_use]
    pub fn new(seconds: u32) -> Self {
        Self((seconds > 0).then_some(seconds))
    }

    #[must_use]
    pub fn remaining(&self) -> Option<u32> {
        self.0
    }

    /// Stops the countdown, e.g. after any key press.
    pub fn cancel(&mut self) {
        self.0 = None;
    }

    /// Counts one second down. Returns true once the time is up.
    pub fn tick(&mut self) -> bool {
        match &mut self.0 {
            Some(left) => {
                *left = left.saturating_sub(1);
                *left == 0
            }
            None => false,
        }
    }
}
