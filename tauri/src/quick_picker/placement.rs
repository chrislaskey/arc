//! Where the Quick Agent's window opens: near the top of the screen the
//! pointer is on, like Spotlight.

use tauri::{AppHandle, LogicalPosition, Monitor};

use crate::macos::ScreenRect;

use super::panel;

/// Where the window's top goes on the screen, as a fraction of its height.
const SCREEN_TOP_FRACTION: f64 = 0.12;

/// Centered in the upper part of the screen.
pub fn position_on_screen(screen: &ScreenRect) -> LogicalPosition<f64> {
    LogicalPosition::new(
        screen.x + (screen.width - panel::WIDTH) / 2.0,
        screen.y + screen.height * SCREEN_TOP_FRACTION,
    )
}

/// The nearest position at which the whole window is on the screen.
pub fn keep_on_screen(position: LogicalPosition<f64>, screen: &ScreenRect) -> LogicalPosition<f64> {
    let x = position
        .x
        .min(screen.x + screen.width - panel::WIDTH)
        .max(screen.x);
    let y = position
        .y
        .min(screen.y + screen.height - panel::HEIGHT)
        .max(screen.y);
    LogicalPosition::new(x, y)
}

/// The usable area of the screen the pointer is on, else of the main one.
pub fn pointer_screen(app: &AppHandle) -> Result<ScreenRect, String> {
    let primary = app
        .primary_monitor()
        .map_err(|error| error.to_string())?
        .ok_or("no main display")?;
    // Tauri reports the pointer in the main display's physical pixels.
    let pointer = app
        .cursor_position()
        .map_err(|error| error.to_string())?
        .to_logical(primary.scale_factor());
    Ok(screen_at(app, pointer).unwrap_or_else(|| screen_rect(&primary)))
}

/// The usable area of the screen containing `position`, in points.
fn screen_at(app: &AppHandle, position: LogicalPosition<f64>) -> Option<ScreenRect> {
    // On macOS Tauri's `monitor_from_point` takes points, unlike `Monitor`'s
    // position, size and work area, which are physical pixels.
    app.monitor_from_point(position.x, position.y)
        .ok()
        .flatten()
        .map(|monitor| screen_rect(&monitor))
}

fn screen_rect(monitor: &Monitor) -> ScreenRect {
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    ScreenRect {
        x: f64::from(area.position.x) / scale,
        y: f64::from(area.position.y) / scale,
        width: f64::from(area.size.width) / scale,
        height: f64::from(area.size.height) / scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: ScreenRect = ScreenRect {
        x: 0.0,
        y: 25.0,
        width: 1440.0,
        height: 875.0,
    };

    #[test]
    fn quick_picker_position_on_screen_is_centered_near_the_top() {
        let position = position_on_screen(&SCREEN);
        assert_eq!((position.x, position.y), (440.0, 130.0));
    }

    #[test]
    fn quick_picker_keep_on_screen_moves_a_position_inside() {
        let inside = keep_on_screen(LogicalPosition::new(100.0, 100.0), &SCREEN);
        assert_eq!((inside.x, inside.y), (100.0, 100.0));

        let past_the_bottom_right = keep_on_screen(LogicalPosition::new(1400.0, 1500.0), &SCREEN);
        assert_eq!(
            (past_the_bottom_right.x, past_the_bottom_right.y),
            (880.0, 280.0)
        );

        let past_the_top_left = keep_on_screen(LogicalPosition::new(-50.0, 0.0), &SCREEN);
        assert_eq!((past_the_top_left.x, past_the_top_left.y), (0.0, 25.0));
    }
}
