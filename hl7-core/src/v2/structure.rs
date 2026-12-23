//! Matching a message's segments against an abstract message structure.
//!
//! HL7® sends a flat list of segments and expects the receiver to know that
//! in an `ORU_R01` the third `OBX` belongs to the second `OBR`. The
//! grammars that say so live in the dictionary ([`crate::v2::dictionary::Item`]);
//! this module is the memoized backtracking matcher that applies one to
//! a segment list and reports the nesting it found.
//!
//! Matching is all-or-nothing and never rewrites the message: either the
//! whole segment list fits the grammar, or the caller keeps the flat list
//! it already has. That is deliberate — a partial match would have to guess
//! where an unexpected Z-segment belongs, and a wrong guess is worse than
//! no grouping at all. [`crate::v2::Message::tree`] takes exactly this fallback,
//! and [`crate::v2::Message::validate`] reports the failure as a diagnostic
//! instead of hiding it.

use crate::v2::dictionary::Item;
use std::collections::{HashMap, HashSet};

/// Where one segment, or one group of segments, sits in the matched
/// structure. Segments are named by their index into the list that was
/// matched, so the caller keeps ownership of the segments themselves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Layout {
    /// The segment at this index in the input list.
    Segment(usize),
    /// A group occurrence and what it contains.
    Group {
        /// The group's name from the grammar, e.g. `ORDER_OBSERVATION`.
        name: String,
        /// The group's contents, in order.
        items: Vec<Layout>,
    },
}

impl Layout {
    /// The indices of every segment under this layout, in order.
    pub fn segment_indices(&self, out: &mut Vec<usize>) {
        match self {
            Layout::Segment(index) => out.push(*index),
            Layout::Group { items, .. } => {
                for item in items {
                    item.segment_indices(out);
                }
            }
        }
    }
}

/// Bytecode for an iterative, memoized backtracking match of a grammar tree.
///
/// Running iteratively over a flat instruction slice avoids stack overflow on
/// large messages. Two rules keep the work and the memory proportional to the
/// message (spec §4.5): a [`Op::Split`] is a choice only when the next segment
/// can start both branches ([`First`]), and no branch is tried twice from the
/// same state ([`Visited`]).
enum Op<'a> {
    Segment(&'a str),
    Enter(&'a str),
    Exit,
    Split(usize, usize),
    Jump(usize),
    Accept,
}

enum Event<'a> {
    Segment(usize),
    Enter(&'a str),
    Exit,
}

/// What can come next from one instruction: the segments that can be consumed
/// first, and whether the grammar can end without another.
///
/// It ignores the rule that a group is never left empty, so it can name too
/// much and never too little: a branch it rules out could not have matched.
struct First<'a> {
    names: HashSet<&'a str>,
    accepts: bool,
}

impl<'a> First<'a> {
    fn of(ops: &[Op<'a>], start: usize) -> First<'a> {
        let mut first = First {
            names: HashSet::new(),
            accepts: false,
        };
        let mut seen = HashSet::new();
        let mut pending = vec![start];
        while let Some(pc) = pending.pop() {
            if !seen.insert(pc) {
                continue;
            }
            match ops.get(pc) {
                Some(Op::Segment(name)) => {
                    first.names.insert(name);
                }
                Some(Op::Enter(_) | Op::Exit) => pending.extend(pc.checked_add(1)),
                Some(Op::Split(one, other)) => pending.extend([*one, *other]),
                Some(Op::Jump(target)) => pending.push(*target),
                Some(Op::Accept) => first.accepts = true,
                None => {}
            }
        }
        first
    }

    /// Whether the match can go on from here with `next` still to be read.
    fn allows(&self, next: Option<&&str>) -> bool {
        next.map_or(self.accepts, |name| self.names.contains(name))
    }
}

/// The `(split, position, non_empty)` states already tried, one bit each.
///
/// Every path between two splits is fixed, so remembering the splits is
/// enough to walk nothing twice.
struct Visited {
    /// The row of each split's instruction index.
    rows: HashMap<usize, usize>,
    /// How many states each row holds.
    width: usize,
    bits: Vec<u64>,
}

impl Visited {
    fn new(ops: &[Op<'_>], segments: usize) -> Option<Visited> {
        let splits = (0_usize..).zip(ops);
        let rows: HashMap<usize, usize> = splits
            .filter(|(_, op)| matches!(op, Op::Split(..)))
            .map(|(pc, _)| pc)
            .zip(0_usize..)
            .collect();
        let width = segments.checked_add(1)?.checked_mul(2)?;
        let states = width.checked_mul(rows.len())?;
        Some(Visited {
            rows,
            width,
            bits: vec![0; states.div_ceil(64)],
        })
    }

    /// Record a state; `false` when it was recorded before.
    fn insert(&mut self, pc: usize, pos: usize, non_empty: bool) -> Option<bool> {
        let index = self
            .rows
            .get(&pc)?
            .checked_mul(self.width)?
            .checked_add(pos.checked_mul(2)?)?
            .checked_add(usize::from(non_empty))?;
        let word = self.bits.get_mut(index.checked_div(64)?)?;
        let bit = 1_u64.checked_shl(u32::try_from(index.checked_rem(64)?).ok()?)?;
        let new = *word & bit == 0;
        *word |= bit;
        Some(new)
    }
}

struct Choice {
    pc: usize,
    pos: usize,
    trace_len: usize,
    group_starts: Vec<usize>,
}

/// Arrange `segments` (their names, in message order) into `items`.
///
/// Returns `None` unless every segment is consumed by the grammar, which
/// is what makes an unknown or misplaced segment fall back to a flat
/// reading rather than being silently dropped. Greedy-first with full
/// backtracking so optional or repeating items sharing a leading segment
/// still match valid messages.
#[must_use]
pub fn group(items: &[Item], segments: &[&str]) -> Option<Vec<Layout>> {
    let mut ops = Vec::new();
    compile(items, 0, &mut ops);
    ops.push(Op::Accept);

    let mut visited = Visited::new(&ops, segments.len())?;
    let mut firsts: HashMap<usize, First<'_>> = HashMap::new();
    let mut choices: Vec<Choice> = Vec::new();
    let mut trace: Vec<Event<'_>> = Vec::new();
    let mut group_starts: Vec<usize> = Vec::new();
    let mut pc = 0_usize;
    let mut pos = 0_usize;

    loop {
        let non_empty = group_starts.last().is_none_or(|&start| start < pos);
        // Whether the innermost group holds a segment is all of the stack that
        // matters from here: while it is empty nothing can close before a
        // segment is consumed, and after that every open group is filled.
        match ops.get(pc) {
            Some(Op::Accept) if pos == segments.len() => return build_layout(&trace),
            Some(Op::Segment(expected)) if segments.get(pos) == Some(expected) => {
                trace.push(Event::Segment(pos));
                pos = pos.checked_add(1)?;
                pc = pc.checked_add(1)?;
                continue;
            }
            Some(Op::Enter(name)) => {
                trace.push(Event::Enter(name));
                group_starts.push(pos);
                pc = pc.checked_add(1)?;
                continue;
            }
            Some(Op::Exit) if non_empty => {
                trace.push(Event::Exit);
                group_starts.pop();
                pc = pc.checked_add(1)?;
                continue;
            }
            Some(Op::Split(one, other)) if visited.insert(pc, pos, non_empty)? => {
                let next = segments.get(pos);
                let mut viable = |target: usize| {
                    firsts
                        .entry(target)
                        .or_insert_with(|| First::of(&ops, target))
                        .allows(next)
                };
                match (viable(*one), viable(*other)) {
                    (true, true) => {
                        choices.push(Choice {
                            pc: *other,
                            pos,
                            trace_len: trace.len(),
                            group_starts: group_starts.clone(),
                        });
                        pc = *one;
                        continue;
                    }
                    (true, false) => {
                        pc = *one;
                        continue;
                    }
                    (false, true) => {
                        pc = *other;
                        continue;
                    }
                    (false, false) => {}
                }
            }
            Some(Op::Jump(target)) => {
                pc = *target;
                continue;
            }
            _ => {}
        }
        let choice = choices.pop()?;
        trace.truncate(choice.trace_len);
        group_starts = choice.group_starts;
        pc = choice.pc;
        pos = choice.pos;
    }
}

fn compile<'a>(items: &'a [Item], base: usize, ops: &mut Vec<Op<'a>>) {
    for item in items {
        let start = base.checked_add(ops.len()).unwrap_or(base);
        match (item.required(), item.repeats()) {
            (true, false) => compile_one(item, base, ops),
            (false, false) => {
                let body_start = start.checked_add(1).unwrap_or(start);
                let mut body = Vec::new();
                compile_one(item, body_start, &mut body);
                let after = body_start.checked_add(body.len()).unwrap_or(body_start);
                ops.push(Op::Split(body_start, after));
                ops.extend(body);
            }
            (true, true) => {
                compile_one(item, base, ops);
                let after = base
                    .checked_add(ops.len())
                    .and_then(|n| n.checked_add(1))
                    .unwrap_or(start);
                ops.push(Op::Split(start, after));
            }
            (false, true) => {
                let body_start = start.checked_add(1).unwrap_or(start);
                let mut body = Vec::new();
                compile_one(item, body_start, &mut body);
                body.push(Op::Jump(start));
                let after = body_start.checked_add(body.len()).unwrap_or(body_start);
                ops.push(Op::Split(body_start, after));
                ops.extend(body);
            }
        }
    }
}

fn compile_one<'a>(item: &'a Item, base: usize, ops: &mut Vec<Op<'a>>) {
    match item {
        Item::Segment { name, .. } => ops.push(Op::Segment(name)),
        Item::Group { name, items, .. } => {
            ops.push(Op::Enter(name));
            compile(items, base, ops);
            ops.push(Op::Exit);
        }
    }
}

fn build_layout(trace: &[Event<'_>]) -> Option<Vec<Layout>> {
    let mut stack: Vec<(String, Vec<Layout>)> = Vec::new();
    let mut root: Vec<Layout> = Vec::new();
    for event in trace {
        match *event {
            Event::Segment(index) => {
                let target = stack.last_mut().map_or(&mut root, |(_, items)| items);
                target.push(Layout::Segment(index));
            }
            Event::Enter(name) => stack.push((name.to_string(), Vec::new())),
            Event::Exit => {
                let (name, items) = stack.pop()?;
                let target = stack.last_mut().map_or(&mut root, |(_, kids)| kids);
                target.push(Layout::Group { name, items });
            }
        }
    }
    Some(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v2::Version;

    fn layout(structure: &str, segments: &[&str]) -> Option<Vec<Layout>> {
        let dictionary = Version::V2_5.dictionary().unwrap();
        group(dictionary.structure(structure).unwrap(), segments)
    }

    #[test]
    fn groups_a_message_that_fits() {
        let found = layout("ORU_R01", &["MSH", "PID", "OBR", "OBX", "OBX"]).unwrap();
        assert_eq!(found[0], Layout::Segment(0));
        assert!(
            matches!(&found[1], Layout::Group { name, items } if name == "PATIENT_RESULT" && items.len() == 2)
        );
        // PATIENT wraps the PID; ORDER_OBSERVATION wraps OBR and both OBXs.
        let mut indices = Vec::new();
        found[1].segment_indices(&mut indices);
        assert_eq!(indices, [1, 2, 3, 4]);
    }

    #[test]
    fn repeats_a_group_once_per_occurrence() {
        let found = layout("ORU_R01", &["MSH", "PID", "OBR", "OBX", "OBR", "OBX"]).unwrap();
        // One PATIENT group, then two ORDER_OBSERVATION groups.
        assert!(matches!(&found[1], Layout::Group { items, .. } if items.len() == 3));
    }

    #[test]
    fn refuses_a_message_that_does_not_fit() {
        // A Z-segment the grammar has no place for.
        assert_eq!(layout("ORU_R01", &["MSH", "PID", "OBR", "ZZZ"]), None);
        // A required segment missing.
        assert_eq!(layout("ACK", &["MSH"]), None);
        // Segments in an order the grammar does not allow.
        assert_eq!(layout("ACK", &["MSA", "MSH"]), None);
    }

    #[test]
    fn matches_the_flat_structures_too() {
        let found = layout("ACK", &["MSH", "MSA", "ERR", "ERR"]).unwrap();
        assert_eq!(
            found,
            [
                Layout::Segment(0),
                Layout::Segment(1),
                Layout::Segment(2),
                Layout::Segment(3)
            ]
        );
    }

    #[test]
    fn backtracks_across_shared_first_sets_and_skips_empty_groups() {
        let seg = |name: &str, required: bool, repeats: bool| Item::Segment {
            name: name.to_string(),
            required,
            repeats,
        };
        let grp = |name: &str, required: bool, repeats: bool, items: Vec<Item>| Item::Group {
            name: name.to_string(),
            required,
            repeats,
            items,
        };

        // Shared FIRST set across optional and required groups: [G1(A, B)?, G2(A, C)]
        let shared = vec![
            grp(
                "FIRST",
                false,
                false,
                vec![seg("A", true, false), seg("B", true, false)],
            ),
            grp(
                "SECOND",
                true,
                false,
                vec![seg("A", true, false), seg("C", true, false)],
            ),
        ];
        let found = group(&shared, &["A", "C"]).unwrap();
        assert_eq!(
            found,
            [Layout::Group {
                name: "SECOND".to_string(),
                items: vec![Layout::Segment(0), Layout::Segment(1)],
            }]
        );

        // Repeating segment followed by a required segment of the same name: [A*, A]
        let repeating = vec![seg("A", false, true), seg("A", true, false)];
        assert_eq!(
            group(&repeating, &["A", "A"]),
            Some(vec![Layout::Segment(0), Layout::Segment(1)])
        );

        // All-optional repeating group never loops forever or emits an empty group.
        let nullable = vec![
            grp("OPT", false, true, vec![seg("A", false, false)]),
            seg("B", true, false),
        ];
        assert_eq!(group(&nullable, &["B"]), Some(vec![Layout::Segment(0)]));

        // Overlapping repeating items memoize rejected states without blowup.
        let ambiguous = vec![
            seg("A", false, true),
            seg("A", false, true),
            seg("B", true, false),
        ];
        let many_a = vec!["A"; 40];
        assert_eq!(group(&ambiguous, &many_a), None);

        // Two ways to take every `A`, all of them wrong only at the end:
        // without the memo this is 2^40 paths.
        let nested = vec![
            grp("RUNS", false, true, vec![seg("A", true, true)]),
            seg("B", true, false),
            seg("C", true, false),
        ];
        let mut runs = vec!["A"; 40];
        runs.push("B");
        assert_eq!(group(&nested, &runs), None);
    }

    #[test]
    fn a_long_run_of_one_segment_saves_no_choices_it_cannot_use() {
        // The state kept for a refused message must not grow with a choice
        // per segment: `OBX` cannot start what follows the `OBX` loop.
        let dictionary = Version::V2_5.dictionary().unwrap();
        let items = dictionary.structure("ORU_R01").unwrap();
        let mut segments = vec!["MSH", "PID", "OBR"];
        segments.extend(std::iter::repeat_n("OBX", 50_000));
        assert!(group(items, &segments).is_some());
        segments.push("PID");
        segments.push("PID");
        assert!(group(items, &segments).is_none());
    }

    #[test]
    fn first_sees_through_groups_loops_and_the_end() {
        let ops = [
            Op::Split(1, 5),
            Op::Enter("G"),
            Op::Segment("A"),
            Op::Exit,
            Op::Jump(0),
            Op::Split(6, 7),
            Op::Segment("B"),
            Op::Accept,
        ];
        let first = First::of(&ops, 0);
        assert!(first.allows(Some(&"A")) && first.allows(Some(&"B")) && first.allows(None));
        assert!(!first.allows(Some(&"C")));
        let inside = First::of(&ops, 2);
        assert!(inside.allows(Some(&"A")) && !inside.allows(None));
        assert!(!First::of(&ops, 99).allows(None));
    }

    #[test]
    fn a_state_is_new_once() {
        let mut visited =
            Visited::new(&[Op::Accept, Op::Split(0, 0), Op::Split(0, 0)], 40).unwrap();
        for pc in [1, 2] {
            for pos in 0..=40 {
                for non_empty in [false, true] {
                    assert_eq!(visited.insert(pc, pos, non_empty), Some(true));
                    assert_eq!(visited.insert(pc, pos, non_empty), Some(false));
                }
            }
        }
        assert_eq!(visited.insert(0, 0, false), None);
    }
}
