use super::*;

/// The element `name` of `text` and `children`.
fn element(name: &str, text: Option<&str>, children: Vec<XmlElement>) -> XmlElement {
    XmlElement {
        name: name.to_owned(),
        text: text.map(str::to_owned),
        children,
    }
}

#[test]
fn a_document_reads_its_elements_by_local_name_and_their_text() {
    let document = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE root SYSTEM "upnp.dtd">
<!-- A router's description. -->
<s:root xmlns:s="urn:x" a='1 > 0' b="say &quot;hi&quot;">
  <name> Add&amp;Port &#65;&#x42; </name>
  <name>second</name>
  <empty/>
  <list>
    <item>a<![CDATA[<b> & c]]>d</item>
    <?pi data?>
    <item/>
  </list>
</s:root>
"#;
    let root = XmlElement::parse(document.as_bytes()).unwrap();
    let expected = element(
        "root",
        None,
        vec![
            element("name", Some(" Add&Port AB "), vec![]),
            element("name", Some("second"), vec![]),
            element("empty", None, vec![]),
            element(
                "list",
                None,
                vec![
                    element("item", Some("a<b> & cd"), vec![]),
                    element("item", None, vec![]),
                ],
            ),
        ],
    );
    assert_eq!(root, expected);
    // The first child of a name, each of a name in order, and one taken out.
    assert_eq!(root.child_text("name"), Some(" Add&Port AB "));
    let names: Vec<Option<&str>> = root.children("name").map(XmlElement::text).collect();
    assert_eq!(names, [Some(" Add&Port AB "), Some("second")]);
    assert_eq!(root.child_text("empty"), None);
    assert_eq!(root.child("none"), None);
    let mut root = root;
    let list = root.take_child("list").unwrap();
    assert_eq!(list.children("item").count(), 2);
    assert_eq!(root.child("list"), None);
}

#[test]
fn what_is_no_document_within_the_bounds_reads_as_none() {
    let nested = |depth: usize, open: &str| {
        let mut text = String::new();
        for _ in 0..depth {
            text.push_str(open);
        }
        for _ in 0..depth {
            text.push_str("</a>");
        }
        text
    };
    assert!(XmlElement::parse(nested(64, "<a>").as_bytes()).is_some());
    // A quoted `>` or `/>` ends no tag.
    assert!(XmlElement::parse(nested(64, r#"<a x="/>">"#).as_bytes()).is_some());
    let refused = [
        nested(65, "<a>"),
        nested(65, r#"<a x="/>">"#),
        "<a></b>".to_owned(),
        "<a><b></a></b>".to_owned(),
        "<a>".to_owned(),
        "<a/><b/>".to_owned(),
        "text<a/>".to_owned(),
        "<a>&nbsp;</a>".to_owned(),
        "<a>&#xD800;</a>".to_owned(),
        "<a>&amp</a>".to_owned(),
        "<a><!-- open</a>".to_owned(),
        "<a x=\"open></a>".to_owned(),
        "<!DOCTYPE a [<!ENTITY e \"lol\">]><a>&e;</a>".to_owned(),
        "< a/>".to_owned(),
        "<![CDATA[x]]><a/>".to_owned(),
        String::new(),
    ];
    for document in refused {
        assert_eq!(XmlElement::parse(document.as_bytes()), None, "{document}");
    }
    assert_eq!(XmlElement::parse(&[b'<', b'a', 0xff, b'/', b'>']), None);
    // More elements than the bound, flat.
    let wide = format!("<r>{}</r>", "<a/>".repeat(MAX_ELEMENTS));
    assert_eq!(XmlElement::parse(wide.as_bytes()), None);
    let within = format!("<r>{}</r>", "<a/>".repeat(MAX_ELEMENTS - 1));
    assert!(XmlElement::parse(within.as_bytes()).is_some());
}

#[test]
fn text_escapes_its_markup() {
    let mut out = String::new();
    XmlElement::escape(r#"a & b </x><evil> "q" 'a'"#, &mut out);
    assert_eq!(out, "a &amp; b &lt;/x&gt;&lt;evil&gt; &quot;q&quot; 'a'");
}
