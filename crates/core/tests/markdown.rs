//! The bit of Markdown a plan uses, read into blocks a bubble can style.

use clawd_core::markdown::{Block, Span, parse};

fn plain(text: &str) -> Span {
    Span {
        text: text.into(),
        ..Span::default()
    }
}

#[test]
fn headings_lists_and_code() {
    let text = "# Plan: update `a.txt`\n\n## Context\nThis plan is small\nand harmless.\n\n1. Add a line to `/tmp/x`:\n   ```\n   oi\n   tchau\n   ```\n2. Check it\n   - nested **step**\n\n---\n> quoted\n";
    let blocks = parse(text);
    assert_eq!(
        blocks,
        vec![
            Block::Heading {
                level: 1,
                spans: vec![
                    plain("Plan: update "),
                    Span {
                        code: true,
                        ..plain("a.txt")
                    },
                ],
            },
            Block::Heading {
                level: 2,
                spans: vec![plain("Context")]
            },
            // Lines of one paragraph join, as Markdown joins them.
            Block::Paragraph(vec![plain("This plan is small and harmless.")]),
            Block::Item {
                marker: "1.".into(),
                depth: 0,
                spans: vec![
                    plain("Add a line to "),
                    Span {
                        code: true,
                        ..plain("/tmp/x")
                    },
                    plain(":")
                ],
            },
            Block::Code("oi\ntchau".into()),
            Block::Item {
                marker: "2.".into(),
                depth: 0,
                spans: vec![plain("Check it")]
            },
            Block::Item {
                marker: "•".into(),
                depth: 1,
                spans: vec![
                    plain("nested "),
                    Span {
                        bold: true,
                        ..plain("step")
                    }
                ],
            },
            Block::Rule,
            Block::Quote(vec![plain("quoted")]),
        ]
    );
}

#[test]
fn inline_styles() {
    let spans = |text: &str| match parse(text).remove(0) {
        Block::Paragraph(spans) => spans,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        spans("a **b** *c* __d__ `e*f` [g](http://x) h\\*i snake_case 2 * 3"),
        vec![
            plain("a "),
            Span {
                bold: true,
                ..plain("b")
            },
            plain(" "),
            Span {
                italic: true,
                ..plain("c")
            },
            plain(" "),
            Span {
                bold: true,
                ..plain("d")
            },
            plain(" "),
            Span {
                code: true,
                ..plain("e*f")
            },
            plain(" g h*i snake_case 2 * 3"),
        ]
    );
    // An unclosed marker is just text.
    assert_eq!(spans("**open and `tick"), vec![plain("**open and `tick")]);
}

#[test]
fn odd_input_is_kept() {
    // An unclosed fence runs to the end; nothing is lost.
    assert_eq!(
        parse("```rust\nfn main() {}"),
        vec![Block::Code("fn main() {}".into())]
    );
    assert_eq!(parse(""), Vec::<Block>::new());
    // A table stays as written, in code style, so its columns line up.
    assert_eq!(
        parse("| a | b |\n|---|---|\n| 1 | 2 |"),
        vec![Block::Code("| a | b |\n|---|---|\n| 1 | 2 |".into())]
    );
    // Seven hashes is no heading.
    assert_eq!(
        parse("####### x"),
        vec![Block::Paragraph(vec![plain("####### x")])]
    );
}
