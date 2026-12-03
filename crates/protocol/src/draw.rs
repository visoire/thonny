//! Turtle graphics as drawing steps. Coordinates are turtle units: the origin is in the middle and
//! y grows upwards. Colours are CSS colour names or `#rrggbb`, already checked by the runtime.

use serde::{Deserialize, Serialize};

/// How a turtle, or a stamp of it, looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TurtleLook {
    pub at: [f64; 2],
    /// Degrees counterclockwise from east.
    pub heading: f64,
    pub color: String,
    pub fill: String,
    /// `arrow`, `classic`, `turtle`, `circle`, `square` or `triangle`.
    pub shape: String,
    /// 1 is the normal size.
    pub size: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Draw {
    Line {
        turtle: u32,
        from: [f64; 2],
        to: [f64; 2],
        color: String,
        width: f64,
    },
    Dot {
        turtle: u32,
        at: [f64; 2],
        size: f64,
        color: String,
    },
    Text {
        turtle: u32,
        at: [f64; 2],
        text: String,
        color: String,
        family: String,
        /// In points, as Python programs give it.
        size: f64,
        bold: bool,
        italic: bool,
        /// `left`, `center` or `right`.
        align: String,
    },
    /// Marks where in the drawing order the area of a later `Fill` belongs.
    FillStart {
        turtle: u32,
        id: u32,
    },
    Fill {
        turtle: u32,
        id: u32,
        points: Vec<[f64; 2]>,
        color: String,
    },
    Stamp {
        turtle: u32,
        look: TurtleLook,
    },
    /// Where a turtle is now.
    Turtle {
        turtle: u32,
        look: TurtleLook,
        visible: bool,
    },
    /// Removes what one turtle drew.
    Clear {
        turtle: u32,
    },
    Background {
        color: String,
    },
    /// An empty screen without turtles.
    Reset,
}
