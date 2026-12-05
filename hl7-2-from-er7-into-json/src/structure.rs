//! HL7 v2.5 abstract message structures (segment groups).
//!
//! This crate's JSON encoding nests segments inside group objects keyed
//! `"ORM_O01.PATIENT"` or `"ORU_R01.ORDER_OBSERVATION"` (the official HL7
//! group names, same keys the sibling `hl7-2-from-er7-into-xml` crate
//! uses as XML element names). This module holds grammars for a handful of
//! common message structures and an iterative, memoized backtracking matcher
//! that arranges a message's segments into those groups. If a message does
//! not fit its grammar exactly (for example it contains Z-segments, or uses
//! a structure not defined here), the caller falls back to a flat segment
//! list under the root object.

use crate::json::Node;
use std::collections::HashSet;

/// One entry in a message-structure grammar: either a bare segment or a
/// named group of items, each carrying whether it is required and whether
/// it may repeat (mirroring the HL7 chapter-2 structure tables).
#[derive(Debug)]
pub enum Item {
    /// A segment: code, required?, repeating?
    Seg(&'static str, bool, bool),
    /// A group: name suffix (appended to the message structure ID, e.g.
    /// `PATIENT` -> `ORM_O01.PATIENT`), required?, repeating?, children.
    Grp(&'static str, bool, bool, &'static [Item]),
}

use Item::{Grp, Seg};

impl Item {
    fn required(&self) -> bool {
        match self {
            Seg(_, req, _) | Grp(_, req, _, _) => *req,
        }
    }

    fn repeating(&self) -> bool {
        match self {
            Seg(_, _, rep) | Grp(_, _, rep, _) => *rep,
        }
    }
}

const ACK: &[Item] = &[
    Seg("MSH", true, false),
    Seg("SFT", false, true),
    Seg("MSA", true, false),
    Seg("ERR", false, true),
];

const ADT_A01: &[Item] = &[
    Seg("MSH", true, false),
    Seg("SFT", false, true),
    Seg("EVN", true, false),
    Seg("PID", true, false),
    Seg("PD1", false, false),
    Seg("ROL", false, true),
    Seg("NK1", false, true),
    Seg("PV1", true, false),
    Seg("PV2", false, false),
    Seg("ROL", false, true),
    Seg("DB1", false, true),
    Seg("OBX", false, true),
    Seg("AL1", false, true),
    Seg("DG1", false, true),
    Seg("DRG", false, false),
    Grp(
        "PROCEDURE",
        false,
        true,
        &[Seg("PR1", true, false), Seg("ROL", false, true)],
    ),
    Seg("GT1", false, true),
    Grp(
        "INSURANCE",
        false,
        true,
        &[
            Seg("IN1", true, false),
            Seg("IN2", false, false),
            Seg("IN3", false, true),
            Seg("ROL", false, true),
        ],
    ),
    Seg("ACC", false, false),
    Seg("UB1", false, false),
    Seg("UB2", false, false),
    Seg("PDA", false, false),
];

const ORM_O01: &[Item] = &[
    Seg("MSH", true, false),
    Seg("NTE", false, true),
    Grp(
        "PATIENT",
        false,
        false,
        &[
            Seg("PID", true, false),
            Seg("PD1", false, false),
            Seg("NTE", false, true),
            Grp(
                "PATIENT_VISIT",
                false,
                false,
                &[Seg("PV1", true, false), Seg("PV2", false, false)],
            ),
            Grp(
                "INSURANCE",
                false,
                true,
                &[
                    Seg("IN1", true, false),
                    Seg("IN2", false, false),
                    Seg("IN3", false, false),
                ],
            ),
            Seg("GT1", false, false),
            Seg("AL1", false, true),
        ],
    ),
    Grp(
        "ORDER",
        true,
        true,
        &[
            Seg("ORC", true, false),
            // The standard allows a choice of detail segments (OBR, RQD,
            // RQ1, RXO, ODS, ODT); OBR is supported here. Messages using
            // the other detail segments render flat.
            Grp(
                "ORDER_DETAIL",
                false,
                false,
                &[
                    Seg("OBR", true, false),
                    Seg("NTE", false, true),
                    Seg("CTD", false, false),
                    Seg("DG1", false, true),
                    Grp(
                        "OBSERVATION",
                        false,
                        true,
                        &[Seg("OBX", true, false), Seg("NTE", false, true)],
                    ),
                ],
            ),
            Seg("FT1", false, true),
            Seg("CTI", false, true),
            Seg("BLG", false, false),
        ],
    ),
];

const ORU_R01: &[Item] = &[
    Seg("MSH", true, false),
    Seg("SFT", false, true),
    Grp(
        "PATIENT_RESULT",
        true,
        true,
        &[
            Grp(
                "PATIENT",
                false,
                false,
                &[
                    Seg("PID", true, false),
                    Seg("PD1", false, false),
                    Seg("NTE", false, true),
                    Seg("NK1", false, true),
                    Grp(
                        "VISIT",
                        false,
                        false,
                        &[Seg("PV1", true, false), Seg("PV2", false, false)],
                    ),
                ],
            ),
            Grp(
                "ORDER_OBSERVATION",
                true,
                true,
                &[
                    Seg("ORC", false, false),
                    Seg("OBR", true, false),
                    Seg("NTE", false, true),
                    Grp(
                        "TIMING_QTY",
                        false,
                        true,
                        &[Seg("TQ1", true, false), Seg("TQ2", false, true)],
                    ),
                    Seg("CTD", false, false),
                    Grp(
                        "OBSERVATION",
                        false,
                        true,
                        &[Seg("OBX", true, false), Seg("NTE", false, true)],
                    ),
                    Seg("FT1", false, true),
                    Seg("CTI", false, true),
                    Grp(
                        "SPECIMEN",
                        false,
                        true,
                        &[Seg("SPM", true, false), Seg("OBX", false, true)],
                    ),
                ],
            ),
        ],
    ),
    Seg("DSC", false, false),
];

/// Grammar for a message structure ID (as derived from MSH-9).
#[must_use]
pub fn structure_for(root: &str) -> Option<&'static [Item]> {
    match root {
        "ACK" => Some(ACK),
        "ADT_A01" => Some(ADT_A01),
        "ORM_O01" => Some(ORM_O01),
        "ORU_R01" => Some(ORU_R01),
        _ => None,
    }
}

/// Bytecode for an iterative, memoized backtracking match of a grammar tree.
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

struct Choice {
    pc: usize,
    pos: usize,
    trace_len: usize,
    group_starts: Vec<usize>,
}

/// Arrange segment nodes into the grammar's groups. Returns `None` when the
/// message does not fit the grammar exactly (caller then renders flat).
///
/// Greedy-first with memoized backtracking so optional or repeating items
/// sharing a leading segment still match valid messages without stack
/// overflow or exponential blowup.
#[must_use]
pub fn group_segments(root: &str, items: &[Item], segs: &[(String, Node)]) -> Option<Vec<Node>> {
    let mut ops = Vec::new();
    compile(items, 0, &mut ops);
    ops.push(Op::Accept);

    let mut visited: HashSet<(usize, usize, bool)> = HashSet::new();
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
        if visited.insert((pc, pos, non_empty)) {
            match ops.get(pc) {
                Some(Op::Accept) if pos == segs.len() => {
                    return build_nodes(root, &trace, segs);
                }
                Some(Op::Segment(expected))
                    if segs.get(pos).is_some_and(|(name, _)| name == expected) =>
                {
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
                Some(Op::Split(first, second)) => {
                    choices.push(Choice {
                        pc: *second,
                        pos,
                        trace_len: trace.len(),
                        group_starts: group_starts.clone(),
                    });
                    pc = *first;
                    continue;
                }
                Some(Op::Jump(target)) => {
                    pc = *target;
                    continue;
                }
                _ => {}
            }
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
        match (item.required(), item.repeating()) {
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
        Seg(name, _, _) => ops.push(Op::Segment(name)),
        Grp(name, _, _, kids) => {
            ops.push(Op::Enter(name));
            compile(kids, base, ops);
            ops.push(Op::Exit);
        }
    }
}

fn build_nodes(root: &str, trace: &[Event<'_>], segs: &[(String, Node)]) -> Option<Vec<Node>> {
    let mut stack: Vec<(String, Vec<Node>)> = Vec::new();
    let mut out: Vec<Node> = Vec::new();
    for event in trace {
        match *event {
            Event::Segment(index) => {
                let (_, node) = segs.get(index)?;
                let target = stack.last_mut().map_or(&mut out, |(_, kids)| kids);
                target.push(node.clone());
            }
            Event::Enter(name) => stack.push((format!("{root}.{name}"), Vec::new())),
            Event::Exit => {
                let (name, kids) = stack.pop()?;
                let mut group = Node::group(name);
                group.kids = kids;
                let target = stack.last_mut().map_or(&mut out, |(_, parent)| parent);
                target.push(group);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg_nodes(names: &[&str]) -> Vec<(String, Node)> {
        names
            .iter()
            .map(|&name| (name.to_string(), Node::leaf(name, "")))
            .collect()
    }

    #[test]
    fn every_bundled_structure_has_a_grammar_and_an_unknown_one_does_not() {
        for id in ["ACK", "ADT_A01", "ORM_O01", "ORU_R01"] {
            assert!(
                structure_for(id).is_some_and(|items| !items.is_empty()),
                "{id}"
            );
        }
        assert!(structure_for("ZZZ_Z01").is_none());
    }

    #[test]
    fn matcher_reports_missing_required_items_and_partly_started_groups() {
        let optional_group = [Grp("EMPTY", false, false, &[Seg("AAA", false, false)])];
        assert!(group_segments("X", &optional_group, &seg_nodes(&["BBB"])).is_none());

        let required = [Seg("AAA", true, false)];
        assert!(group_segments("X", &required, &[]).is_none());

        let partly_started = [Grp(
            "GROUP",
            true,
            false,
            &[Seg("AAA", false, false), Seg("BBB", true, false)],
        )];
        assert!(group_segments("X", &partly_started, &seg_nodes(&["AAA"])).is_none());
    }

    #[test]
    fn backtracks_across_shared_first_sets_and_skips_empty_groups() {
        let shared = [
            Grp(
                "FIRST",
                false,
                false,
                &[Seg("A", true, false), Seg("B", true, false)],
            ),
            Grp(
                "SECOND",
                true,
                false,
                &[Seg("A", true, false), Seg("C", true, false)],
            ),
        ];
        let grouped = group_segments("X", &shared, &seg_nodes(&["A", "C"])).unwrap();
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].name, "X.SECOND");
        assert_eq!(grouped[0].kids.len(), 2);

        let repeating = [Seg("A", false, true), Seg("A", true, false)];
        let matched = group_segments("X", &repeating, &seg_nodes(&["A", "A"])).unwrap();
        assert_eq!(matched.len(), 2);

        let nullable = [
            Grp("OPT", false, true, &[Seg("A", false, false)]),
            Seg("B", true, false),
        ];
        let skipped = group_segments("X", &nullable, &seg_nodes(&["B"])).unwrap();
        assert_eq!(skipped.len(), 1);
        assert_eq!(skipped[0].name, "B");

        let ambiguous = [
            Seg("A", false, true),
            Seg("A", false, true),
            Seg("B", true, false),
        ];
        let many_a = seg_nodes(&["A"; 40]);
        assert!(group_segments("X", &ambiguous, &many_a).is_none());
    }
}

#[cfg(test)]
mod reference_tests {
    use super::*;
    use std::collections::BTreeSet;

    /// What a grammar accepts, computed the slow and obvious way.
    fn ends(items: &[Item], segments: &[&str], from: usize) -> BTreeSet<usize> {
        let mut positions = BTreeSet::from([from]);
        for item in items {
            // One occurrence; a group occurrence must hold a segment.
            let once = |start: usize| match item {
                Seg(name, _, _) => (segments.get(start) == Some(name))
                    .then(|| start.saturating_add(1))
                    .into_iter()
                    .collect::<BTreeSet<_>>(),
                Grp(_, _, _, items) => ends(items, segments, start)
                    .into_iter()
                    .filter(|&end| end > start)
                    .collect(),
            };
            let mut next = BTreeSet::new();
            for &start in &positions {
                let mut reached = once(start);
                if item.repeating() {
                    let mut frontier: Vec<usize> = reached.iter().copied().collect();
                    while let Some(again) = frontier.pop() {
                        for end in once(again) {
                            if reached.insert(end) {
                                frontier.push(end);
                            }
                        }
                    }
                }
                next.extend(reached);
                if !item.required() {
                    next.insert(start);
                }
            }
            positions = next;
        }
        positions
    }

    fn items_over(names: &[&'static str], children: &[&'static [Item]]) -> Vec<&'static Item> {
        let mut items = Vec::new();
        for (required, repeats) in [(false, false), (false, true), (true, false), (true, true)] {
            for name in names {
                items.push(&*Box::leak(Box::new(Seg(name, required, repeats))));
            }
            for body in children {
                items.push(&*Box::leak(Box::new(Grp("G", required, repeats, body))));
            }
        }
        items
    }

    fn copy(item: &Item) -> Item {
        match item {
            Seg(name, required, repeats) => Seg(name, *required, *repeats),
            Grp(name, required, repeats, items) => Grp(name, *required, *repeats, items),
        }
    }

    fn list(items: &[&Item]) -> &'static [Item] {
        Box::leak(items.iter().map(|item| copy(item)).collect())
    }

    fn lists(items: &[&Item]) -> Vec<&'static [Item]> {
        let mut lists: Vec<_> = items.iter().map(|item| list(&[item])).collect();
        for first in items {
            for second in items {
                lists.push(list(&[first, second]));
            }
        }
        lists
    }

    /// How many segments the nodes hold; no group may hold none.
    fn count(nodes: &[Node]) -> usize {
        let mut found = 0_usize;
        for node in nodes {
            let inside = if node.name.starts_with("R.") {
                count(&node.kids)
            } else {
                1
            };
            assert!(inside > 0, "an empty group");
            found = found.saturating_add(inside);
        }
        found
    }

    fn agrees(grammar: &[Item], sequences: &[&[&str]]) {
        for segments in sequences {
            let nodes: Vec<(String, Node)> = segments
                .iter()
                .map(|&name| (name.to_string(), Node::leaf(name, "")))
                .collect();
            let expected = ends(grammar, segments, 0).contains(&segments.len());
            let grouped = group_segments("R", grammar, &nodes);
            assert_eq!(grouped.is_some(), expected, "{segments:?}");
            if let Some(grouped) = grouped {
                assert_eq!(count(&grouped), segments.len());
            }
        }
    }

    #[test]
    fn the_matcher_agrees_with_a_simple_one_on_every_small_grammar() {
        let sequences: [&[&str]; 8] = [
            &[],
            &["A"],
            &["B"],
            &["A", "A"],
            &["A", "B"],
            &["B", "A"],
            &["A", "A", "A"],
            &["A", "B", "A"],
        ];
        // Two names, groups one deep.
        let flat = items_over(&["A", "B"], &[]);
        for second in items_over(&["A", "B"], &lists(&flat)) {
            agrees(list(&[second]), &sequences);
            for first in &flat {
                agrees(list(&[first, second]), &sequences);
            }
        }
        // One name, groups two deep, behind an item that competes for it.
        let leaves = items_over(&["A"], &[]);
        let middle = items_over(&["A"], &lists(&leaves));
        let mut inner = Vec::new();
        for item in &middle {
            inner.push(list(&[item]));
            for leaf in &leaves {
                inner.push(list(&[leaf, item]));
            }
        }
        for deep in items_over(&[], &inner) {
            for first in &leaves {
                agrees(list(&[first, deep]), &sequences);
            }
        }
    }
}
