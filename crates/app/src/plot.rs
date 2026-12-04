//! The plotter: the numbers a program prints, drawn as lines.
//!
//! The rules (which numbers belong to one line, how the value range moves) are ported from
//! `PlotterCanvas` in Thonny 5.0.1's `thonny/shell.py` (MIT, Copyright (c) 2021 Aivar Annamaa);
//! see NOTICE. Unlike Thonny, the plot always shows the newest lines, also while older output is
//! scrolled into view.

/// The width of the plot in lines of output.
pub const STEPS: usize = 30;
/// How many of the newest lines are looked at.
pub const LINES: usize = STEPS + 1;
/// A line with more numbers than this draws only the first ones.
const MAX_SERIES: usize = 100;
/// Block sizes the value axis prefers; four of them cover the range.
const BLOCK_SIZES: [f64; 15] =
    [0.1, 0.25, 0.5, 1.0, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1000.0, 2500.0, 5000.0, 10000.0];
/// No axis gets more guide lines than this.
const MAX_TICKS: usize = 50;
/// Numbers beyond this cannot be drawn without the arithmetic overflowing.
const MAX_VALUE: f64 = 1e300;

/// A line of output split into its text and its numbers. `text` is empty when there is no number,
/// and otherwise one longer than `numbers`.
#[derive(Clone, Debug, Default, PartialEq)]
struct Split {
    text: Vec<String>,
    numbers: Vec<f64>,
}

fn is_word(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || *c == '_')
}

/// Where a number starting at `at` ends, as Thonny's `(?<!\w)[-+]?[0-9]*\.?[0-9]+\b` finds it.
fn number_end(line: &[char], at: usize) -> Option<usize> {
    if at.checked_sub(1).is_some_and(|before| is_word(line.get(before))) {
        return None;
    }
    let digits = |from: usize| line.iter().skip(from).take_while(|c| c.is_ascii_digit()).count();
    let start = at + usize::from(matches!(line.get(at), Some('+' | '-')));
    let whole = digits(start);
    let point = start + whole;
    if line.get(point) == Some(&'.') {
        let fraction = digits(point + 1);
        let end = point + 1 + fraction;
        if fraction > 0 && !is_word(line.get(end)) {
            return Some(end);
        }
    }
    (whole > 0 && !is_word(line.get(point))).then_some(point)
}

fn split(line: &str) -> Split {
    let chars: Vec<char> = line.chars().collect();
    let mut found = Split::default();
    let (mut at, mut text_from) = (0, 0);
    let piece = |from: usize, to: usize| chars.get(from..to).unwrap_or_default().iter().collect::<String>();
    while at < chars.len() {
        let Some(end) = number_end(&chars, at) else {
            at += 1;
            continue;
        };
        match piece(at, end).parse::<f64>() {
            Ok(value) if value.abs() <= MAX_VALUE => found.numbers.push(value),
            _ => return Split::default(),
        }
        found.text.push(piece(text_from, at));
        (at, text_from) = (end, end);
        if found.numbers.len() == MAX_SERIES {
            break;
        }
    }
    if !found.numbers.is_empty() {
        found.text.push(piece(text_from, chars.len()));
    }
    found
}

/// A run of points of one series, from line `start` of those looked at.
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub start: usize,
    pub values: Vec<f64>,
}

/// The runs of the `series`-th number: a line without it, or with other text around its numbers,
/// ends a run. A single point is not a line and is left out.
fn segments(lines: &[Split], series: usize) -> Vec<Segment> {
    let mut found = Vec::new();
    let mut open = Segment { start: 0, values: Vec::new() };
    let mut before: Option<&Vec<String>> = None;
    for (at, line) in lines.iter().enumerate() {
        let value = line.numbers.get(series);
        if value.is_none() || before != Some(&line.text) {
            let done = std::mem::replace(&mut open, Segment { start: at, values: Vec::new() });
            if done.values.len() > 1 {
                found.push(done);
            }
        }
        open.values.extend(value);
        before = Some(&line.text);
    }
    if open.values.len() > 1 {
        found.push(open);
    }
    found
}

/// What the plot shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    /// For each number of a line its runs; empty when there is nothing to draw.
    pub series: Vec<Vec<Segment>>,
    /// The values at the bottom and the top edge.
    pub low: f64,
    pub high: f64,
    /// The values of the guide lines, bottom first, with their captions.
    pub ticks: Vec<(f64, String)>,
    /// The text around the numbers of the newest series: one part more than there are numbers.
    pub legend: Vec<String>,
}

impl Picture {
    /// How far from the left edge a line of output is, as a share of the width.
    pub fn across(position: usize) -> f64 {
        position as f64 / (STEPS - 1) as f64
    }

    /// How far from the top edge a value is, as a share of the height.
    pub fn down(&self, value: f64) -> f64 {
        let height = self.high - self.low;
        if height > 0.0 { (self.high - value) / height } else { 0.5 }
    }
}

/// A tick without the noise of binary fractions: `0.30000000000000004` reads as `0.3`.
fn caption(value: f64) -> String {
    let rounded: f64 = format!("{value:.9e}").parse().unwrap_or(value);
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

/// The range between two block boundaries around `low..high`, and the block size.
fn rounded(low: f64, mut high: f64) -> (f64, f64, f64) {
    if high <= low {
        // Large values do not change when one is added to them.
        high = (low + 1.0).max(low + low.abs() * 1e-9);
    }
    let height = high - low;
    let block = BLOCK_SIZES.iter().copied().find(|size| size * 4.0 >= height).unwrap_or((height / 4.0).floor());
    let up = if high % block != 0.0 { (high / block).ceil() * block } else { high };
    let down = if low % block != 0.0 { (low / block).floor() * block } else { low };
    (down, up, block)
}

/// The plot from one update to the next: the value range only grows while the lines it was made
/// for may still be in view.
#[derive(Clone, Debug, Default)]
pub struct Plot {
    range: Option<(f64, f64, f64)>,
}

impl Plot {
    /// Forgets the value range, so that the next update fits it to what is in view.
    pub fn reset(&mut self) {
        self.range = None;
    }

    /// `lines` are the newest lines of the shell, oldest first; `None` where a line is not output
    /// of the program.
    pub fn update(&mut self, lines: &[Option<String>]) -> Picture {
        let lines: Vec<Split> = lines.iter().map(|line| line.as_deref().map(split).unwrap_or_default()).collect();
        let series: Vec<Vec<Segment>> =
            (0..MAX_SERIES).map(|series| segments(&lines, series)).take_while(|found| !found.is_empty()).collect();
        self.fit(&series);

        // The text of the newest two lines in a row that have the same.
        let legend = lines
            .windows(2)
            .rev()
            .find_map(|pair| match pair {
                [first, second] if !first.text.is_empty() && first.text == second.text => Some(first.text.clone()),
                _ => None,
            })
            .unwrap_or_default();

        let (low, high, block) = self.range.unwrap_or((-1.0, 2.0, 1.0));
        let ticks = (0..MAX_TICKS)
            .map(|step| low + step as f64 * block)
            .take_while(|value| *value <= high + block * 1e-6)
            .map(|value| (value, caption(value)))
            .collect();
        Picture { series, low, high, ticks, legend }
    }

    fn fit(&mut self, series: &[Vec<Segment>]) {
        let Some(first) = series.first() else { return };
        // Once a new block of lines fills most of the width, the old one no longer counts.
        let from = first.iter().rev().map(|segment| segment.start).find(|start| *start < STEPS / 10).unwrap_or(0);
        let shown = series.iter().flatten().filter(|segment| segment.start >= from);
        let values = shown.flat_map(|segment| segment.values.iter().copied());
        let Some((mut low, mut high)) = values.fold(None, |range: Option<(f64, f64)>, value| {
            Some(range.map_or((value, value), |(low, high)| (low.min(value), high.max(value))))
        }) else {
            return;
        };
        if from == 0
            && let Some((old_low, old_high, _)) = self.range
        {
            (low, high) = (low.min(old_low), high.max(old_high));
        }
        self.range = Some(rounded(low, high));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(line: &str) -> Vec<f64> {
        split(line).numbers
    }

    // What Python 3.14 gives for the same lines with Thonny's regular expression.
    #[test]
    fn numbers_are_found_where_thonny_finds_them() {
        assert_eq!(numbers("t=21.5 h=-3 +.5"), [21.5, -3.0, 0.5]);
        assert_eq!(numbers("1, 2;3"), [1.0, 2.0, 3.0]);
        // Part of a word is not a number.
        assert_eq!(numbers("x2 12abc 7_ ü5"), [] as [f64; 0]);
        assert_eq!(numbers("a-5 1.5e3 3. .25"), [5.0, 1.0, 3.0, 0.25]);
        assert_eq!(split("t=1 h=2%").text, ["t=", " h=", "%"]);
        assert_eq!(split("no number"), Split::default());
        assert_eq!(split(&"9".repeat(400)), Split::default());
    }

    fn lines(printed: &[&str]) -> Vec<Option<String>> {
        printed.iter().map(|line| Some((*line).to_owned())).collect()
    }

    #[test]
    fn other_text_or_an_error_ends_a_line_of_the_plot() {
        let mut printed = lines(&["a 1 10", "a 2 20", "b 3", "b 4", "", "b 5"]);
        printed.push(None);
        printed.extend(lines(&["b 6", "b 7"]));
        let picture = Plot::default().update(&printed);
        let starts: Vec<Vec<(usize, Vec<f64>)>> = picture
            .series
            .iter()
            .map(|runs| runs.iter().map(|run| (run.start, run.values.clone())).collect())
            .collect();
        assert_eq!(
            starts,
            [vec![(0, vec![1.0, 2.0]), (2, vec![3.0, 4.0]), (7, vec![6.0, 7.0])], vec![(0, vec![10.0, 20.0])],]
        );
        assert_eq!(picture.legend, ["b ", ""]);
    }

    #[test]
    fn the_range_ends_on_round_values_and_only_grows_while_old_lines_are_in_view() {
        let mut plot = Plot::default();
        let first = plot.update(&lines(&["3", "17"]));
        assert_eq!((first.low, first.high), (0.0, 20.0));
        assert_eq!(
            first.ticks.iter().map(|(_, caption)| caption.as_str()).collect::<Vec<_>>(),
            ["0", "5", "10", "15", "20"]
        );
        // Smaller values that continue from the left edge keep the range.
        let kept = plot.update(&lines(&["4", "5"]));
        assert_eq!((kept.low, kept.high), (0.0, 20.0));
        plot.reset();
        let fitted = plot.update(&lines(&["0.1", "0.3"]));
        assert_eq!((fitted.low, fitted.high), (0.1, 0.30000000000000004));
        assert_eq!(fitted.ticks.last().map(|(_, caption)| caption.as_str()), Some("0.3"));
        assert_eq!(fitted.down(fitted.high), 0.0);
    }

    #[test]
    fn odd_ranges_stay_drawable() {
        for printed in
            [["5", "5"], ["-1", "-1"], ["1000000", "9000000"], ["100000000000000000000", "100000000000000000000"]]
        {
            let picture = Plot::default().update(&lines(&printed));
            assert!(picture.high > picture.low, "{printed:?}: {picture:?}");
            assert!(!picture.ticks.is_empty() && picture.ticks.len() <= MAX_TICKS, "{printed:?}");
            assert!((0.0..=1.0).contains(&picture.down(printed[0].parse().unwrap_or_default())), "{printed:?}");
        }
        let nothing = Plot::default().update(&lines(&["Hello", ""]));
        assert!(nothing.series.is_empty() && nothing.legend.is_empty() && nothing.high > nothing.low);
    }
}
