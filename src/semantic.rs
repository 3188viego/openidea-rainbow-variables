//! OpenIDEA 0.1.60 nests its semantic span inside the syntax decoration.
//! Report variable regions as generic variables so the host leaves their
//! foreground to the plugin. Python's exact-range fallback is avoided by
//! including one adjacent separator, never a neighbouring identifier.
use super::*;
use openidea_plugin::semantic_tokens::{Document, SemanticToken, SemanticTokens, TokenKind};
use std::collections::HashSet;
impl SemanticTokens for Rainbow {
    fn semantic_tokens(&mut self, d: &Document) -> Vec<SemanticToken> {
        if host::setting_bool(&d.language) == Some(false) {
            return vec![];
        }
        regions(&d.text, d.language == "python")
    }
}

fn regions(s: &str, py: bool) -> Vec<SemanticToken> {
    let words = bindings::words(s, py);
    let at = |i: usize| words.get(i).map_or("", |w| w.1);
    let mut bound = HashSet::new();
    let mut declarations = HashSet::new();
    let mut params = None;
    let mut level = 0usize;
    let mut target = false;
    let mut tuple = false;
    let mut method = 0usize;
    let mut methods = Vec::with_capacity(words.len());
    for (i, &(_, name, _)) in words.iter().enumerate() {
        if !py && name == "}" && words[i].2 <= 1 {
            method += 1;
        }
        methods.push(method);
        let prev = at(i.wrapping_sub(1));
        let next = at(i + 1);
        if py {
            if name == "def" {
                params = Some(level + 1)
            }
            if name == "for" {
                target = true
            }
            if matches!(name, "in" | "\n") {
                target = false
            }
            if matches!(name, "(" | "[" | "{") {
                level += 1
            }
            if matches!(name, ")" | "]" | "}") {
                if params == Some(level) {
                    params = None
                }
                level = level.saturating_sub(1)
            }
            if level == 0 && matches!(prev, "\n" | ";" | "") && next == "," {
                tuple = true
            }
            if matches!(name, "=" | "\n" | ";") {
                tuple = false
            }
        }
        if !bindings::ident(name)
            || prev == "."
            || matches!(
                name,
                "_" | "self"
                    | "cls"
                    | "this"
                    | "true"
                    | "false"
                    | "null"
                    | "None"
                    | "True"
                    | "False"
            )
        {
            continue;
        }
        let variable = if py {
            (params == Some(level) && matches!(prev, "(" | "," | "*" | "**"))
                || (target && matches!(prev, "for" | "," | "("))
                || prev == "as"
                || prev == "lambda"
                || (tuple && matches!(next, "," | "="))
                || (level == 0
                    && matches!(next, "=" | "+=" | "-=" | "*=" | "/=" | ":")
                    && matches!(prev, "\n" | "" | ";" | ":" | ","))
                || next == ":="
        } else {
            let typ = bindings::ident(prev)
                && !matches!(
                    prev,
                    "return"
                        | "throw"
                        | "break"
                        | "continue"
                        | "case"
                        | "yield"
                        | "new"
                        | "assert"
                        | "else"
                        | "this"
                        | "super"
                        | "final"
                        | "package"
                        | "import"
                )
                || matches!(prev, ">" | "]" | "...");
            (typ && matches!(next, "," | ")" | ":" | "=" | ";")) || next == "->"
        };
        if variable {
            if !py && words[i].2 < 2 {
                continue;
            }
            bound.insert((method, name));
            declarations.insert(i);
        }
    }
    let mut out = Vec::new();
    let mut pos = 0;
    let mut line = 0;
    let mut col = 0;
    let mut last_end = 0;
    for (i, &(start, name, _)) in words.iter().enumerate() {
        if !bound.contains(&(methods[i], name)) {
            continue;
        }
        let prev = at(i.wrapping_sub(1));
        let next = at(i + 1);
        if matches!(
            prev,
            "." | "def" | "class" | "import" | "@" | "package" | "new" | "interface" | "enum"
        ) || next == "("
            || py && next == "=" && matches!(prev, "(" | ",") && !declarations.contains(&i)
        {
            continue;
        }
        if !py && words[i].2 <= 1 {
            continue;
        }
        let end = start + name.len();
        let mut lo = start;
        let mut hi = end;
        if py {
            let delimiter = |b: u8| b" \t,.:;()[]{}=+-*/%<>!&|^".contains(&b);
            if s.as_bytes().get(end).copied().is_some_and(delimiter) {
                hi += 1
            } else if lo > last_end && delimiter(s.as_bytes()[lo - 1]) {
                lo -= 1
            }
        }
        if lo < pos {
            continue;
        }
        for ch in s[pos..lo].chars() {
            if ch == '\n' {
                line += 1;
                col = 0
            } else {
                col += ch.len_utf16() as u32
            }
        }
        let len = s[lo..hi].encode_utf16().count() as u32;
        out.push(SemanticToken::new(
            Range::new(Position::new(line, col), Position::new(line, col + len)),
            TokenKind::Variable,
        ));
        pos = hi;
        last_end = hi;
        col += len;
        if out.len() >= 65536 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn python_default_tuple_and_fmt() {
        let s = "def run(x=1, y=2):\n    total, count = x, y\n    log(total, count=count)\n    return f'🚀 {x} {total} {{count}}'";
        let src = Source::new(s);
        let tokens = regions(s, true);
        let names: Vec<_> = tokens
            .iter()
            .map(|t| {
                src.span(t.range)
                    .unwrap()
                    .trim_matches(|c: char| !c.is_alphanumeric())
            })
            .collect();
        assert_eq!(
            names,
            [
                "x", "y", "total", "count", "x", "y", "total", "count", "x", "total"
            ]
        );
        assert!(
            tokens
                .windows(2)
                .all(|p| p[0].range.end <= p[1].range.start)
        );
    }
    #[test]
    fn java_preserves_members_and_literals() {
        let s = "class Example { int value; void run(int value) { this.value = value; print(\"value\"); /* value */ } int other(){return value;} }";
        let src = Source::new(s);
        let tokens = regions(s, false);
        let names: Vec<_> = tokens.iter().map(|t| src.span(t.range).unwrap()).collect();
        assert_eq!(names, ["value", "value"]);
    }
}
