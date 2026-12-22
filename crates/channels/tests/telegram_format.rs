//! Telegram messages, ported from the original's `telegram-message-format.test.js` and
//! `telegram-companion.test.js`. Links are never made clickable here (see the stage notes).

use channels::Lang;
use channels::remote::Approval;
use channels::telegram::format::{
    Completion, Message, append_status, approval_message, completion_message, neutralize, plain,
    render_markdown,
};

fn allowlisted(html: &str) -> bool {
    let tags = regex::Regex::new(r"</?([a-z]+)[^>]*>").unwrap();
    tags.captures_iter(html)
        .all(|c| ["b", "i", "code", "pre", "s", "u"].contains(&&c[1]))
}

#[test]
fn renders_a_conservative_subset() {
    let message = render_markdown(
        "# Heading\n\n**bold** *italic* and `x < y`\n\n```js\nconst tag = '<b>not html</b>';\n```",
        3800,
    );
    assert!(
        message.html.starts_with("<b>Heading</b>"),
        "{}",
        message.html
    );
    assert!(message.html.contains("<b>bold</b>"));
    assert!(message.html.contains("<i>italic</i>"));
    assert!(message.html.contains("<code>x &lt; y</code>"));
    assert!(
        message
            .html
            .contains("<pre><code>const tag = '&lt;b&gt;not html&lt;/b&gt;';</code></pre>")
    );
    assert!(
        message
            .plain
            .starts_with("Heading\n\nbold italic and x < y"),
        "{}",
        message.plain
    );
    assert!(allowlisted(&message.html));
}

#[test]
fn placeholders_and_raw_tags_stay_text() {
    let message = render_markdown(
        "<redacted:token> <tg-time unix=\"1\">now</tg-time> <script>x</script> [a](https://x.y)",
        3800,
    );
    assert!(message.html.contains("&lt;redacted:token&gt;"));
    assert!(message.html.contains("&lt;script&gt;x&lt;/script&gt;"));
    assert!(!message.html.contains("<a"));
    assert!(allowlisted(&message.html));
}

#[test]
fn mentions_are_neutralized_outside_code() {
    assert_eq!(neutralize("ping @username now"), "ping ＠username now");
    assert_eq!(neutralize("mail a@username.com"), "mail a@username.com");
    assert_eq!(neutralize("@abcd"), "@abcd");
    let message = render_markdown("hi @someone and `@keepme`", 3800);
    assert!(message.html.contains("＠someone"));
    assert!(message.html.contains("<code>@keepme</code>"));
}

#[test]
fn budgets_never_split_tags_or_surrogates() {
    let text = format!("**{}** {}", "😀".repeat(100), "word ".repeat(200));
    let message = render_markdown(&text, 120);
    assert!(message.truncated);
    assert!(channels::text::utf16_len(&message.plain) <= 120);
    assert!(allowlisted(&message.html));
    assert_eq!(
        message.html.matches("<b>").count(),
        message.html.matches("</b>").count()
    );
    let unclosed = render_markdown("```\nnever closed\n", 3800);
    assert!(
        unclosed
            .html
            .contains("<pre><code>never closed</code></pre>"),
        "{}",
        unclosed.html
    );
}

#[test]
fn approval_cards_escape_their_fields() {
    let approval = Approval {
        title: "Agent <b>asks</b> @username".into(),
        detail: String::new(),
        fields: vec![
            ("Tool".into(), "Bash <script>".into()),
            ("Summary".into(), "open tg://user?id=1".into()),
        ],
        suggestions: vec![],
        agent: String::new(),
        tool: String::new(),
        folder: String::new(),
        summary: String::new(),
    };
    let message = approval_message(&approval);
    assert!(
        message
            .html
            .starts_with("<b>Agent &lt;b&gt;asks&lt;/b&gt; ＠username</b>"),
        "{}",
        message.html
    );
    assert!(message.html.contains("<b>Tool:</b> Bash &lt;script&gt;"));
    let resolved = append_status(&message, "✅ Allowed", 3800);
    assert!(resolved.html.ends_with("<b>✅ Allowed</b>"));
    assert!(resolved.plain.ends_with("✅ Allowed"));

    let long = plain(&"x".repeat(100), 100);
    let resolved = append_status(&long, "✅ Allowed", 100);
    assert!(resolved.truncated);
    assert!(channels::text::utf16_len(&resolved.plain) <= 100);
    assert!(resolved.html.ends_with("<b>✅ Allowed</b>"));
}

#[test]
fn completion_notifications_as_the_companion() {
    let done = Completion {
        session: "abc".into(),
        title: Some("Fix <the> bug".into()),
        agent: "claude-code".into(),
        folder: Some("project".into()),
        host: None,
        interrupted: false,
    };
    let message: Message = completion_message(&done, Lang::English);
    // sha256("abc") starts with ba7816bf8f.
    assert_eq!(
        message.plain,
        "✅ Fix <the> bug (done)\nclaude-code · project · #ba7816bf8f"
    );
    assert!(
        message
            .html
            .starts_with("✅ <b>Fix &lt;the&gt; bug</b> (done)")
    );
    let pt = completion_message(
        &Completion {
            interrupted: true,
            title: None,
            ..done
        },
        Lang::Portuguese,
    );
    assert!(
        pt.plain.starts_with("⚠️ sessão (interrompida)"),
        "{}",
        pt.plain
    );
}
