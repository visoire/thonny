//! What the turtle panel shows, put together from the runtime's drawing steps.

use std::collections::BTreeMap;

use thonny_protocol::{Draw, TurtleLook};

/// The runtime stops earlier; this keeps the page usable whatever arrives.
pub const MAX_SHAPES: usize = 25_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawing {
    /// In drawing order: `Line`, `Dot`, `Text`, `FillStart`, `Fill` and `Stamp`.
    shapes: Vec<Draw>,
    /// The turtles on screen, by their number.
    turtles: BTreeMap<u32, (TurtleLook, bool)>,
    background: Option<String>,
}

fn owner(shape: &Draw) -> Option<u32> {
    match shape {
        Draw::Line { turtle, .. }
        | Draw::Dot { turtle, .. }
        | Draw::Text { turtle, .. }
        | Draw::FillStart { turtle, .. }
        | Draw::Fill { turtle, .. }
        | Draw::Stamp { turtle, .. } => Some(*turtle),
        _ => None,
    }
}

impl Drawing {
    pub fn apply(&mut self, ops: Vec<Draw>) {
        for op in ops {
            match op {
                Draw::Turtle { turtle, look, visible } => {
                    self.turtles.insert(turtle, (look, visible));
                }
                Draw::Clear { turtle } => self.shapes.retain(|shape| owner(shape) != Some(turtle)),
                Draw::Background { color } => self.background = Some(color),
                Draw::Reset => *self = Self::default(),
                // The area goes below the lines that were drawn around it meanwhile.
                Draw::Fill { id, .. } => {
                    let place = self
                        .shapes
                        .iter()
                        .rposition(|shape| matches!(shape, Draw::FillStart { id: of, .. } if *of == id));
                    if let Some(place) = place {
                        self.shapes[place] = op;
                    }
                }
                shape => {
                    if self.shapes.len() < MAX_SHAPES {
                        self.shapes.push(shape);
                    }
                }
            }
        }
    }

    /// `true` when nothing was drawn and no turtle was made: there is no panel to show.
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.turtles.is_empty() && self.background.is_none()
    }

    pub fn shapes(&self) -> &[Draw] {
        &self.shapes
    }

    pub fn background(&self) -> Option<&str> {
        self.background.as_deref()
    }

    pub fn visible_turtles(&self) -> impl Iterator<Item = &TurtleLook> {
        self.turtles.values().filter(|(_, visible)| *visible).map(|(look, _)| look)
    }

    /// The largest distances from the middle, sideways and upwards, that anything reaches.
    pub fn extent(&self) -> [f64; 2] {
        let mut far = [0.0_f64; 2];
        let mut reach = |point: &[f64; 2]| {
            far = [far[0].max(point[0].abs()), far[1].max(point[1].abs())];
        };
        for shape in &self.shapes {
            match shape {
                Draw::Line { from, to, .. } => {
                    reach(from);
                    reach(to);
                }
                Draw::Dot { at, .. } | Draw::Text { at, .. } => reach(at),
                Draw::Fill { points, .. } => points.iter().for_each(&mut reach),
                Draw::Stamp { look, .. } => reach(&look.at),
                _ => {}
            }
        }
        self.visible_turtles().for_each(|look| reach(&look.at));
        far
    }

    /// Screen pixels per turtle unit: 1, or less so that everything fits into the half sizes.
    pub fn scale(&self, half_width: f64, half_height: f64) -> f64 {
        let [x, y] = self.extent();
        let fit = |half: f64, far: f64| if far > half && half > 0.0 { half / far } else { 1.0 };
        fit(half_width, x).min(fit(half_height, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(turtle: u32, to: [f64; 2]) -> Draw {
        Draw::Line { turtle, from: [0.0, 0.0], to, color: "red".into(), width: 1.0 }
    }

    #[test]
    fn a_fill_takes_the_place_where_it_began() {
        let mut drawing = Drawing::default();
        let fill = Draw::Fill { turtle: 0, id: 7, points: vec![[0.0, 0.0]], color: "blue".into() };
        drawing.apply(vec![Draw::FillStart { turtle: 0, id: 7 }, line(0, [1.0, 0.0]), fill.clone()]);
        assert_eq!(drawing.shapes(), [fill, line(0, [1.0, 0.0])]);
    }

    #[test]
    fn clearing_removes_one_turtles_shapes_and_reset_everything() {
        let mut drawing = Drawing::default();
        drawing.apply(vec![line(0, [1.0, 0.0]), line(1, [2.0, 0.0]), Draw::Clear { turtle: 0 }]);
        assert_eq!(drawing.shapes(), [line(1, [2.0, 0.0])]);
        assert!(!drawing.is_empty());
        drawing.apply(vec![Draw::Reset]);
        assert!(drawing.is_empty());
    }

    #[test]
    fn large_drawings_are_shrunk_and_small_ones_are_not_enlarged() {
        let mut drawing = Drawing::default();
        drawing.apply(vec![line(0, [50.0, -400.0])]);
        assert!((drawing.scale(100.0, 100.0) - 0.25).abs() < 1e-9);
        assert!((drawing.scale(1000.0, 1000.0) - 1.0).abs() < 1e-9);
    }
}
