use std::slice;

use fluent_syntax::ast::{Entry, Expression, InlineExpression, PatternElement};
use fluent_syntax::parser;

use super::*;

/// The text the Fluent message `value` gives, as `fluent-syntax` parses it, each variable
/// written `{$name}`.
fn read_back(value: &str) -> String {
    let source = format!("key = {value}\n");
    let resource = parser::parse(source.as_str()).expect("a message parses");
    let [Entry::Message(message)] = resource.body.as_slice() else {
        panic!("one message: {source:?}");
    };
    let pattern = message.value.as_ref().expect("a message with a value");
    let mut text = String::new();
    for element in &pattern.elements {
        match element {
            PatternElement::TextElement { value } => text.push_str(value),
            PatternElement::Placeable {
                expression: Expression::Inline(InlineExpression::StringLiteral { value }),
            } => text.push_str(value),
            PatternElement::Placeable {
                expression: Expression::Inline(InlineExpression::VariableReference { id }),
            } => write!(text, "{{${}}}", id.name).unwrap(),
            PatternElement::Placeable { .. } => panic!("a literal or a variable: {source:?}"),
        }
    }
    text
}

fn names<const N: usize>(names: [&str; N]) -> [DeclaredName; N] {
    names.map(|name| DeclaredName::new(name).unwrap())
}

#[test]
fn a_text_is_a_fluent_value_that_gives_it_back() {
    let fluent = |text: &str| TextPattern::from(text).fluent();
    // Plain text is itself; braces are string literals; a later line is indented, its
    // leading `[`, `*` or `.` a literal too, where the first line's is plain; and the empty
    // text an empty literal.
    assert_eq!(fluent("Dozer"), "Dozer");
    assert_eq!(fluent("a {b}"), r#"a {"{"}b{"}"}"#);
    assert_eq!(
        fluent("[x]\n[y]\n*z\n.w"),
        "[x]\n    {\"[\"}y]\n    {\"*\"}z\n    {\".\"}w"
    );
    assert_eq!(fluent(""), r#"{""}"#);
    // Fluent's own parser reads each back as it was, the spaces that start or end a line and
    // the empty lines among them.
    for text in [
        "Dozer",
        "",
        "a {b}",
        "[x]\n[y]\n*z\n.w",
        "  lead",
        "trail  ",
        "a\n  b",
        "a\n\nb",
        "a\n",
        "\nb",
        "tab\tx",
        "}{",
        "   ",
        " a \n b \n",
        "a\n .b",
    ] {
        assert_eq!(read_back(&fluent(text)), text, "{text:?}");
    }
}

#[test]
fn a_format_string_s_conversions_are_its_arguments_in_order() {
    let [money, percent] = names(["money", "percent"]);
    let abcd = names(["a", "b", "c", "d"]);
    let (ab, a) = (&abcd[..2], &abcd[..1]);
    let printf = |text: &str, arguments: &[DeclaredName]| {
        TextPattern::printf(text, arguments).map(|pattern| pattern.fluent())
    };
    // Zero Hour's money and a site's progress: `%%` is a percent sign.
    assert_eq!(
        printf("$ %d", slice::from_ref(&money)).as_deref(),
        Some("$ { $money }")
    );
    assert_eq!(
        printf("Building: %.0f%%", slice::from_ref(&percent)).as_deref(),
        Some("Building: { $percent }%")
    );
    // Flags, a width, a precision and the lengths, `I64` among them, pass with their
    // conversion; arguments go in the order of the conversions.
    assert_eq!(
        printf("%-05.2ld|%I64u|%ls|%+ #'x", &abcd).as_deref(),
        Some("{ $a }|{ $b }|{ $c }|{ $d }")
    );
    // No text and no arguments is the empty text; two conversions in a row stand apart.
    assert_eq!(printf("", &[]).as_deref(), Some(r#"{""}"#));
    assert_eq!(printf("%d%d", ab).as_deref(), Some("{ $a }{ $b }"));
    // Fewer conversions than arguments, more, a `*` width or precision, a conversion of no
    // text, and a lone `%` at the end are none.
    assert_eq!(printf("%d", &[]), None);
    assert_eq!(printf("$", slice::from_ref(&money)), None);
    assert_eq!(printf("%d %d", a), None);
    assert_eq!(printf("%*d", ab), None);
    assert_eq!(printf("%.*f", ab), None);
    assert_eq!(printf("%p", a), None);
    assert_eq!(printf("%n", a), None);
    assert_eq!(printf("100%", &[]), None);
    // An argument stands between runs: the spaces next to it are kept as they are, those that
    // start or end a line are literals, and a later line's `.` after it is plain.
    for (text, shown) in [
        ("  %d  ", "  {$a}  "),
        ("x\n%d.y", "x\n{$a}.y"),
        ("%d \n .%d", "{$a} \n .{$b}"),
        ("{%d}", "{{$a}}"),
    ] {
        let pattern = TextPattern::printf(text, &abcd[..text.matches('%').count()]);
        let value = pattern.unwrap().fluent();
        assert_eq!(read_back(&value), shown, "{text:?} as {value:?}");
    }
    // Arguments alone stand apart by a space.
    assert_eq!(TextPattern::arguments(ab).fluent(), "{ $a } { $b }");
    assert_eq!(TextPattern::arguments(&[]).fluent(), r#"{""}"#);
}
