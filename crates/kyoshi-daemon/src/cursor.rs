use crate::runtime::Runtime;
use kyoshi_core::Event;
use std::time::Duration;

const POLL: Duration = Duration::from_millis(50);
const MIN_STEP: i16 = 2;

/// Where the pointer is on the main display, in thousandths of its size. Off-display positions go past 0..1000.
#[cfg(target_os = "macos")]
fn pointer() -> Option<(i16, i16)> {
    use core_graphics::display::CGDisplay;
    use core_graphics::event::CGEvent;
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState).ok()?;
    let at = CGEvent::new(source).ok()?.location();
    let bounds = CGDisplay::main().bounds();
    if bounds.size.width < 1.0 || bounds.size.height < 1.0 {
        return None;
    }

    let scale = |v: f64, origin: f64, size: f64| {
        ((v - origin) / size * 1000.0)
            .round()
            .clamp(-1000.0, 2000.0) as i16
    };
    return Some((
        scale(at.x, bounds.origin.x, bounds.size.width),
        scale(at.y, bounds.origin.y, bounds.size.height),
    ));
}

#[cfg(not(target_os = "macos"))]
fn pointer() -> Option<(i16, i16)> {
    return None;
}

/// Publishes the pointer position whenever it moves, so the mascot can look at it.
pub fn spawn(rt: &Runtime) {
    let rt = rt.clone();
    rt.clone().tasks.spawn(async move {
        let mut last = (i16::MIN, i16::MIN);
        let mut tick = tokio::time::interval(POLL);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = rt.shutdown.cancelled() => return,
                _ = tick.tick() => {}
            }

            let Some((x, y)) = pointer() else {
                continue;
            };

            if (x - last.0).abs() < MIN_STEP && (y - last.1).abs() < MIN_STEP {
                continue;
            }

            last = (x, y);
            rt.bus.publish(Event::MascotCursor { x, y });
        }
    });
}
