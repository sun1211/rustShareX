//! Presses of the mouse buttons with their releases.
//!
//! Original: none (deviation X19, plan v8 U-14).

use crate::sample::{Interaction, Sample};

/// A button held from `down` until `end_ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Press {
    /// The sample of the button going down.
    pub down: Sample,
    /// The release; missing when the recording has none.
    pub up: Option<Sample>,
    /// When the press ended.
    pub end_ms: f64,
}

/// The button of a press: the recorded one, or the usual one of the interaction.
fn button_of(sample: &Sample) -> u8 {
    let usual = match sample.interaction {
        Some(Interaction::RightClick) => 2,
        Some(Interaction::MiddleClick) => 3,
        _ => 1,
    };
    sample.mouse_button.unwrap_or(usual)
}

/// The presses in the order of `samples`, which are sorted by time. A press without a release lasts until the next press of the
/// same button or `end_ms`; one of a file that names no buttons is a short pulse.
pub fn presses(samples: &[Sample], end_ms: f64) -> Vec<Press> {
    let mut list: Vec<Press> = Vec::new();
    // The place in `list` of the press each button is in
    let mut held: [Option<usize>; 4] = [None; 4];
    // Follow the buttons through the recording
    for sample in samples {
        let pressed = sample.interaction.is_some_and(Interaction::is_press);
        // Only presses and releases matter
        if !pressed && sample.interaction != Some(Interaction::MouseUp) {
            continue;
        }
        let button = usize::from(button_of(sample));
        // A release that names no button ends them all
        let ends_all = !pressed && sample.mouse_button.is_none();
        // End the presses this sample ends
        for (number, slot) in held.iter_mut().enumerate() {
            // A button that is not held stays so
            if (ends_all || number == button)
                && let Some(press) = slot.take().and_then(|index| list.get_mut(index))
                && (!pressed || press.down.mouse_button.is_some())
            {
                press.up = Some(*sample);
                press.end_ms = sample.time_ms;
            }
        }
        // A new press begins
        if pressed {
            // Remembered by its place
            if let Some(slot) = held.get_mut(button) {
                *slot = Some(list.len());
            }
            let known = sample.mouse_button.is_some();
            list.push(Press {
                down: *sample,
                up: None,
                // Without a release the last movement with the button counts
                end_ms: if known {
                    end_ms.max(sample.time_ms)
                } else {
                    sample.time_ms
                },
            });
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time_ms: f64, interaction: Interaction, mouse_button: Option<u8>) -> Sample {
        Sample {
            mouse_button,
            ..Sample::new(time_ms, 0.5, 0.5, interaction)
        }
    }

    /// Each button is followed on its own; what is missing ends as late as it can. Covers: [F-RL-TL-04]
    #[test]
    fn a_press_ends_with_its_own_release() {
        let samples = [
            at(100.0, Interaction::Click, Some(1)),
            at(200.0, Interaction::RightClick, Some(2)),
            at(300.0, Interaction::MouseUp, Some(1)),
            at(400.0, Interaction::Click, Some(1)),
            at(900.0, Interaction::Click, Some(1)),
        ];
        let ends: Vec<f64> = presses(&samples, 1000.0)
            .iter()
            .map(|press| press.end_ms)
            .collect();
        assert_eq!(ends, [300.0, 1000.0, 900.0, 1000.0]);
        // A file without buttons: a pulse, and a release that ends any press
        let old = [
            at(100.0, Interaction::Click, None),
            at(500.0, Interaction::Click, None),
            at(600.0, Interaction::MouseUp, None),
        ];
        let ends: Vec<f64> = presses(&old, 1000.0).iter().map(|press| press.end_ms).collect();
        assert_eq!(ends, [100.0, 600.0]);
    }
}
