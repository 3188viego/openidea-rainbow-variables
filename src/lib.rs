//! Use host AST nodes for mark ranges, and the open buffer for out-of-view bindings.
mod bindings;
mod semantic;
use openidea_plugin::syntax_decorations::{
    SyntaxDecorationRequest as Request, SyntaxDecorations, SyntaxMark, SyntaxNode,
};
use openidea_plugin::{
    Error, Invocation, LogLevel, Plugin, Position, Range, host, register_plugin,
};
use std::collections::HashMap;

const DARK: &str = "#82D9FF #FFAC85 #A3DF86 #CCACFF #FF99C5 #68DFCA #F2D675 #91ACFF #F38E91 #B7CEFF #C5DB70 #ECAAF1 #77C5C8 #F7C5A5 #A8E6BF #C9BACF";
const LIGHT: &str = "#005C98 #A14611 #317122 #6F3DA9 #A5236A #007766 #856000 #354EB6 #BC283D #385E83 #596D02 #932C97 #006877 #8D4C38 #116836 #645477";
fn colors(s: &str, default: &str) -> Vec<String> {
    let mut a = Vec::new();
    for c in s
        .split(|ch: char| ch.is_whitespace() || ch == ',' || ch == '，')
        .filter(|s| !s.is_empty())
    {
        if !c.starts_with('#')
            || c.len() != 7
            || !c.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        {
            a.clear();
            break;
        }
        let hex = c.to_ascii_lowercase();
        if !a.contains(&hex) {
            a.push(hex)
        }
        if a.len() == 16 {
            break;
        }
    }
    if a.len() < 2 {
        default.split_whitespace().map(str::to_owned).collect()
    } else {
        a
    }
}
#[derive(Default)]
struct Rainbow {
    failed: bool,
}
impl Plugin for Rainbow {
    fn run_command(
        &mut self,
        id: &str,
        _: &Invocation,
        _: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(Error::NotFound(id.into()))
    }
}
impl SyntaxDecorations for Rainbow {
    fn syntax_decorations(&mut self, r: &Request) -> Vec<SyntaxMark> {
        let doc = &r.document;
        if !matches!(doc.language.as_str(), "java" | "python")
            || r.nodes.is_empty()
            || host::setting_bool(&doc.language) == Some(false)
        {
            return vec![];
        }
        let Some(open) = host::project_of(&doc.path).and_then(|p| p.document(&doc.path).ok())
        else {
            if !self.failed {
                host::log(
                    LogLevel::Warn,
                    "Rainbow Variables: open document unavailable. Check editor.read and project.read.",
                );
            }
            self.failed = true;
            return vec![];
        };
        if open.version != doc.version {
            return vec![];
        }
        self.failed = false;
        let dark = colors(&host::setting_string("dark").unwrap_or_default(), DARK);
        let light = colors(&host::setting_string("light").unwrap_or_default(), LIGHT);
        paint(r, &open.text, &dark, &light)
    }
}
register_plugin!(Rainbow, syntax_decorations, semantic_tokens);

struct Source<'a> {
    text: &'a str,
    lines: Vec<usize>,
}
impl<'a> Source<'a> {
    fn new(text: &'a str) -> Self {
        let lines = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        Self { text, lines }
    }
    fn byte(&self, p: Position) -> Option<usize> {
        let start = *self.lines.get(p.line as usize)?;
        let end = self
            .lines
            .get(p.line as usize + 1)
            .copied()
            .unwrap_or(self.text.len());
        let line = &self.text[start..end];
        let col = p.character as usize;
        if col > line.len() {
            return None;
        }
        if line.as_bytes()[..col].is_ascii() {
            return Some(start + col);
        }
        let mut units = 0;
        for (i, ch) in line.char_indices() {
            if units == col {
                return Some(start + i);
            }
            units += ch.len_utf16();
            if units > col {
                return None;
            }
        }
        (units == col).then_some(end)
    }
    fn span(&self, r: Range) -> Option<&'a str> {
        self.text.get(self.byte(r.start)?..self.byte(r.end)?)
    }
}
fn parent<'a>(nodes: &'a [SyntaxNode], n: &SyntaxNode) -> Option<&'a SyntaxNode> {
    nodes.get(n.parent? as usize)
}
fn eligible(n: &SyntaxNode, p: &SyntaxNode, nodes: &[SyntaxNode], py: bool, src: &Source) -> bool {
    let kind = p.name.as_str();
    if py {
        if n.name != "VariableName"
            || matches!(
                kind,
                "FunctionDefinition"
                    | "ClassDefinition"
                    | "ImportStatement"
                    | "TypeDef"
                    | "Decorator"
                    | "ScopeStatement"
                    | "TypeParam"
            )
        {
            return false;
        }
        if kind == "ArgList" {
            let tail = src
                .byte(n.range.end)
                .and_then(|i| src.text.get(i..))
                .unwrap_or("")
                .trim_start();
            if tail.starts_with('=') && !tail.starts_with("==") {
                return false;
            }
        }
        return true;
    }
    match n.name.as_str() {
        "Definition" => match kind {
            "VariableDeclarator" => parent(nodes, p).is_some_and(|a| a.name != "FieldDeclaration"),
            "FormalParameter"
            | "SpreadParameter"
            | "ForSpec"
            | "CatchFormalParameter"
            | "LambdaExpression"
            | "InferredParameters"
            | "Resource"
            | "TypePattern" => true,
            _ => false,
        },
        "Identifier" => match kind {
            "FieldAccess" => n.range.start == p.range.start,
            "MethodName" | "Annotation" | "MarkerAnnotation" | "PackageDeclaration"
            | "ImportDeclaration" | "ScopedIdentifier" | "LabeledStatement" | "BreakStatement"
            | "ContinueStatement" => false,
            _ => true,
        },
        _ => false,
    }
}
fn is_scope(name: &str, py: bool) -> bool {
    if py {
        matches!(
            name,
            "FunctionDefinition" | "LambdaExpression" | "Script" | "GeneratorExpression"
        ) || name.ends_with("ComprehensionExpression")
    } else {
        matches!(
            name,
            "MethodDeclaration"
                | "ConstructorDeclaration"
                | "LambdaExpression"
                | "Block"
                | "ConstructorBody"
                | "EnhancedForStatement"
                | "ForStatement"
                | "CatchClause"
                | "TryStatement"
                | "IfStatement"
        )
    }
}
fn paint(req: &Request, text: &str, dark: &[String], light: &[String]) -> Vec<SyntaxMark> {
    let py = req.document.language == "python";
    let size = dark.len().min(light.len());
    let src = Source::new(text);
    let mut tables: HashMap<u32, bindings::Table> = HashMap::new();
    let mut out = Vec::new();
    let mut scopes = Vec::new();
    let mut budget = 4_000_000usize;
    for n in &req.nodes {
        if !matches!(
            n.name.as_str(),
            "VariableName" | "Definition" | "Identifier"
        ) || n.range.is_empty()
        {
            continue;
        }
        let Some(p) = parent(&req.nodes, n) else {
            continue;
        };
        if !eligible(n, p, &req.nodes, py, &src) {
            continue;
        }
        let Some(name) = src.span(n.range) else {
            continue;
        };
        if name.is_empty() || name == "_" || (py && matches!(name, "self" | "cls")) {
            continue;
        }
        scopes.clear();
        let mut pos = n.parent;
        for _ in 0..128 {
            let Some(i) = pos else { break };
            let Some(ancestor) = req.nodes.get(i as usize) else {
                break;
            };
            if is_scope(&ancestor.name, py) {
                scopes.push(i)
            }
            if matches!(ancestor.name.as_str(), "ClassBody" | "ClassDefinition") {
                break;
            }
            pos = ancestor.parent;
        }
        let mut taken = 0u32;
        let mut seed = 2166136261u32;
        let mut color = None;
        for &id in scopes.iter().rev() {
            let scope = &req.nodes[id as usize];
            let module = scope.name == "Script";
            if matches!(
                scope.name.as_str(),
                "FunctionDefinition" | "MethodDeclaration" | "ConstructorDeclaration"
            ) {
                if let Some(header) = src.span(scope.range) {
                    seed = header
                        .bytes()
                        .take(256)
                        .take_while(|&c| c != b'(')
                        .filter(|b| !b.is_ascii_whitespace())
                        .fold(seed, |h, c| (h ^ c as u32).wrapping_mul(16777619));
                }
            }
            // Module-level bindings do not consume the local palette.
            let table = tables.entry(id).or_insert_with(|| {
                let Some(s) = src.span(scope.range) else {
                    return Default::default();
                };
                if s.len() > budget {
                    return Default::default();
                }
                budget -= s.len();
                bindings::scan(s, &scope.name, py, taken, size, seed)
            });
            if !module {
                taken |= table.used;
            }
            if let Some(&slot) = table.names.get(name) {
                color = Some(slot)
            }
        }
        if let Some(c) = color {
            out.push(SyntaxMark::colored(n.range, &dark[c], &light[c]));
        }
    }
    out
}
#[cfg(test)]
mod tests;
