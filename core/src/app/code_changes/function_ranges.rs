//! The line ranges of the functions in a Rust or Elixir file, found with
//! tree-sitter, so a change inside a function can show the whole of it.
//! A smaller form of Code Reviewer's `analysis/rust.rs` and
//! `analysis/elixir.rs`, which also find calls.
//!
//! A function starts at the doc comments and attributes right above it
//! (`///`, `#[test]`, `@doc`, `@spec`, `@impl`). In Elixir, the clauses
//! of one function that sit together are one range.

use tree_sitter::{Language, Node, Parser};

/// An inclusive range of 1-based line numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRange {
    pub start_line: usize,
    pub end_line: usize,
}

impl LineRange {
    /// Whether the line is in the range.
    pub fn contains(&self, line: usize) -> bool {
        (self.start_line..=self.end_line).contains(&line)
    }
}

/// The languages whose functions can be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceLanguage {
    Rust,
    Elixir,
}

/// Elixir's calls that define a function, and ExUnit's `test`.
const ELIXIR_DEFINITIONS: &[&str] = &[
    "def",
    "defp",
    "defmacro",
    "defmacrop",
    "defguard",
    "defguardp",
    "defdelegate",
    "test",
];
/// Elixir's module attributes that belong to the function below them.
const ELIXIR_ANNOTATIONS: &[&str] = &["doc", "spec", "impl", "deprecated"];

/// The functions of the text, in order, by the language its path's
/// extension names. None for any other language, or text that doesn't
/// parse.
pub fn list(path: &str, text: &str) -> Vec<LineRange> {
    let Some(language) = language_of(path) else {
        return Vec::new();
    };
    let grammar: Language = match language {
        SourceLanguage::Rust => tree_sitter_rust::LANGUAGE.into(),
        SourceLanguage::Elixir => tree_sitter_elixir::LANGUAGE.into(),
    };
    let mut parser = Parser::new();
    if parser.set_language(&grammar).is_err() {
        return Vec::new();
    }
    let Some(tree) = parser.parse(text, None) else {
        return Vec::new();
    };
    let finder = Finder {
        language,
        source: text.as_bytes(),
    };
    let mut ranges = Vec::new();
    finder.visit(tree.root_node(), &mut ranges);
    ranges.sort_by_key(|range| range.start_line);
    ranges
}

fn language_of(path: &str) -> Option<SourceLanguage> {
    match path.rsplit_once('.')?.1 {
        "rs" => Some(SourceLanguage::Rust),
        "ex" | "exs" => Some(SourceLanguage::Elixir),
        _ => None,
    }
}

struct Finder<'a> {
    language: SourceLanguage,
    source: &'a [u8],
}

impl Finder<'_> {
    fn text(&self, node: Node) -> &str {
        node.utf8_text(self.source).unwrap_or("")
    }

    /// Records the functions among the node's children, and looks for
    /// more inside the rest: modules, `impl` blocks, `describe`.
    fn visit(&self, node: Node, ranges: &mut Vec<LineRange>) {
        let mut previous_name: Option<String> = None;
        let mut cursor = node.walk();
        let children: Vec<Node> = node.named_children(&mut cursor).collect();
        for child in children {
            match self.function_name(child) {
                Some(name) => {
                    let range = LineRange {
                        start_line: self.leading_start_row(child) + 1,
                        end_line: child.end_position().row + 1,
                    };
                    let same_function = self.language == SourceLanguage::Elixir
                        && previous_name.as_deref() == Some(name.as_str());
                    match ranges.last_mut() {
                        Some(last) if same_function => last.end_line = range.end_line,
                        _ => ranges.push(range),
                    }
                    previous_name = Some(name);
                }
                None => {
                    if !self.is_leading(child) {
                        previous_name = None;
                    }
                    self.visit(child, ranges);
                }
            }
        }
    }

    /// The function's name when the node defines one: a Rust `fn`, or an
    /// Elixir `def` (and the like) or `test`.
    fn function_name(&self, node: Node) -> Option<String> {
        match self.language {
            SourceLanguage::Rust => (node.kind() == "function_item")
                .then(|| node.child_by_field_name("name"))
                .flatten()
                .map(|name| self.text(name).to_string()),
            SourceLanguage::Elixir => {
                let keyword = self.elixir_call_name(node)?;
                if !ELIXIR_DEFINITIONS.contains(&keyword) {
                    return None;
                }
                let head = find_child(node, "arguments")?.named_child(0)?;
                Some(format!("{keyword} {}", self.elixir_head_name(head)))
            }
        }
    }

    /// The name an Elixir call is made by: `def` in `def go(x) do`.
    fn elixir_call_name(&self, node: Node) -> Option<&str> {
        if node.kind() != "call" {
            return None;
        }
        let target = node.child_by_field_name("target")?;
        (target.kind() == "identifier").then(|| self.text(target))
    }

    /// The function's name in a `def` head, `go` in `go(x) when x > 0`;
    /// a test's description as written.
    fn elixir_head_name(&self, head: Node) -> String {
        let is_guard = head.kind() == "binary_operator"
            && head
                .child_by_field_name("operator")
                .is_some_and(|operator| self.text(operator) == "when");
        let head = match head.child_by_field_name("left") {
            Some(left) if is_guard => left,
            _ => head,
        };
        match head.child_by_field_name("target") {
            Some(target) if head.kind() == "call" => self.text(target).to_string(),
            _ => self.text(head).to_string(),
        }
    }

    /// The row the function starts on: the first of the doc comments and
    /// attributes right above it, else its own.
    fn leading_start_row(&self, function: Node) -> usize {
        let mut start = function;
        while let Some(previous) = start.prev_named_sibling() {
            let touching = previous.end_position().row + 1 >= start.start_position().row;
            if !(self.is_leading(previous) && touching) {
                break;
            }
            start = previous;
        }
        start.start_position().row
    }

    /// A doc comment or attribute, which belongs to the item below it.
    fn is_leading(&self, node: Node) -> bool {
        match self.language {
            SourceLanguage::Rust => match node.kind() {
                "attribute_item" => true,
                "line_comment" | "block_comment" => node.child_by_field_name("outer").is_some(),
                _ => false,
            },
            SourceLanguage::Elixir => {
                let is_attribute = node.kind() == "unary_operator"
                    && node
                        .child_by_field_name("operator")
                        .is_some_and(|operator| self.text(operator) == "@");
                let name = node
                    .child_by_field_name("operand")
                    .and_then(|operand| self.elixir_call_name(operand));
                is_attribute && name.is_some_and(|name| ELIXIR_ANNOTATIONS.contains(&name))
            }
        }
    }
}

fn find_child<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find(|child| child.kind() == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranges(path: &str, text: &str) -> Vec<(usize, usize)> {
        list(path, text)
            .iter()
            .map(|range| (range.start_line, range.end_line))
            .collect()
    }

    #[test]
    fn function_ranges_in_rust_start_at_doc_comments_and_attributes() {
        let text = r#"use std::fmt;

/// Adds one.
#[inline]
pub fn add_one(x: u32) -> u32 {
    x + 1
}

// A plain comment is not the function's.
fn plain() {}

impl Thing {
    pub fn new() -> Self {
        Thing
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert!(true);
    }
}
"#;
        assert_eq!(
            ranges("src/lib.rs", text),
            [(3, 7), (10, 10), (13, 15), (20, 23)]
        );
    }

    #[test]
    fn function_ranges_in_elixir_join_clauses_and_annotations() {
        let text = r#"defmodule Shop.Orders do
  @moduledoc "Orders."

  @doc "The total."
  @spec total(list()) :: integer()
  def total([]), do: 0

  def total([head | rest]) do
    head + total(rest)
  end

  defp helper(x) when x > 0, do: x
end
"#;
        assert_eq!(ranges("lib/orders.ex", text), [(4, 10), (12, 12)]);
    }

    #[test]
    fn function_ranges_in_elixir_tests_are_found_inside_describe() {
        let text = r#"defmodule Shop.OrdersTest do
  use ExUnit.Case

  describe "total" do
    test "is zero when empty" do
      assert Shop.Orders.total([]) == 0
    end

    test "adds" do
      assert Shop.Orders.total([1, 2]) == 3
    end
  end
end
"#;
        assert_eq!(ranges("test/orders_test.exs", text), [(5, 7), (9, 11)]);
    }

    #[test]
    fn function_ranges_are_none_for_other_languages() {
        assert!(list("app.js", "function go() {\n}\n").is_empty());
        assert!(list("Makefile", "all:\n").is_empty());
    }
}
