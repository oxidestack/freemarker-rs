//! `TemplateElement.postParseCleanup(stripWhitespace)`: white-space stripping (`TextBlock`), `#t`/`#lt`/`#rt`
//! trimming, dropping ignorable elements, and collapsing a one-branch `#if` and a one-child `MixedContent`.
//!
//! The algorithm walks the tree in place with parent links (`prevTerminalNode`, `nextTerminalNode`) and sees the
//! elements it already cleaned, so the tree is moved into an arena with those links for the walk, as FreeMarker's
//! elements have them, and moved back afterwards.

use crate::ast::{Element, ElementKind, Loc};
use crate::error::ParseError;

struct Node {
    kind: ElementKind,
    loc: Loc,
    children: Vec<usize>,
    parent: Option<usize>,
    index: usize,
    /// The text of a `TextBlock`, as chars, while it is being cut.
    text: Vec<char>,
}

struct Arena {
    nodes: Vec<Node>,
}

pub(crate) fn post_parse_cleanup(root: Element, strip_whitespace: bool) -> Result<Element, ParseError> {
    let mut arena = Arena { nodes: Vec::new() };
    let root = arena.insert(root, None, 0);
    let root = arena.cleanup(root, strip_whitespace);
    arena.nodes[root].parent = None;
    Ok(arena.extract(root))
}

/// `Character.isWhitespace`.
fn java_is_whitespace(c: char) -> bool {
    match c {
        '\u{9}'..='\u{d}' | '\u{1c}'..='\u{1f}' => true,
        '\u{a0}' | '\u{2007}' | '\u{202f}' => false,
        ' '
        | '\u{1680}'
        | '\u{2000}'..='\u{2006}'
        | '\u{2008}'..='\u{200a}'
        | '\u{2028}'
        | '\u{2029}'
        | '\u{205f}'
        | '\u{3000}' => true,
        _ => false,
    }
}

/// `StringUtil.isTrimmableToEmpty`.
fn trimmable(text: &[char]) -> bool {
    text.iter().all(|&c| c <= ' ')
}

impl Arena {
    fn insert(&mut self, e: Element, parent: Option<usize>, index: usize) -> usize {
        let id = self.nodes.len();
        let text = match &e.kind {
            ElementKind::Text { text, .. } => text.chars().collect(),
            _ => Vec::new(),
        };
        self.nodes.push(Node { kind: e.kind, loc: e.loc, children: Vec::new(), parent, index, text });
        let children: Vec<usize> =
            e.children.into_iter().enumerate().map(|(i, c)| self.insert(c, Some(id), i)).collect();
        self.nodes[id].children = children;
        id
    }

    fn extract(&mut self, id: usize) -> Element {
        let children: Vec<usize> = std::mem::take(&mut self.nodes[id].children);
        let children = children.into_iter().map(|c| self.extract(c)).collect();
        let node = &mut self.nodes[id];
        let mut kind = std::mem::replace(&mut node.kind, ElementKind::Flush);
        if let ElementKind::Text { text, .. } = &mut kind {
            *text = node.text.iter().collect();
        }
        Element { kind, loc: node.loc, children }
    }

    fn cleanup(&mut self, n: usize, strip: bool) -> usize {
        match self.nodes[n].kind {
            ElementKind::Text { .. } => {
                self.text_cleanup(n, strip);
                n
            }
            ElementKind::If if self.nodes[n].children.len() == 1 => {
                let c = self.nodes[n].children[0];
                let end = self.nodes[n].loc;
                self.nodes[c].loc.end_line = end.end_line;
                self.nodes[c].loc.end_column = end.end_column;
                self.cleanup(c, strip)
            }
            ElementKind::MixedContent => {
                self.generic(n, strip);
                if self.nodes[n].children.len() == 1 { self.nodes[n].children[0] } else { n }
            }
            ElementKind::Switch { .. } => {
                self.generic(n, strip);
                let i = self.nodes[n]
                    .children
                    .iter()
                    .position(|&c| matches!(self.nodes[c].kind, ElementKind::Case { .. }))
                    .unwrap_or(self.nodes[n].children.len());
                if let ElementKind::Switch { first_case_index, .. } = &mut self.nodes[n].kind {
                    *first_case_index = i;
                }
                n
            }
            _ => {
                self.generic(n, strip);
                n
            }
        }
    }

    fn generic(&mut self, n: usize, strip: bool) {
        let count = self.nodes[n].children.len();
        for i in 0..count {
            let te = self.nodes[n].children[i];
            let te = self.cleanup(te, strip);
            self.nodes[n].children[i] = te;
            self.nodes[te].parent = Some(n);
            self.nodes[te].index = i;
        }
        let mut i = 0;
        while i < self.nodes[n].children.len() {
            let te = self.nodes[n].children[i];
            if self.is_ignorable(te, strip) {
                self.nodes[n].children.remove(i);
                for j in i..self.nodes[n].children.len() {
                    let c = self.nodes[n].children[j];
                    self.nodes[c].index = j;
                }
            } else {
                i += 1;
            }
        }
    }

    fn is_ignorable(&self, n: usize, strip: bool) -> bool {
        let node = &self.nodes[n];
        match node.kind {
            ElementKind::Text { .. } => {
                if node.text.is_empty() {
                    return true;
                }
                if !strip || !trimmable(&node.text) {
                    return false;
                }
                let at_top = self.is_top_level_text_if_parent_is(node.parent);
                let prev = self.previous_sibling(n);
                let next = self.next_sibling(n);
                ((prev.is_none() && at_top) || self.non_outputting(prev))
                    && ((next.is_none() && at_top) || self.non_outputting(next))
            }
            ElementKind::MixedContent
            | ElementKind::AutoEsc
            | ElementKind::NoAutoEsc
            | ElementKind::OutputFormatBlock { .. }
            | ElementKind::Compress => node.children.is_empty(),
            ElementKind::Trim { .. } => true,
            _ => false,
        }
    }

    fn non_outputting(&self, n: Option<usize>) -> bool {
        n.is_some_and(|n| {
            matches!(
                self.nodes[n].kind,
                ElementKind::Macro { .. }
                    | ElementKind::Assignment { .. }
                    | ElementKind::AssignmentInstruction { .. }
                    | ElementKind::Setting { .. }
                    | ElementKind::Import { .. }
                    | ElementKind::Comment(_)
            )
        })
    }

    fn is_top_level_text_if_parent_is(&self, parent: Option<usize>) -> bool {
        match parent {
            None => true,
            Some(p) => self.nodes[p].parent.is_none() && matches!(self.nodes[p].kind, ElementKind::MixedContent),
        }
    }

    fn previous_sibling(&self, n: usize) -> Option<usize> {
        let p = self.nodes[n].parent?;
        let i = self.nodes[n].index;
        if i > 0 { self.nodes[p].children.get(i - 1).copied() } else { None }
    }

    fn next_sibling(&self, n: usize) -> Option<usize> {
        let p = self.nodes[n].parent?;
        self.nodes[p].children.get(self.nodes[n].index + 1).copied()
    }

    fn is_leaf_for_walk(&self, n: usize) -> bool {
        self.nodes[n].children.is_empty()
            || matches!(self.nodes[n].kind, ElementKind::Macro { .. } | ElementKind::BlockAssignment { .. })
    }

    fn first_leaf(&self, mut n: usize) -> usize {
        while !self.is_leaf_for_walk(n) {
            n = self.nodes[n].children[0];
        }
        n
    }

    fn last_leaf(&self, mut n: usize) -> usize {
        while !self.is_leaf_for_walk(n) {
            n = *self.nodes[n].children.last().unwrap();
        }
        n
    }

    fn prev_terminal_node(&self, n: usize) -> Option<usize> {
        if let Some(prev) = self.previous_sibling(n) {
            return Some(self.last_leaf(prev));
        }
        self.nodes[n].parent.and_then(|p| self.prev_terminal_node(p))
    }

    fn next_terminal_node(&self, n: usize) -> Option<usize> {
        if let Some(next) = self.next_sibling(n) {
            return Some(self.first_leaf(next));
        }
        self.nodes[n].parent.and_then(|p| self.next_terminal_node(p))
    }

    fn heeds_opening_whitespace(&self, n: usize) -> bool {
        match self.nodes[n].kind {
            ElementKind::Text { .. } => {
                if self.is_ignorable(n, true) {
                    return false;
                }
                for &c in self.nodes[n].text.iter().rev() {
                    if c == '\n' || c == '\r' {
                        return false;
                    }
                    if !java_is_whitespace(c) {
                        return true;
                    }
                }
                true
            }
            ElementKind::Interpolation { .. } | ElementKind::NumericalInterpolation { .. } => true,
            _ => false,
        }
    }

    fn heeds_trailing_whitespace(&self, n: usize) -> bool {
        match self.nodes[n].kind {
            ElementKind::Text { .. } => {
                if self.is_ignorable(n, true) {
                    return false;
                }
                for &c in &self.nodes[n].text {
                    if c == '\n' || c == '\r' {
                        return false;
                    }
                    if !java_is_whitespace(c) {
                        return true;
                    }
                }
                true
            }
            ElementKind::Interpolation { .. } | ElementKind::NumericalInterpolation { .. } => true,
            _ => false,
        }
    }

    fn trim(&self, n: usize) -> Option<(bool, bool)> {
        match self.nodes[n].kind {
            ElementKind::Trim { left, right } => Some((left, right)),
            _ => None,
        }
    }

    fn text_cleanup(&mut self, n: usize, strip: bool) {
        if self.nodes[n].text.is_empty() {
            return;
        }
        let deliberate_left_trim = self.deliberate_left_trim(n);
        let deliberate_right_trim = self.deliberate_right_trim(n);
        if !strip || self.nodes[n].text.is_empty() {
            return;
        }
        let parent = self.nodes[n].parent;
        if self.is_top_level_text_if_parent_is(parent) && self.previous_sibling(n).is_none() {
            return;
        }
        let mut trailing = 0;
        let mut opening = 0;
        if !deliberate_left_trim {
            trailing = self.trailing_chars_to_strip(n);
        }
        if !deliberate_right_trim {
            opening = self.opening_chars_to_strip(n);
        }
        if opening == 0 && trailing == 0 {
            return;
        }
        let node = &mut self.nodes[n];
        let len = node.text.len();
        node.text = node.text[opening..len - trailing].to_vec();
        if opening > 0 {
            node.loc.begin_line += 1;
            node.loc.begin_column = 1;
        }
        if trailing > 0 {
            node.loc.end_column = 0;
        }
    }

    fn first_new_line_index(text: &[char]) -> Option<usize> {
        text.iter().position(|&c| c == '\r' || c == '\n')
    }

    fn last_new_line_index(text: &[char]) -> Option<usize> {
        text.iter().rposition(|&c| c == '\r' || c == '\n')
    }

    fn deliberate_left_trim(&mut self, n: usize) -> bool {
        let mut result = false;
        let mut elem = self.next_terminal_node(n);
        while let Some(e) = elem {
            if self.nodes[e].loc.begin_line != self.nodes[n].loc.end_line {
                break;
            }
            if let Some((left, right)) = self.trim(e) {
                if !left && !right {
                    result = true;
                }
                if left {
                    result = true;
                    let text = self.nodes[n].text.clone();
                    let last_nl = Self::last_new_line_index(&text);
                    if last_nl.is_some() || self.nodes[n].loc.begin_column == 1 {
                        let cut = last_nl.map_or(0, |i| i + 1);
                        let first_part = &text[..cut];
                        let last_line = &text[cut..];
                        if trimmable(last_line) {
                            self.nodes[n].text = first_part.to_vec();
                            self.nodes[n].loc.end_column = 0;
                        } else {
                            let i = last_line.iter().take_while(|&&c| java_is_whitespace(c)).count();
                            let mut t = first_part.to_vec();
                            t.extend_from_slice(&last_line[i..]);
                            self.nodes[n].text = t;
                        }
                    }
                }
            }
            elem = self.next_terminal_node(e);
        }
        result
    }

    fn deliberate_right_trim(&mut self, n: usize) -> bool {
        let mut result = false;
        let mut elem = self.prev_terminal_node(n);
        while let Some(e) = elem {
            if self.nodes[e].loc.end_line != self.nodes[n].loc.begin_line {
                break;
            }
            if let Some((left, right)) = self.trim(e) {
                if !left && !right {
                    result = true;
                }
                if right {
                    result = true;
                    let text = self.nodes[n].text.clone();
                    let Some(first_nl) = Self::first_new_line_index(&text) else {
                        return false;
                    };
                    let mut first_line_index = first_nl + 1;
                    if text.len() > first_line_index
                        && text[first_line_index - 1] == '\r'
                        && text[first_line_index] == '\n'
                    {
                        first_line_index += 1;
                    }
                    let mut trailing_part = text[first_line_index..].to_vec();
                    let opening_part = &text[..first_line_index];
                    if trimmable(opening_part) {
                        self.nodes[n].text = trailing_part;
                        self.nodes[n].loc.begin_line += 1;
                        self.nodes[n].loc.begin_column = 1;
                    } else {
                        let mut last_non_ws = opening_part.len() as isize - 1;
                        while last_non_ws >= 0 && java_is_whitespace(text[last_non_ws as usize]) {
                            last_non_ws -= 1;
                        }
                        let printable = text[..(last_non_ws + 1) as usize].to_vec();
                        if trimmable(&trailing_part) {
                            let mut trim_trailing_part = true;
                            let mut te = self.next_terminal_node(n);
                            while let Some(t) = te {
                                if self.nodes[t].loc.begin_line != self.nodes[n].loc.end_line {
                                    break;
                                }
                                if self.heeds_opening_whitespace(t) {
                                    trim_trailing_part = false;
                                }
                                if self.trim(t).is_some_and(|(l, _)| l) {
                                    trim_trailing_part = true;
                                    break;
                                }
                                te = self.next_terminal_node(t);
                            }
                            if trim_trailing_part {
                                trailing_part = Vec::new();
                            }
                        }
                        let mut t = printable;
                        t.extend(trailing_part);
                        self.nodes[n].text = t;
                    }
                }
            }
            elem = self.prev_terminal_node(e);
        }
        result
    }

    fn opening_chars_to_strip(&self, n: usize) -> usize {
        let text = &self.nodes[n].text;
        let nl = Self::first_new_line_index(text);
        if nl.is_none() && self.nodes[n].loc.begin_column != 1 {
            return 0;
        }
        let mut newline_index = nl.map_or(0, |i| i + 1);
        if text.len() > newline_index
            && newline_index > 0
            && text[newline_index - 1] == '\r'
            && text[newline_index] == '\n'
        {
            newline_index += 1;
        }
        if !trimmable(&text[..newline_index]) {
            return 0;
        }
        let mut elem = self.prev_terminal_node(n);
        while let Some(e) = elem {
            if self.nodes[e].loc.end_line != self.nodes[n].loc.begin_line {
                break;
            }
            if self.heeds_opening_whitespace(e) {
                return 0;
            }
            elem = self.prev_terminal_node(e);
        }
        newline_index
    }

    fn trailing_chars_to_strip(&self, n: usize) -> usize {
        let text = &self.nodes[n].text;
        let nl = Self::last_new_line_index(text);
        if nl.is_none() && self.nodes[n].loc.begin_column != 1 {
            return 0;
        }
        let from = nl.map_or(0, |i| i + 1);
        if !trimmable(&text[from..]) {
            return 0;
        }
        let mut elem = self.next_terminal_node(n);
        while let Some(e) = elem {
            if self.nodes[e].loc.begin_line != self.nodes[n].loc.end_line {
                break;
            }
            if self.heeds_trailing_whitespace(e) {
                return 0;
            }
            elem = self.next_terminal_node(e);
        }
        text.len() - from
    }
}
