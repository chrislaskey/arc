//! macOS geometry the Quick Agent's window places itself by. The
//! pasteboard is `clipboard`'s.

/// A rectangle in screen points with the origin at the top left of the main
/// display, the same space as Tauri's logical window positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
