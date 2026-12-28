use super::*;
use openidea_plugin::syntax_decorations::SyntaxDocument;
fn range(a: &[&str]) -> Range {
    let p = |i: usize| Position::new(a[i].parse().unwrap(), a[i + 1].parse().unwrap());
    Range::new(p(0), p(2))
}
fn sample(i: usize) -> (Request, &'static str, HashMap<Range, String>) {
    let data = include_str!("samples.txt").split("\n===\n").nth(i).unwrap();
    let (lang, rest) = data.split_once('\n').unwrap();
    let parts: Vec<_> = rest.split("\n---\n").collect();
    let nodes = parts[1]
        .lines()
        .map(|line| {
            let a: Vec<_> = line.split('\t').collect();
            SyntaxNode {
                name: a[0].into(),
                range: range(&a[2..]),
                parent: a[1].parse().ok(),
            }
        })
        .collect();
    let expected = parts[2]
        .lines()
        .map(|line| {
            let a: Vec<_> = line.split('\t').collect();
            (range(&a[1..]), a[0].to_string())
        })
        .collect();
    let document = SyntaxDocument {
        path: "demo".into(),
        language: lang.into(),
        version: 1,
    };
    (
        Request {
            document,
            nodes,
            ranges: vec![],
        },
        parts[0],
        expected,
    )
}
fn check(i: usize) {
    let (r, s, expected) = sample(i);
    let marks = paint(&r, s, &colors("", DARK), &colors("", LIGHT));
    let mut by_name = HashMap::new();
    let mut src = expected.clone();
    for m in &marks {
        let g = src.remove(&m.range).unwrap_or_else(|| {
            panic!(
                "unexpected mark {:?} {:?}",
                m.range,
                Source::new(s).span(m.range)
            )
        });
        let c = &m.foreground.as_ref().unwrap().dark;
        if let Some(last) = by_name.insert(g, c) {
            assert_eq!(last, c)
        }
    }
    assert!(src.is_empty(), "missing {src:?}");
    if i != 1 {
        let unique: std::collections::HashSet<_> = by_name.values().collect();
        assert_eq!(unique.len(), by_name.len(), "{by_name:?}");
    }
    for line in 0..s.lines().count() as u32 {
        let mut q = r.clone();
        let mut remap = HashMap::new();
        q.nodes.clear();
        for (idx, n) in r.nodes.iter().enumerate() {
            if n.range.start.line <= line && n.range.end.line >= line {
                remap.insert(idx as u32, q.nodes.len() as u32);
                q.nodes.push(n.clone())
            }
        }
        for n in &mut q.nodes {
            n.parent = n.parent.and_then(|id| remap.get(&id).copied())
        }
        let partial = paint(&q, s, &colors("", DARK), &colors("", LIGHT));
        let want: Vec<_> = marks
            .iter()
            .filter(|m| m.range.start.line == line)
            .cloned()
            .collect();
        assert_eq!(partial, want, "viewport line {line}");
    }
}
#[test]
fn java_fields_and_utf16() {
    check(0)
}
#[test]
fn java_loops_lambdas_catch() {
    check(1)
}
#[test]
fn python_members_and_fstrings() {
    check(2)
}
#[test]
fn python_shadow_and_capture() {
    check(3)
}
#[test]
fn python_comprehension() {
    check(4)
}
#[test]
fn sixteen_distinct() {
    check(5)
}
#[test]
fn switches_and_stale_buffer() {
    let host = openidea_plugin::mock::MockHost::install();
    let mut plugin = Rainbow::default();
    for idx in [0, 2] {
        let (mut r, s, expected) = sample(idx);
        let lang = r.document.language.clone();
        r.document.path = format!("/project/demo.{lang}");
        host.open_editor(&r.document.path, &lang, s, &[]);
        r.document.version = host.provider_document().unwrap().version;
        assert_eq!(plugin.syntax_decorations(&r).len(), expected.len());
        host.set_setting(&lang, "false");
        assert!(plugin.syntax_decorations(&r).is_empty());
        host.set_setting(&lang, "true");
        assert_eq!(plugin.syntax_decorations(&r).len(), expected.len());
        r.document.version += 1;
        assert!(plugin.syntax_decorations(&r).is_empty());
    }
}
#[test]
fn palettes() {
    assert_eq!(colors("invalid", DARK).len(), 16);
    assert_eq!(colors("#112233 #112233", LIGHT).len(), 16);
    let d = colors("#012345，#AABBCC", DARK);
    assert_eq!(d, ["#012345", "#aabbcc"]);
    let (r, s, _) = sample(0);
    assert!(
        paint(&r, s, &d, &colors("", LIGHT))
            .iter()
            .all(|m| d.contains(&m.foreground.as_ref().unwrap().dark))
    );
}
