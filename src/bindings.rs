//! Collect bindings for a single scope, including declarations above the viewport.
//! This scanner never decides which characters to paint. Lezer owns that decision.
use std::collections::HashMap;
#[derive(Default)]
pub struct Table<'a> {
    pub names: HashMap<&'a str, usize>,
    pub used: u32,
    inherited: u32,
    seed: u32,
    size: usize,
    last: Option<usize>,
}
impl<'a> Table<'a> {
    fn bind(&mut self, name: &'a str) {
        if !ident(name)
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
            || self.names.contains_key(name)
        {
            return;
        }
        let h = name
            .bytes()
            .fold(self.seed, |a, b| (a ^ b as u32).wrapping_mul(16777619));
        let start = h as usize % self.size;
        let c = (0..self.size)
            .map(|i| (start + i) % self.size)
            .min_by_key(|&i| {
                let mask = 1 << i;
                (
                    self.used & mask != 0,
                    self.inherited & mask != 0,
                    self.last == Some(i),
                )
            })
            .unwrap();
        self.names.insert(name, c);
        self.used |= 1 << c;
        self.last = Some(c);
    }
}
pub fn ident(t: &str) -> bool {
    t.as_bytes()
        .first()
        .is_some_and(|&b| b.is_ascii_alphabetic() || b == b'_' || b == b'$' || b >= 128)
}
#[derive(Clone, Copy)]
struct Tok<'a> {
    offset: usize,
    s: &'a str,
    indent: usize,
    depth: usize,
}
fn lex(s: &str, py: bool, header: bool) -> Vec<Tok<'_>> {
    let b = s.as_bytes();
    let (mut i, mut depth, mut indent, mut line) = (0, 0usize, 0, true);
    let mut a = Vec::new();
    while i < b.len() && a.len() < 100_000 {
        let c = b[i];
        if c == b'\n' {
            if py && depth == 0 {
                a.push(Tok {
                    offset: i,
                    s: "\n",
                    indent,
                    depth,
                })
            }
            i += 1;
            indent = 0;
            line = true;
            continue;
        }
        if c.is_ascii_whitespace() {
            if line {
                indent += if c == b'\t' { 8 } else { 1 }
            }
            i += 1;
            continue;
        }
        if (py && c == b'#') || (!py && b[i..].starts_with(b"//")) {
            while i < b.len() && b[i] != b'\n' {
                i += 1
            }
            continue;
        }
        if !py && b[i..].starts_with(b"/*") {
            i += 2;
            while i < b.len() && !b[i..].starts_with(b"*/") {
                i += 1
            }
            i += 2;
            continue;
        }
        line = false;
        let start = i;
        let t = if c == b'"' || c == b'\'' {
            let triple = b[i..].starts_with(&[c, c, c]);
            i += if triple { 3 } else { 1 };
            while i < b.len() {
                if b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if triple && b[i..].starts_with(&[c, c, c]) {
                    i += 3;
                    break;
                }
                if !triple && (b[i] == c || b[i] == b'\n') {
                    if b[i] == c {
                        i += 1
                    }
                    break;
                }
                i += 1
            }
            "''"
        } else if c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 128 {
            while i < b.len()
                && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b'$') || b[i] >= 128)
            {
                i += 1
            }
            &s[start..i]
        } else {
            i += if b[i..].starts_with(b"...") {
                3
            } else if matches!(
                b.get(i..i + 2),
                Some(
                    b"->"
                        | b"=="
                        | b":="
                        | b"<="
                        | b">="
                        | b"!="
                        | b"+="
                        | b"-="
                        | b"*="
                        | b"/="
                        | b"**"
                )
            ) {
                2
            } else {
                1
            };
            &s[start..i]
        };
        if matches!(t, ")" | "]" | "}") {
            depth = depth.saturating_sub(1)
        }
        a.push(Tok {
            offset: start,
            s: t,
            indent,
            depth,
        });
        if header && depth == 0 && matches!(t, "{" | "->" | ";") {
            break;
        }
        if matches!(t, "(" | "[" | "{") {
            depth += 1
        }
    }
    a
}
fn java<'a>(a: &[Tok<'a>], kind: &str, t: &mut Table<'a>) {
    let block = matches!(kind, "Block" | "ConstructorBody");
    let lambda = kind == "LambdaExpression";
    let method = matches!(kind, "ConstructorDeclaration" | "MethodDeclaration");
    let at = |i: usize| a.get(i).map_or("", |t| t.s);
    if lambda && at(1) == "->" {
        t.bind(at(0));
        return;
    }
    let mut start = 0;
    if method {
        if let Some(i) = a.iter().rposition(|n| n.depth == 0 && n.s == "(") {
            start = i + 1
        }
    }
    let mut decl = false;
    let mut angle = 0i32;
    for (i, x) in a.iter().enumerate().skip(start) {
        if !block && x.depth == 0 && x.s == ")" {
            break;
        }
        if x.depth != 1 {
            continue;
        }
        if x.s == "<" {
            angle += 1
        }
        if x.s == ">" {
            angle = (angle - 1).max(0)
        }
        if x.s == ";" {
            decl = false;
            angle = 0
        }
        if !ident(x.s) || i == 0 {
            continue;
        }
        let prev = at(i - 1);
        let mut j = i + 1;
        while at(j) == "[" && at(j + 1) == "]" {
            j += 2
        }
        let next = at(j);
        if !matches!(next, "=" | "," | ";" | ":" | ")" | "") {
            continue;
        }
        if kind == "EnhancedForStatement" && next != ":" {
            continue;
        }
        if kind == "IfStatement" && (i < 2 || at(i - 2) != "instanceof") {
            continue;
        }
        if kind == "ForStatement" && a[start..i].iter().any(|z| z.depth == 1 && z.s == ";") {
            break;
        }
        let typed = ident(prev)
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
                    | "instanceof"
                    | "else"
                    | "this"
                    | "super"
                    | "final"
                    | "varargs"
            )
            || matches!(prev, ">" | "]" | "...");
        if angle == 0 && (typed || prev == "," && decl || lambda && matches!(prev, "(" | ",")) {
            t.bind(x.s);
            decl = true;
        }
    }
}
fn python<'a>(a: &[Tok<'a>], kind: &str, t: &mut Table<'a>) {
    let at = |i: usize| a.get(i).map_or("", |t| t.s);
    let mut start = 0;
    let mut excluded = Vec::new();
    let func = kind == "FunctionDefinition";
    let lambda = kind == "LambdaExpression";
    let comp = kind.ends_with("ComprehensionExpression") || kind == "GeneratorExpression";
    if func || lambda {
        let mut param = true;
        let mut opened = lambda;
        for (i, x) in a.iter().enumerate() {
            if !opened {
                if x.s == "(" && x.depth == 0 {
                    opened = true
                }
                continue;
            }
            if !lambda && x.depth == 0 && x.s == ")" {
                start = i + 1;
                break;
            }
            if lambda && x.s == ":" {
                return;
            }
            if x.depth != if lambda { 0 } else { 1 } {
                continue;
            }
            if x.s == "," {
                param = true;
                continue;
            }
            if param && ident(x.s) {
                t.bind(x.s);
                param = false
            }
        }
        if lambda {
            return;
        }
        while start < a.len() && !(a[start].depth == 0 && at(start) == ":") {
            start += 1
        }
        start += 1
    }
    let mut i = start;
    let mut stmt = start;
    let mut in_for = false;
    while i < a.len() {
        let x = a[i];
        let prev = at(i.wrapping_sub(1));
        if !comp && x.depth == 0 && matches!(x.s, "def" | "class") {
            let base = x.indent;
            i += 1;
            while i < a.len() && !(at(i - 1) == "\n" && a[i].indent <= base && at(i) != "\n") {
                i += 1
            }
            stmt = i;
            continue;
        }
        if x.depth == 0 && matches!(x.s, "\n" | ";") {
            in_for = false;
            stmt = i + 1;
        }
        if x.s == "for" && (comp || x.depth == 0) {
            in_for = true
        }
        if in_for && x.s == "in" {
            in_for = false
        }
        if in_for && x.s != "for" && prev != "." && at(i + 1) != "." {
            t.bind(x.s)
        }
        if !comp && x.depth == 0 {
            if matches!(x.s, "global" | "nonlocal") {
                i += 1;
                while i < a.len() && !matches!(at(i), "\n" | ";") {
                    excluded.push(at(i));
                    i += 1
                }
                continue;
            }
            if x.s == "as" {
                t.bind(at(i + 1))
            }
            if x.s == "lambda" {
                while i < a.len() && at(i) != "\n" {
                    i += 1
                }
                continue;
            }
            if x.s == ":"
                && i == stmt + 1
                && ident(prev)
                && !matches!(prev, "else" | "try" | "finally" | "except")
            {
                t.bind(prev);
                while i < a.len() && !matches!(at(i), "\n" | ";") {
                    i += 1
                }
                continue;
            }
            if x.s == ":" {
                stmt = i + 1
            }
            if matches!(x.s, "=" | "+=" | "-=" | "*=" | "/=") {
                if i > stmt && matches!(at(stmt), "(" | "[" | "*")
                    || i > stmt + 1 && at(stmt + 1) == ","
                {
                    for j in stmt..i {
                        if ident(at(j))
                            && at(j + 1) != "."
                            && at(j + 1) != "["
                            && at(j.wrapping_sub(1)) != "."
                        {
                            t.bind(at(j))
                        }
                    }
                } else if i == stmt + 1 {
                    t.bind(prev)
                }
                stmt = i + 1
            }
        }
        if x.s == ":=" {
            t.bind(prev)
        }
        i += 1
    }
    for name in excluded {
        t.names.remove(name);
    }
}
pub fn scan<'a>(
    s: &'a str,
    kind: &str,
    py: bool,
    inherited: u32,
    size: usize,
    seed: u32,
) -> Table<'a> {
    let mut t = Table {
        size,
        inherited,
        seed,
        ..Default::default()
    };
    let a = lex(s, py, !py && !matches!(kind, "Block" | "ConstructorBody"));
    if py {
        python(&a, kind, &mut t)
    } else {
        java(&a, kind, &mut t)
    }
    t
}

// Supply the full-document semantic pass with token boundaries. Skip literals,
// but preserve names in ordinary Python format replacement expressions.
pub fn words(s: &str, py: bool) -> Vec<(usize, &str, usize)> {
    let ts = lex(s, py, false);
    let mut out = Vec::with_capacity(ts.len());
    for (i, w) in ts.iter().enumerate() {
        out.push((w.offset, w.s, w.depth));
        if !py || w.s != "''" || i == 0 {
            continue;
        }
        let prev = ts[i - 1];
        if !matches!(prev.s, "f" | "F" | "fr" | "rf" | "FR" | "RF")
            || prev.offset + prev.s.len() != w.offset
        {
            continue;
        }
        let end = ts.get(i + 1).map_or(s.len(), |t| t.offset);
        let mut rest = &s[w.offset..end];
        while let Some(k) = rest.find('{') {
            rest = &rest[k + 1..];
            if rest.starts_with('{') {
                rest = &rest[1..];
                continue;
            }
            let Some(j) = rest.find('}') else { break };
            let expr = rest[..j].split([':', '!']).next().unwrap_or("");
            let base = end - rest.len();
            for tok in lex(expr, true, false) {
                out.push((base + tok.offset, tok.s, tok.depth + w.depth + 1));
            }
            rest = &rest[j + 1..];
        }
    }
    out
}
