//! What the print preview window shows and does (S-COM-07a). Ported from `$TS print-windows.tsx` (`PrintPreviewWindow`).

use crate::device::{PageOp, page_ops};
use crate::hub::PrintUiHost;
use crate::layout::{DEFAULT_PAGE_H, DEFAULT_PAGE_W};
use crate::service::{PrintOutcome, PrintWindows};

/// What the user asked for in the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    /// Print the page.
    Print,
    /// Close the preview.
    Close,
}

/// What the window shows.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewView {
    /// The page size in points (the canvas size).
    pub canvas: (f64, f64),
    /// The drawing operations of the page; empty until the preview exists.
    pub ops: Vec<PageOp>,
    /// The image the operations draw.
    pub png: Option<Vec<u8>>,
}

/// The state of the preview window.
pub struct PreviewState {
    host: PrintUiHost,
}

impl PreviewState {
    /// A state over `host`.
    pub fn new(host: PrintUiHost) -> Self {
        Self { host }
    }

    /// What to draw.
    pub fn view(&self) -> PreviewView {
        // Without a preview the canvas is the default page
        let Some(p) = self.host.service.preview() else {
            return PreviewView {
                canvas: (DEFAULT_PAGE_W, DEFAULT_PAGE_H),
                ops: Vec::new(),
                png: None,
            };
        };
        PreviewView {
            canvas: (p.layout.page_w, p.layout.page_h),
            ops: page_ops(&p.layout),
            png: Some(p.png),
        }
    }

    /// Applies one action; `true` closes the window.
    pub fn apply(&mut self, action: PreviewAction) -> bool {
        // each action pages or prints
        match action {
            PreviewAction::Close => {
                self.host.hub.close_preview();
                true
            }
            // A printed job ends the session and closes both windows
            PreviewAction::Print => match self.host.service.print() {
                PrintOutcome::Printed => {
                    self.host.hub.close_preview();
                    self.host.hub.close_options();
                    true
                }
                PrintOutcome::Failed(_) => false,
            },
        }
    }
}
