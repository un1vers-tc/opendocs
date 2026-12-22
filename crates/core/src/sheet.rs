//! The «easy mode» actions of the spreadsheet (src/features/hoja): add a
//! line, take one out and add up a column, for people who do not write
//! formulas. The sheet is what the user typed, by address (`B3`); each action
//! returns only the cells that change, so the screen can undo them.
//!
//! Formulas are in Spanish, as the sheet keeps them (`=SUMA(B2:B5)`).

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Largest sheet, the same as in src/features/hoja/ohoja.ts.
pub const MAX_ROWS: u32 = 1000;
pub const MAX_COLS: u32 = 52;
const BROKEN: &str = "#¡REF!";

type At = (u32, u32);

/// What the user typed and the formats, by address.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Sheet {
    #[serde(default)]
    pub cells: BTreeMap<String, String>,
    #[serde(default)]
    pub formats: BTreeMap<String, String>,
}

/// New content and format of a cell ("" and "auto": empty and none).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub row: u32,
    pub col: u32,
    pub raw: String,
    pub format: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Edit {
    pub changes: Vec<Change>,
    /// Cell to go to afterwards.
    pub row: u32,
    pub col: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Cell {
    raw: String,
    format: String,
}

/// The sheet by position; cells with neither content nor format are absent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Grid(BTreeMap<At, Cell>);

/// `B3` → (2, 1).
fn parse_name(name: &str) -> Option<At> {
    let letters = name.chars().take_while(char::is_ascii_alphabetic).count();
    let (letters, digits) = name.split_at(letters);
    if letters.is_empty() || letters.len() > 3 || digits.starts_with('0') {
        return None;
    }
    let row: u32 = digits.parse().ok()?;
    let col = letters.bytes().fold(0u32, |col, b| {
        col * 26 + u32::from(b.to_ascii_uppercase() - b'A') + 1
    });
    Some((row.checked_sub(1)?, col - 1))
}

fn column_name(col: u32) -> String {
    let mut name = String::new();
    let mut n = col + 1;
    while n > 0 {
        let digit = u8::try_from((n - 1) % 26).unwrap_or(0);
        name.insert(0, char::from(b'A' + digit));
        n = (n - 1) / 26;
    }
    name
}

/// A reference as written, with its `$` marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ref {
    row: u32,
    col: u32,
    fixed_row: bool,
    fixed_col: bool,
}

impl Ref {
    fn text(self) -> String {
        format!(
            "{}{}{}{}",
            if self.fixed_col { "$" } else { "" },
            column_name(self.col),
            if self.fixed_row { "$" } else { "" },
            self.row + 1
        )
    }
}

/// The reference at the start of `text` and its length, if there is one.
fn read_ref(text: &str) -> Option<(Ref, usize)> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let fixed_col = bytes.first() == Some(&b'$');
    i += usize::from(fixed_col);
    let letters = i;
    while bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
        i += 1;
    }
    let name = &text[letters..i];
    let fixed_row = bytes.get(i) == Some(&b'$');
    i += usize::from(fixed_row);
    let digits = i;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let (row, col) = parse_name(&format!("{name}{}", &text[digits..i]))?;
    // `LOG10(`, `A1B`, `B2_x` are names, not cells.
    let next = text[i..].chars().next();
    if next.is_some_and(|c| c.is_alphanumeric() || "_.(".contains(c)) {
        return None;
    }
    Some((
        Ref {
            row,
            col,
            fixed_row,
            fixed_col,
        },
        i,
    ))
}

/// Rewrites every reference of a formula outside quotes. `change` gets a cell
/// (`None` as the second) or a range, and returns what to write instead.
fn map_refs(formula: &str, mut change: impl FnMut(Ref, Option<Ref>) -> String) -> String {
    let mut out = String::with_capacity(formula.len() + 8);
    let mut quote: Option<char> = None;
    let mut before = ' ';
    let mut rest = formula;
    while let Some(c) = rest.chars().next() {
        let starts = quote.is_none()
            && (c == '$' || c.is_ascii_alphabetic())
            && !(before.is_alphanumeric() || "_.$".contains(before));
        if let Some((first, used)) = starts.then(|| read_ref(rest)).flatten() {
            let second = rest[used..].strip_prefix(':').and_then(read_ref);
            out.push_str(&change(first, second.map(|(r, _)| r)));
            let total = used + second.map_or(0, |(_, n)| n + 1);
            rest = &rest[total..];
            before = '0';
            continue;
        }
        match quote {
            Some(q) if q == c => quote = None,
            None if c == '"' || c == '\'' => quote = Some(c),
            _ => {}
        }
        out.push(c);
        before = c;
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// `=SUMA(B2:B5)` alone, down one column: the rows it adds up.
fn vertical_sum(raw: &str, col: u32) -> Option<(u32, u32)> {
    let inner = raw
        .trim()
        .to_uppercase()
        .strip_prefix("=SUMA(")?
        .strip_suffix(')')?
        .trim()
        .to_owned();
    let (first, used) = read_ref(&inner)?;
    let (last, end) = read_ref(inner[used..].strip_prefix(':')?)?;
    (used + 1 + end == inner.len() && first.col == col && last.col == col && first.row <= last.row)
        .then_some((first.row, last.row))
}

/// «12,5», «1.234,50 €», «15 %»: a number typed the usual way.
fn is_number(raw: &str) -> bool {
    let text: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let text = text.trim_end_matches(['€', '%']);
    let text = text.trim_start_matches(['-', '+', '−']);
    text.chars().any(|c| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

/// A column added up: where the total is and the rows it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Total {
    row: u32,
    col: u32,
    top: u32,
    bottom: u32,
}

impl Grid {
    fn new(sheet: &Sheet) -> Result<Grid> {
        let mut grid = BTreeMap::<At, Cell>::new();
        for (name, raw) in &sheet.cells {
            grid.entry(position(name)?).or_default().raw.clone_from(raw);
        }
        for (name, format) in &sheet.formats {
            if format != "auto" {
                let cell = grid.entry(position(name)?).or_default();
                cell.format.clone_from(format);
            }
        }
        grid.retain(|_, cell| !cell.raw.is_empty() || !cell.format.is_empty());
        Ok(Grid(grid))
    }

    fn raw(&self, row: u32, col: u32) -> &str {
        self.0.get(&(row, col)).map_or("", |cell| &cell.raw)
    }

    /// Cells of `row` with something typed in them.
    fn typed(&self, row: u32) -> impl Iterator<Item = (u32, &str)> {
        self.0
            .range((row, 0)..=(row, u32::MAX))
            .filter(|(_, cell)| !cell.raw.is_empty())
            .map(|(&(_, col), cell)| (col, cell.raw.as_str()))
    }

    fn last_row(&self) -> Option<u32> {
        self.0
            .iter()
            .filter(|(_, cell)| !cell.raw.is_empty())
            .map(|(&(row, _), _)| row)
            .max()
    }

    /// Every column total, top to bottom.
    fn totals(&self) -> Vec<Total> {
        self.0
            .iter()
            .filter_map(|(&(row, col), cell)| {
                let (top, bottom) = vertical_sum(&cell.raw, col)?;
                (bottom < row).then_some(Total {
                    row,
                    col,
                    top,
                    bottom,
                })
            })
            .collect()
    }

    /// The total of the list `row` is in, or else the first of the sheet.
    fn total_for(&self, row: u32) -> Option<Total> {
        let totals = self.totals();
        totals
            .iter()
            .find(|t| (t.top.saturating_sub(1)..=t.row).contains(&row))
            .or_else(|| totals.first())
            .copied()
    }

    /// First column used in these rows (where a line starts).
    fn first_col(&self, rows: std::ops::RangeInclusive<u32>) -> u32 {
        rows.filter_map(|row| self.typed(row).next().map(|(col, _)| col))
            .min()
            .unwrap_or(0)
    }

    /// Opens an empty row at `at`: what is there goes down one, formulas follow
    /// their cells, and the totals below that ended just above take it in.
    fn insert_row(&self, at: u32) -> Result<Grid> {
        if self.last_row().is_some_and(|last| last + 1 >= MAX_ROWS) {
            return Err(Error::Rule("sheet_full"));
        }
        let down = |r: Ref| Ref {
            row: r.row + u32::from(r.row >= at),
            ..r
        };
        let mut grid = Grid::default();
        for (&(row, col), cell) in &self.0 {
            let raw = if cell.raw.starts_with('=') {
                map_refs(&cell.raw, |a, b| match b {
                    None => down(a).text(),
                    Some(b) => {
                        let mut end = down(b);
                        if row >= at && b.row + 1 == at && a.row <= b.row {
                            end.row += 1;
                        }
                        format!("{}:{}", down(a).text(), end.text())
                    }
                })
            } else {
                cell.raw.clone()
            };
            let format = cell.format.clone();
            grid.0
                .insert((row + u32::from(row >= at), col), Cell { raw, format });
        }
        Ok(grid)
    }

    /// Takes row `at` out: what is below goes up one and formulas follow.
    fn remove_row(&self, at: u32) -> Grid {
        let up = |r: Ref| Ref {
            row: r.row - u32::from(r.row > at),
            ..r
        };
        let mut grid = Grid::default();
        for (&(row, col), cell) in &self.0 {
            if row == at {
                continue;
            }
            let raw = if cell.raw.starts_with('=') {
                map_refs(&cell.raw, |a, b| match b {
                    None if a.row == at => BROKEN.to_owned(),
                    None => up(a).text(),
                    Some(b) if a.row == at && b.row == at => BROKEN.to_owned(),
                    Some(b) => {
                        let end = Ref {
                            row: b.row - u32::from(b.row >= at),
                            ..b
                        };
                        format!("{}:{}", up(a).text(), end.text())
                    }
                })
            } else {
                cell.raw.clone()
            };
            let format = cell.format.clone();
            grid.0
                .insert((row - u32::from(row > at), col), Cell { raw, format });
        }
        grid
    }

    /// Gives row `to` the formulas and formats of the row above it.
    fn follow_row_above(&mut self, to: u32) {
        let Some(from) = to.checked_sub(1) else {
            return;
        };
        let above: Vec<(u32, Cell)> = self
            .0
            .range((from, 0)..=(from, u32::MAX))
            .map(|(&(_, col), cell)| (col, cell.clone()))
            .collect();
        for (col, cell) in above {
            if self.0.contains_key(&(to, col)) {
                continue;
            }
            let formula = cell.raw.starts_with('=') && vertical_sum(&cell.raw, col).is_none();
            let raw = if formula {
                map_refs(&cell.raw, |a, b| {
                    let next = |r: Ref| Ref {
                        row: r.row + u32::from(!r.fixed_row),
                        ..r
                    };
                    match b {
                        None => next(a).text(),
                        Some(b) => format!("{}:{}", next(a).text(), next(b).text()),
                    }
                })
            } else {
                String::new()
            };
            if formula || !cell.format.is_empty() {
                let format = cell.format;
                self.0.insert((to, col), Cell { raw, format });
            }
        }
    }

    /// The cells that differ from `before`, and where to go.
    fn edit(&self, before: &Grid, row: u32, col: u32) -> Edit {
        let empty = Cell::default();
        let keys: BTreeSet<At> = self.0.keys().chain(before.0.keys()).copied().collect();
        let changes = keys
            .into_iter()
            .filter_map(|at| {
                let now = self.0.get(&at).unwrap_or(&empty);
                (now != before.0.get(&at).unwrap_or(&empty)).then(|| Change {
                    row: at.0,
                    col: at.1,
                    raw: now.raw.clone(),
                    format: if now.format.is_empty() {
                        "auto".to_owned()
                    } else {
                        now.format.clone()
                    },
                })
            })
            .collect();
        Edit { changes, row, col }
    }
}

fn position(name: &str) -> Result<At> {
    parse_name(name)
        .filter(|&(row, col)| row < MAX_ROWS && col < MAX_COLS)
        .ok_or(Error::Rule("odoc_invalid"))
}

/// The next empty line of the list `row` is in. If the list has a total and
/// is full, a line is opened above the total, which takes it in.
pub fn add_line(sheet: &Sheet, row: u32) -> Result<Edit> {
    let before = Grid::new(sheet)?;
    if let Some(total) = before.total_for(row) {
        let start = before.first_col(total.top.saturating_sub(1)..=total.bottom);
        // Only formulas or nothing: a line waiting to be filled.
        let blank = (total.top..=total.bottom)
            .find(|&r| before.typed(r).all(|(_, raw)| raw.starts_with('=')));
        if let Some(blank) = blank {
            return Ok(before.edit(&before, blank, start));
        }
        let at = total.bottom + 1;
        let mut after = before.insert_row(at)?;
        after.follow_row_above(at);
        return Ok(after.edit(&before, at, start));
    }
    let filled = (0..=before.last_row().unwrap_or(0))
        .rev()
        .find(|&r| before.typed(r).any(|(_, raw)| !raw.starts_with('=')));
    let at = filled.map_or(0, |last| last + 1);
    if at >= MAX_ROWS {
        return Err(Error::Rule("sheet_full"));
    }
    let start = before.first_col(0..=filled.unwrap_or(0));
    let mut after = before.clone();
    // Under the titles there is nothing to repeat.
    if filled.is_some_and(|last| before.typed(last).any(|(_, raw)| is_number(raw))) {
        after.follow_row_above(at);
    }
    Ok(after.edit(&before, at, start))
}

/// Takes the line `row` out of its list. The titles and the total stay, and so
/// does the last line of a list with a total (it is only emptied).
pub fn remove_line(sheet: &Sheet, row: u32, col: u32) -> Result<Edit> {
    let before = Grid::new(sheet)?;
    let totals = before.totals();
    if totals.iter().any(|t| t.row == row) {
        return Err(Error::Rule("sheet_total_row"));
    }
    if totals.iter().any(|t| t.top == row + 1) && before.typed(row).next().is_some() {
        return Err(Error::Rule("sheet_title_row"));
    }
    if before.last_row().is_none_or(|last| row > last) {
        return Err(Error::Rule("sheet_nothing_there"));
    }
    if totals.iter().any(|t| t.top == row && t.bottom == row) {
        let mut after = before.clone();
        after.0.retain(|&(r, _), cell| {
            if r == row && !cell.raw.starts_with('=') {
                cell.raw.clear();
            }
            !cell.raw.is_empty() || !cell.format.is_empty()
        });
        return Ok(after.edit(&before, row, col));
    }
    Ok(before.remove_row(row).edit(&before, row, col))
}

/// Adds up the numbers of the selected block, column by column, or those next
/// to the only cell selected. The total goes below, with «Total» at the start
/// of its line. A column already added up is not added up again.
pub fn add_up(sheet: &Sheet, top: u32, left: u32, bottom: u32, right: u32) -> Result<Edit> {
    let before = Grid::new(sheet)?;
    let mut after = before.clone();
    let mut go: Option<At> = None;
    let one = (top, left) == (bottom, right);
    for col in left..=right.min(MAX_COLS - 1) {
        let counts = |row: u32| {
            let raw = before.raw(row, col);
            is_number(raw) || (raw.starts_with('=') && vertical_sum(raw, col).is_none())
        };
        let run = if one {
            run_near(top, &counts, before.last_row().unwrap_or(0))
        } else {
            let mut rows = (top..=bottom.min(MAX_ROWS - 1)).filter(|&row| counts(row));
            rows.next()
                .map(|first| (first, rows.next_back().unwrap_or(first)))
        };
        let Some((first, last)) = run else { continue };
        let known = before
            .totals()
            .into_iter()
            .find(|t| t.col == col && t.top <= first && t.bottom >= last);
        if let Some(known) = known {
            go.get_or_insert((known.row, col));
            continue;
        }
        // An empty cell chosen under the numbers is where the total is wanted.
        let at = if one && top > last && before.raw(top, col).is_empty() {
            top
        } else {
            last + 1
        };
        if at >= MAX_ROWS || !before.raw(at, col).is_empty() {
            return Err(Error::Rule("sheet_no_room"));
        }
        let format = before
            .0
            .get(&(last, col))
            .map(|cell| match cell.format.as_str() {
                "" if cell.raw.contains('€') => "currency".to_owned(),
                format => format.to_owned(),
            })
            .unwrap_or_default();
        let letter = column_name(col);
        let raw = format!("=SUMA({letter}{}:{letter}{at})", first + 1);
        after.0.insert((at, col), Cell { raw, format });
        let label = before.typed(first).next().map(|(label, _)| label);
        if let Some(label) = label.filter(|&l| l < col && !is_number(before.raw(first, l))) {
            let cell = after.0.entry((at, label)).or_default();
            if cell.raw.is_empty() {
                cell.raw = "Total".to_owned();
            }
        }
        go.get_or_insert((at, col));
    }
    let (row, col) = go.ok_or(Error::Rule("sheet_nothing_to_add"))?;
    Ok(after.edit(&before, row, col))
}

/// The numbers one after another next to `row`: around it, just above it, or
/// below it when it is a title.
fn run_near(row: u32, counts: &impl Fn(u32) -> bool, last: u32) -> Option<(u32, u32)> {
    let inside = if counts(row) {
        row
    } else if let Some(above) = (0..row).rev().find(|&r| counts(r)) {
        above
    } else {
        (row..=last).find(|&r| counts(r))?
    };
    let mut first = inside;
    while first > 0 && counts(first - 1) {
        first -= 1;
    }
    let mut end = inside;
    while counts(end + 1) {
        end += 1;
    }
    Some((first, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(cells: &[(&str, &str)], formats: &[(&str, &str)]) -> Sheet {
        let map = |list: &[(&str, &str)]| {
            list.iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()
        };
        Sheet {
            cells: map(cells),
            formats: map(formats),
        }
    }

    /// The sheet after an action, by address, without empty cells.
    fn apply(before: &Sheet, edit: &Edit) -> BTreeMap<String, String> {
        let mut cells = before.cells.clone();
        for c in &edit.changes {
            cells.insert(
                format!("{}{}", column_name(c.col), c.row + 1),
                c.raw.clone(),
            );
        }
        cells.retain(|_, raw| !raw.is_empty());
        cells
    }

    fn expenses() -> Sheet {
        sheet(
            &[
                ("A1", "Concepto"),
                ("B1", "Importe"),
                ("A2", "Placas"),
                ("B2", "45,90"),
                ("A3", "Tornillos"),
                ("B3", "20"),
                ("A4", "Total"),
                ("B4", "=SUMA(B2:B3)"),
                ("A6", "La mitad"),
                ("B6", "=B4/2"),
            ],
            &[("B3", "currency"), ("B4", "currency")],
        )
    }

    #[test]
    fn a_new_line_goes_above_the_total_and_is_added_up() {
        let before = expenses();
        let edit = add_line(&before, 1).unwrap();
        assert_eq!((edit.row, edit.col), (3, 0));
        let after = apply(&before, &edit);
        assert_eq!(after["A5"], "Total");
        assert_eq!(after["B5"], "=SUMA(B2:B4)");
        assert_eq!(after["B7"], "=B5/2");
        assert!(!after.contains_key("A4"));
        // The new line has the format of the one above.
        assert!(edit
            .changes
            .iter()
            .any(|c| (c.row, c.col, c.format.as_str()) == (3, 1, "currency")));

        // While that line is empty no other is opened.
        let mut open = before.clone();
        open.cells = after;
        let again = add_line(&open, 1).unwrap();
        assert_eq!((again.changes.len(), again.row), (0, 3));
    }

    #[test]
    fn a_new_line_repeats_the_sums_of_the_line_above() {
        let before = sheet(
            &[
                ("A1", "Material"),
                ("B1", "Cantidad"),
                ("C1", "Precio"),
                ("D1", "Importe"),
                ("A2", "Placa"),
                ("B2", "10"),
                ("C2", "5"),
                ("D2", "=SI(B2=\"\";\"\";B2*C2*$F$1)"),
                ("D3", "=SUMA(D2:D2)"),
            ],
            &[],
        );
        let after = apply(&before, &add_line(&before, 0).unwrap());
        assert_eq!(after["D3"], "=SI(B3=\"\";\"\";B3*C3*$F$1)");
        assert_eq!(after["D4"], "=SUMA(D2:D3)");
    }

    #[test]
    fn a_list_without_total_goes_on_below() {
        let before = sheet(&[("B2", "Leche"), ("B3", "Pan")], &[]);
        let edit = add_line(&before, 0).unwrap();
        assert_eq!((edit.changes.len(), edit.row, edit.col), (0, 3, 1));
        assert_eq!(add_line(&Sheet::default(), 5).unwrap().row, 0);
    }

    #[test]
    fn taking_a_line_out_keeps_titles_and_total() {
        let before = expenses();
        let after = apply(&before, &remove_line(&before, 1, 0).unwrap());
        assert_eq!(after["A2"], "Tornillos");
        assert_eq!(after["B3"], "=SUMA(B2:B2)");
        assert_eq!(after["B5"], "=B3/2");
        let rule = |row| match remove_line(&before, row, 0) {
            Err(Error::Rule(code)) => code,
            other => panic!("{other:?}"),
        };
        assert_eq!(rule(0), "sheet_title_row");
        assert_eq!(rule(3), "sheet_total_row");
        assert_eq!(rule(40), "sheet_nothing_there");

        // The only line left is emptied, so the total still works.
        let last = Sheet {
            cells: after,
            formats: BTreeMap::new(),
        };
        let emptied = apply(&last, &remove_line(&last, 1, 0).unwrap());
        assert_eq!(emptied["B3"], "=SUMA(B2:B2)");
        assert!(!emptied.contains_key("A2"));
    }

    #[test]
    fn adds_up_the_numbers_next_to_the_cell() {
        let mut before = sheet(
            &[
                ("A1", "Concepto"),
                ("B1", "Importe"),
                ("A2", "Placas"),
                ("B2", "45,90 €"),
                ("A3", "Cinta"),
                ("B3", "1.200,5 €"),
            ],
            &[],
        );
        // From the title, a number, or the cell below: the same total.
        for row in [0, 1, 2, 3] {
            let edit = add_up(&before, row, 1, row, 1).unwrap();
            let after = apply(&before, &edit);
            assert_eq!(after["B4"], "=SUMA(B2:B3)", "from row {row}");
            assert_eq!(after["A4"], "Total");
            assert_eq!((edit.row, edit.col), (3, 1));
            assert!(edit.changes.iter().any(|c| c.format == "currency"));
        }
        // Already added up: only goes there.
        before.cells = apply(&before, &add_up(&before, 1, 1, 1, 1).unwrap());
        let again = add_up(&before, 1, 1, 1, 1).unwrap();
        assert_eq!((again.changes.len(), again.row), (0, 3));
        // Words cannot be added up.
        assert!(matches!(
            add_up(&before, 1, 0, 1, 0),
            Err(Error::Rule("sheet_nothing_to_add"))
        ));
    }

    #[test]
    fn adds_up_a_block_column_by_column() {
        let before = sheet(
            &[
                ("A1", "Lunes"),
                ("B1", "1"),
                ("C1", "2"),
                ("B2", "3"),
                ("C2", "4"),
            ],
            &[],
        );
        let after = apply(&before, &add_up(&before, 0, 0, 1, 2).unwrap());
        assert_eq!(
            (after["B3"].as_str(), after["C3"].as_str()),
            ("=SUMA(B1:B2)", "=SUMA(C1:C2)")
        );
        assert_eq!(after["A3"], "Total");
    }

    #[test]
    fn references_are_told_from_names_and_text() {
        let up = |r: Ref| {
            Ref {
                row: r.row + 1,
                ..r
            }
            .text()
        };
        let shift = |f: &str| {
            map_refs(f, |a, b| match b {
                None => up(a),
                Some(b) => format!("{}:{}", up(a), up(b)),
            })
        };
        assert_eq!(shift("=LOG10(A1)+\"B2\"&$C$3"), "=LOG10(A2)+\"B2\"&$C$4");
        assert_eq!(shift("=SUMA(b2:B5;AA10)"), "=SUMA(B3:B6;AA11)");
        assert_eq!(shift("=x.A1+A1B+añoA1"), "=x.A1+A1B+añoA1");
        assert_eq!(parse_name("AZ1000"), Some((999, 51)));
        assert_eq!(column_name(51), "AZ");
    }

    #[test]
    fn a_full_sheet_is_said() {
        let before = sheet(&[("A999", "1"), ("A1000", "=SUMA(A999:A999)")], &[]);
        assert!(matches!(
            add_line(&before, 998),
            Err(Error::Rule("sheet_full"))
        ));
        assert!(add_line(&sheet(&[("A1001", "1")], &[]), 0).is_err());
    }
}
