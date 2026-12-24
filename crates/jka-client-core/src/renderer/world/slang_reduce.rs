//! The program behind one Slang stage, with its settings applied.
//!
//! A world template holds every feature. One stage uses a small part of it, and
//! which part follows from its settings. This module writes that part out as an
//! ordinary Slang source: settings become literals, branches they rule out go,
//! and so does every declaration nothing left refers to.
//!
//! That source is what gets compiled, and its hash identifies the program. Two
//! stages whose settings differ only where it makes no difference, or an edit
//! to code a stage never reaches, give the same source and share one compile.
//!
//! Each step must keep the meaning of the program. What is not recognised is
//! copied as it stands. `None` means the source has a shape the dependency
//! index does not cover either; the caller then compiles the full template.
use super::entry_cache::{ident, matching, Index, Token};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

type Text<'a> = Cow<'a, str>;

/// The accessors that merge a material's compiled-in bits with its uniform:
/// name, uniform component, bits and mask settings.
const FLAG_READS: [(&str, &str, &str, &str); 2] = [
    ("material_flags", "z", "MATERIAL_KEY_FLAGS", "MATERIAL_KEY_FLAGS_MASK"),
    ("material_flags_w", "w", "MATERIAL_KEY_FLAGS_W", "MATERIAL_KEY_FLAGS_W_MASK"),
];
const TC_GEN: &str = "material_tc_gen";
/// Settings the compiled program leaves open: [`super::fill`] writes their
/// values into its SPIR-V. They pick between a few lines per material, so one
/// compile serves every material that shares the rest. The position is the
/// constant's `SpecId`.
pub(super) const LATE: [&str; 5] = ["MATERIAL_KEY_FLAGS", "MATERIAL_KEY_FLAGS_W", "MATERIAL_KEY_TC_GEN",
    "MATERIAL_KEY_ALPHA_FUNC", "LEGACY_WORLD_ENCODED_BLEND"];
/// "Not compiled in": the shader reads the material's uniform instead.
const RUNTIME_TC_GEN: u32 = u32::MAX;

/// What [`reduce`] makes of a stage.
pub(super) struct Reduced {
    pub source: String,
    /// `SpecId` and value of each open setting the source still reads.
    pub late: Vec<(u32, u32)>,
}
const OPERATORS: [&str; 19] = ["::", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=", "*=", "/=", "%=",
    "&=", "|=", "^=", "<<", ">>", "++", "--"];

fn number(text: &str) -> Option<u32> {
    let digits = text.strip_suffix('u')?;
    match digits.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => digits.parse().ok(),
    }
}

/// The scanner splits numbers and operators into characters. Join them, and
/// give each old token index its new one (plus one past the end).
fn join<'a>(source: &'a str, t: &[Token<'a>]) -> (Vec<Token<'a>>, Vec<usize>) {
    let mut out: Vec<Token<'a>> = Vec::with_capacity(t.len());
    let mut moved = Vec::with_capacity(t.len() + 1);
    for (i, token) in t.iter().enumerate() {
        if let Some(last) = out.last_mut().filter(|last| last.end == token.start) {
            let digits = last.text.as_bytes()[0].is_ascii_digit();
            let exponent = digits && !last.text.starts_with("0x") && last.text.ends_with(['e', 'E'])
                && t.get(i + 1).is_some_and(|next| next.start == token.end && next.text.as_bytes()[0].is_ascii_digit());
            // `.5`, but not the `.` of `value.x`.
            let fraction = last.text == "." && token.text.as_bytes()[0].is_ascii_digit();
            if digits && token.text.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'.')
                || exponent && matches!(token.text, "+" | "-") || fraction
                || OPERATORS.contains(&&source[last.start..token.end]) {
                last.end = token.end;
                last.text = &source[last.start..last.end];
                moved.push(out.len() - 1);
                continue;
            }
        }
        moved.push(out.len());
        out.push(*token);
    }
    moved.push(out.len());
    (out, moved)
}

/// Every name in a token: preprocessor lines hold several.
fn names_in(word: &str) -> Vec<&str> {
    if word.starts_with('#') {
        word.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| ident(w)).collect()
    } else if ident(word) { vec![word] } else { Vec::new() }
}

/// Evaluating this only gives a value: no write, and no call but the material
/// accessors.
fn pure(text: &[Text<'_>]) -> bool {
    !text.iter().enumerate().any(|(i, word)| match &**word {
        "(" => i > 0 && ident(&text[i - 1]) && text[i - 1] != TC_GEN && !FLAG_READS.iter().any(|read| text[i - 1] == read.0),
        "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "++" | "--" | "{" | "}" => true,
        _ => false,
    })
}

/// Removes `let` and `var` values nothing reads.
fn drop_unused(out: &mut Vec<Text<'_>>) {
    loop {
        let mut uses: HashMap<&str, usize> = HashMap::new();
        for word in out.iter() { *uses.entry(&**word).or_default() += 1; }
        let mut dead = Vec::new();
        for i in 0..out.len().saturating_sub(3) {
            if matches!(&*out[i], "let" | "var") && out[i + 2] == "=" && uses[&*out[i + 1]] == 1 {
                if let Some(end) = out[i..].iter().position(|x| x == ";") {
                    if pure(&out[i + 3..i + end]) { dead.push((i, i + end + 1)); }
                }
            }
        }
        if dead.is_empty() { return; }
        for (start, end) in dead.into_iter().rev() { out.drain(start..end); }
    }
}

/// The token after `i`, or after the bracket pair it opens.
fn skip(t: &[Token<'_>], i: usize) -> usize {
    let close = match t.get(i).map(|x| x.text) { Some("(") => ")", Some("[") => "]", Some("{") => "}", _ => return i + 1 };
    matching(t, i, t[i].text, close).map_or(i + 1, |end| end + 1)
}

/// The parts between top-level occurrences of `separator`.
fn split<'t, 'a>(t: &'t [Token<'a>], separator: &str) -> Vec<&'t [Token<'a>]> {
    let (mut parts, mut start, mut i) = (Vec::new(), 0, 0);
    while i < t.len() {
        if t[i].text == separator { parts.push(&t[start..i]); start = i + 1; }
        i = skip(t, i);
    }
    parts.push(&t[start..]);
    parts
}

fn statement_end(t: &[Token<'_>], i: usize) -> Option<usize> {
    match t.get(i)?.text {
        "{" => Some(matching(t, i, "{", "}")? + 1),
        "[" => statement_end(t, matching(t, i, "[", "]")? + 1),
        "if" => {
            let end = statement_end(t, matching(t, i + 1, "(", ")")? + 1)?;
            if t.get(end).is_some_and(|x| x.text == "else") { statement_end(t, end + 1) } else { Some(end) }
        }
        "for" | "while" | "switch" => statement_end(t, matching(t, i + 1, "(", ")")? + 1),
        "do" | "case" | "default" | "else" => None,
        _ => {
            let mut i = i;
            while t.get(i)?.text != ";" { i = skip(t, i); }
            Some(i + 1)
        }
    }
}

/// The bits a material's compiled-in flags fix.
#[derive(Clone, Copy)]
struct Flags { value: u32, known: u32, component: &'static str, late: Option<&'static str> }

impl Flags {
    /// `flags & tested`, with what is known filled in.
    fn test(self, tested: u32) -> Vec<Text<'static>> {
        let (open, known) = (tested & !self.known, tested & self.known);
        let bits = |word: &[&'static str], mask: u32| -> Vec<Text<'static>> {
            let mut text = vec![Cow::Borrowed("(")];
            text.extend(word.iter().copied().map(Cow::Borrowed));
            text.extend([Cow::Borrowed("&"), Cow::Owned(format!("{mask}u")), Cow::Borrowed(")")]);
            text
        };
        let mut parts = Vec::new();
        if open != 0 { parts.push(bits(&["material", ".", "header", ".", self.component], open)); }
        match self.late {
            Some(name) if known != 0 => parts.push(bits(&[name], known)),
            None if self.value & known != 0 || open == 0 => parts.push(vec![Cow::Owned(format!("{}u", self.value & known))]),
            _ if parts.is_empty() => parts.push(vec![Cow::Borrowed("0u")]),
            _ => {}
        }
        parts.join(&Cow::Borrowed("|"))
    }
}

struct Reducer<'a, 't> {
    /// Settings by constant name, as literals.
    settings: HashMap<&'a str, String>,
    /// `static const uint NAME = <literal>;`
    uints: HashMap<&'a str, u32>,
    /// Flag accessors with the expected body.
    flags: HashMap<&'a str, Flags>,
    /// The literal `material_tc_gen()` returns when it is compiled in.
    tc_gen: Option<String>,
    /// Functions with exactly one body.
    bodies: HashMap<&'a str, &'t [Token<'a>]>,
}

/// Names a function body fixes: `let` bindings of a constant or a flag word.
#[derive(Default)]
struct Locals<'a> {
    constants: HashMap<&'a str, &'static str>,
    flags: HashMap<&'a str, &'a str>,
    /// Declared more than once: never treated as fixed.
    ambiguous: BTreeSet<&'a str>,
}

impl<'a> Locals<'a> {
    fn new(t: &[Token<'a>]) -> Self {
        let mut once = BTreeSet::new();
        let mut result = Self::default();
        for i in 1..t.len() {
            let named = ident(t[i].text) && (t[i - 1].text == ">"
                || ident(t[i - 1].text) && !matches!(t[i - 1].text, "return" | "else" | "case"));
            if named && !once.insert(t[i].text) { result.ambiguous.insert(t[i].text); }
        }
        result
    }
}

impl<'a> Reducer<'a, '_> {
    /// The token at `i`, or the constant it stands for.
    fn word(&self, locals: &Locals<'a>, t: &[Token<'a>], i: usize) -> Text<'a> {
        let text = t[i].text;
        if i > 0 && t[i - 1].text == "." { return Cow::Borrowed(text); }
        if let Some(value) = locals.constants.get(text) { return Cow::Borrowed(value); }
        self.settings.get(text).map_or(Cow::Borrowed(text), |value| Cow::Owned(value.clone()))
    }

    /// A constant made of flag names, literals and `|`.
    fn mask(&self, t: &[Token<'a>]) -> Option<u32> {
        if t.len() >= 2 && t[0].text == "(" && matching(t, 0, "(", ")") == Some(t.len() - 1) {
            return self.mask(&t[1..t.len() - 1]);
        }
        t.split(|x| x.text == "|").try_fold(0, |all, part| match part {
            [one] => Some(all | self.uints.get(one.text).copied().or_else(|| number(one.text))?),
            _ => None,
        })
    }

    /// The flag word an expression reads, if it is nothing else.
    fn flag_word(&self, locals: &Locals<'a>, t: &[Token<'a>]) -> Option<Flags> {
        self.flags.get(match t {
            [name, open, close] if open.text == "(" && close.text == ")" => name.text,
            [name] => locals.flags.get(name.text)?,
            _ => return None,
        }).copied()
    }

    /// The bits a function tests of a `uint` parameter it never uses otherwise.
    fn tested_bits(&self, function: &str, parameter: usize, depth: usize) -> Option<u32> {
        let body = *self.bodies.get(function)?;
        if body[0].text == "[" { return None; }
        let open = body.iter().position(|x| x.text == "(")?;
        let close = matching(body, open, "(", ")")?;
        let [ty, name] = *split(&body[open + 1..close], ",").get(parameter)? else { return None };
        if ty.text != "uint" { return None; }
        let mut all = 0;
        for i in close + 1..body.len() {
            if body[i].text != name.text || body[i - 1].text == "." { continue; }
            if body[i - 1].text == "(" && body[i + 1].text == "&" {
                all |= self.mask(&body[i + 2..matching(body, i - 1, "(", ")")?])?;
                continue;
            }
            // Handed on unchanged to another function.
            if depth == 0 || !matches!(body[i - 1].text, "(" | ",") || !matches!(body[i + 1].text, ")" | ",") { return None; }
            let (mut level, mut at, mut argument) = (0usize, i, 0);
            loop {
                at -= 1;
                match body[at].text {
                    ")" | "]" => level += 1,
                    "(" | "[" if level > 0 => level -= 1,
                    "(" => break,
                    "," if level == 0 => argument += 1,
                    "[" | "{" | "}" | ";" => return None,
                    _ => {}
                }
            }
            all |= self.tested_bits(body.get(at.checked_sub(1)?)?.text, argument, depth - 1)?;
        }
        Some(all)
    }

    /// `( ... )` from `open` to `close`.
    fn parentheses(&self, locals: &Locals<'a>, t: &[Token<'a>], open: usize, close: usize, out: &mut Vec<Text<'a>>) {
        let inner = &t[open + 1..close];
        out.push(Cow::Borrowed("("));
        if inner.iter().any(|x| x.text == ";") {
            self.plain(locals, inner, out);
        } else if !inner.is_empty() {
            let call = open.checked_sub(1).map(|i| t[i].text).filter(|name| self.bodies.contains_key(name));
            for (argument, part) in split(inner, ",").into_iter().enumerate() {
                if argument > 0 { out.push(Cow::Borrowed(",")); }
                // `flags & MASK`
                let test = part.iter().position(|x| x.text == "&").and_then(|and|
                    Some(self.flag_word(locals, &part[..and])?.test(self.mask(&part[and + 1..])?)));
                // A function that only tests some bits is given only those.
                let test = test.or_else(|| Some(self.flag_word(locals, part)?.test(self.tested_bits(call?, argument, 4)?)));
                if let Some(test) = test { out.extend(test); } else { self.expression(locals, part, out); }
            }
        }
        out.push(Cow::Borrowed(")"));
    }

    /// Tokens as written, with constants filled in and parentheses reduced.
    fn plain(&self, locals: &Locals<'a>, t: &[Token<'a>], out: &mut Vec<Text<'a>>) {
        let mut i = 0;
        while i < t.len() { i = self.token(locals, t, i, out); }
    }

    /// One token of [`Self::plain`]; returns the next index.
    fn token(&self, locals: &Locals<'a>, t: &[Token<'a>], i: usize, out: &mut Vec<Text<'a>>) -> usize {
        if let (TC_GEN, Some(value), Some([open, close])) = (t[i].text, &self.tc_gen, t.get(i + 1..i + 3)) {
            if open.text == "(" && close.text == ")" && !(i > 0 && t[i - 1].text == "uint") {
                out.push(Cow::Owned(value.clone()));
                return i + 3;
            }
        }
        if t[i].text == "(" {
            if let Some(end) = matching(t, i, "(", ")") {
                self.parentheses(locals, t, i, end, out);
                return end + 1;
            }
        }
        out.push(self.word(locals, t, i));
        i + 1
    }

    /// Reduces an expression into `out`; `Some` if it is a constant bool.
    fn expression(&self, locals: &Locals<'a>, t: &[Token<'a>], out: &mut Vec<Text<'a>>) -> Option<bool> {
        let from = out.len();
        // A conditional or an assignment binds looser than the logic below.
        if split(t, "?").len() > 1 || split(t, "=").len() > 1 { self.plain(locals, t, out); return None; }
        for (op, absorbing) in [("||", true), ("&&", false)] {
            let parts = split(t, op);
            if parts.len() < 2 { continue; }
            for part in parts {
                let before = out.len();
                if before > from { out.push(Cow::Borrowed(op)); }
                match self.expression(locals, part, out) {
                    // Later operands never run. Earlier ones only matter if
                    // they do more than give a value.
                    Some(value) if value == absorbing => {
                        if pure(&out[from..before]) { return constant(value, from, out); }
                        return None;
                    }
                    Some(_) => out.truncate(before),
                    None => {}
                }
            }
            return if out.len() == from { constant(!absorbing, from, out) } else { None };
        }
        let enclosed = |t: &[Token<'a>]| t.first().is_some_and(|x| x.text == "(") && matching(t, 0, "(", ")") == Some(t.len() - 1);
        match t {
            [not, rest @ ..] if not.text == "!" && (rest.len() == 1 || enclosed(rest)) => {
                if let Some(value) = self.expression(locals, rest, out) { return constant(!value, from, out); }
                out.insert(from, Cow::Borrowed("!"));
                return None;
            }
            _ if enclosed(t) => {
                self.parentheses(locals, t, 0, t.len() - 1, out);
                if let [_, value, _] = &out[from..] {
                    if let Ok(value) = value.parse() { return constant(value, from, out); }
                }
                return None;
            }
            _ => {}
        }
        self.plain(locals, t, out);
        if let [value] = &out[from..] { return value.parse().ok(); }
        // `==` and `!=` between two constants.
        let side = |s: &[Text<'a>]| match s {
            [v] => number(v),
            [open, v, close] if open == "(" && close == ")" => number(v),
            _ => None,
        };
        let at = from + out[from..].iter().position(|x| x == "==" || x == "!=")?;
        let equal = side(&out[from..at])? == side(&out[at + 1..])?;
        constant(equal == (out[at] == "=="), from, out)
    }

    /// Statements, without the branches the settings rule out or anything
    /// after a certain `return`. True if the statements always return.
    fn statements(&self, locals: &mut Locals<'a>, t: &[Token<'a>], out: &mut Vec<Text<'a>>) -> Option<bool> {
        let mut i = 0;
        while i < t.len() {
            match t[i].text {
                "{" => {
                    let end = matching(t, i, "{", "}")?;
                    out.push(Cow::Borrowed("{"));
                    let returns = self.statements(locals, &t[i + 1..end], out)?;
                    out.push(Cow::Borrowed("}"));
                    if returns { return Some(true); }
                    i = end + 1;
                }
                // A loop body may not run, or be left early.
                "for" | "while" => {
                    let close = matching(t, i + 1, "(", ")")?;
                    let end = statement_end(t, close + 1)?;
                    self.plain(locals, &t[i..=close], out);
                    self.statements(locals, &t[close + 1..end], out)?;
                    i = end;
                }
                // Labels decide what runs here: keep these whole.
                "switch" | "do" => {
                    let open = i + t[i..].iter().position(|x| x.text == "{")?;
                    let end = matching(t, open, "{", "}")?;
                    self.plain(locals, &t[i..=end], out);
                    i = end + 1;
                }
                "if" => {
                    let close = matching(t, i + 1, "(", ")")?;
                    let then_end = statement_end(t, close + 1)?;
                    let otherwise = t.get(then_end).is_some_and(|x| x.text == "else");
                    let end = if otherwise { statement_end(t, then_end + 1)? } else { then_end };
                    let mut condition = Vec::new();
                    let returns = match self.expression(locals, &t[i + 2..close], &mut condition) {
                        Some(true) => self.statements(locals, &t[close + 1..then_end], out)?,
                        Some(false) if otherwise => self.statements(locals, &t[then_end + 1..end], out)?,
                        // Still a statement: this may be the body of an `else`.
                        Some(false) => { out.extend(["{", "}"].map(Cow::Borrowed)); false }
                        None => {
                            out.extend(["if", "("].map(Cow::Borrowed));
                            out.append(&mut condition);
                            out.push(Cow::Borrowed(")"));
                            let first = self.statements(locals, &t[close + 1..then_end], out)?;
                            otherwise && {
                                out.push(Cow::Borrowed("else"));
                                self.statements(locals, &t[then_end + 1..end], out)? && first
                            }
                        }
                    };
                    if returns { return Some(true); }
                    i = end;
                }
                "let" | "var" if t.get(i + 2).is_some_and(|x| x.text == "=") => {
                    let end = statement_end(t, i)?;
                    let (name, value) = (t[i + 1].text, &t[i + 3..end - 1]);
                    out.extend([t[i].text, name, "="].map(Cow::Borrowed));
                    let fixed = self.expression(locals, value, out);
                    out.push(Cow::Borrowed(";"));
                    if t[i].text == "let" && !locals.ambiguous.contains(name) {
                        if let Some(value) = fixed {
                            locals.constants.insert(name, if value { "true" } else { "false" });
                        } else if let ([read, ..], Some(_)) = (value, self.flag_word(locals, value)) {
                            let read = locals.flags.get(read.text).copied().unwrap_or(read.text);
                            locals.flags.insert(name, read);
                        }
                    }
                    i = end;
                }
                "return" => {
                    let end = statement_end(t, i)?;
                    out.push(Cow::Borrowed("return"));
                    self.expression(locals, &t[i + 1..end - 1], out);
                    out.push(Cow::Borrowed(";"));
                    return Some(true);
                }
                _ => i = self.token(locals, t, i, out),
            }
        }
        Some(false)
    }

    fn function(&self, t: &[Token<'a>]) -> Option<Vec<Text<'a>>> {
        let mut out = Vec::with_capacity(t.len());
        self.statements(&mut Locals::new(t), t, &mut out)?;
        drop_unused(&mut out);
        Some(out)
    }
}

/// Replaces what was written since `from` with a constant.
fn constant(value: bool, from: usize, out: &mut Vec<Text<'_>>) -> Option<bool> {
    out.truncate(from);
    out.push(Cow::Borrowed(if value { "true" } else { "false" }));
    Some(value)
}

/// The name a global declaration introduces, if it is a plain single one.
fn declared<'a>(t: &[Token<'a>]) -> Option<&'a str> {
    let mut i = 0;
    while t.get(i)?.text == "[" { i = matching(t, i, "[", "]")? + 1; }
    if t[i].text == "struct" {
        return (t.get(i + 2)?.text == "{" && t.len() > 4 && t[t.len() - 2].text == "}").then_some(t[i + 1].text);
    }
    if t[i].text.starts_with('#') { return t[i].text.split_whitespace().nth(1); }
    let mut angle = 0usize;
    let mut name = None;
    while i < t.len() {
        match t[i].text {
            "<" => angle += 1,
            ">" => angle = angle.checked_sub(1)?,
            ">>" => angle = angle.checked_sub(2)?,
            _ if angle > 0 => {}
            "=" | ":" | "[" | ";" => return name,
            text if ident(text) => name = Some(text),
            _ => return None,
        }
        i += 1;
    }
    None
}

/// The members of a plain struct: the token index after each, and its name.
fn members<'a>(t: &[Token<'a>]) -> Option<Vec<(usize, &'a str)>> {
    let (mut result, mut start) = (Vec::new(), 3);
    for i in 3..t.len() - 2 {
        if matches!(t[i].text, "(" | "{" | ":" | "=" | ",") { return None; }
        if t[i].text == ";" {
            let name = t[start..i].iter().take_while(|x| x.text != "[").filter(|x| ident(x.text)).last()?.text;
            result.push((i + 1, name));
            start = i + 1;
        }
    }
    (start == t.len() - 2).then_some(result)
}

/// The source of the program `entry` is under these settings. It needs none of
/// them defined.
pub(super) fn reduce(source: &str, entry: &str, defines: &BTreeMap<String, String>) -> Option<Reduced> {
    let (index, tokens) = Index::parse(source)?;
    let (t, moved) = join(source, &tokens);
    // Anything but the settings below would have to be defined as well.
    if !defines.keys().all(|name| index.override_names.contains_key(name)) { return None; }
    let span = |i: usize| &t[moved[index.items[i].span.0]..moved[index.items[i].span.1]];

    // Settings: `#ifndef DJK_X / #define DJK_X default / #endif`, then
    // `static const T X = DJK_X;`.
    let mut defaults: HashMap<&str, &str> = HashMap::new();
    for i in 0..index.items.len() {
        if let [guard, define, _] = span(i) {
            if guard.text.starts_with("#ifndef") && define.text.starts_with("#define") {
                let mut words = define.text.split_whitespace().skip(1);
                if let (Some(name), Some(value)) = (words.next(), words.next()) { defaults.insert(name, value); }
            }
        }
    }
    let mut reducer = Reducer { settings: HashMap::new(), uints: HashMap::new(), flags: HashMap::new(), tc_gen: None, bodies: HashMap::new() };
    for (name, items) in &index.by_name {
        let mut bodies = items.iter().filter(|&&i| index.items[i].body);
        if let (Some(&body), None) = (bodies.next(), bodies.next()) { reducer.bodies.insert(name, span(body)); }
    }
    let mut names: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut setting_items = BTreeSet::new();
    let mut late: HashMap<&str, (usize, u32)> = HashMap::new();
    let mut todo = Vec::new();
    for i in 0..index.items.len() {
        let item = span(i);
        if let [stat, cons, ty, name, equals, value, _] = item {
            if stat.text == "static" && cons.text == "const" && equals.text == "=" {
                if index.override_names.get(value.text).is_some_and(|setting| setting == name.text) {
                    let value = defines.get(value.text).map(String::as_str).or_else(|| defaults.get(value.text).copied())?;
                    let value = if ty.text == "uint" { format!("{}u", number(value)?) } else { value.to_owned() };
                    setting_items.insert(i);
                    let open = LATE.iter().position(|&late| late == name.text).and_then(|id| Some((id, match &*value {
                        "false" => 0,
                        "true" => 1,
                        value => number(value)?,
                    }))).filter(|&(id, value)| LATE[id] != "MATERIAL_KEY_TC_GEN" || value != RUNTIME_TC_GEN);
                    if let Some(open) = open { late.insert(name.text, open); } else { reducer.settings.insert(name.text, value); }
                } else if let (true, Some(value)) = (ty.text == "uint", number(value.text)) {
                    reducer.uints.insert(name.text, value);
                }
            }
        }
        // Settings are filled in, and guard regions are active by definition.
        if item[0].text.starts_with("#ifndef") || item[0].text.starts_with("#endif") || index.items[i].name.is_some() { continue; }
        match declared(item) {
            Some(name) => names.entry(name).or_default().push(i),
            None => todo.push(i),
        }
    }
    let same = |name: &str, expected: &str| reducer.bodies.get(name).is_some_and(|body| {
        let mut words = body.iter().map(|x| x.text);
        expected.split(' ').all(|word| words.next() == Some(word))
    });
    let value = |name: &str| late.get(name).map(|&(_, value)| value)
        .or_else(|| reducer.settings.get(name).and_then(|value| number(value)));
    let mut flags = HashMap::new();
    for (name, component, bits, mask) in FLAG_READS {
        if same(name, &format!("uint {name} ( ) {{ return ( material . header . {component} & ~ {mask} ) | ( {bits} & {mask} ) ; }}")) {
            if let (Some(value), Some(known)) = (value(bits), value(mask)) {
                flags.insert(name, Flags { value: value & known, known, component, late: late.contains_key(bits).then_some(bits) });
            }
        }
    }
    let tc_gen = value("MATERIAL_KEY_TC_GEN").filter(|&value| value != RUNTIME_TC_GEN && same(TC_GEN,
        "uint material_tc_gen ( ) { if ( ( MATERIAL_KEY_TC_GEN != 4294967295u ) ) { return MATERIAL_KEY_TC_GEN ; }"))
        .map(|value| if late.contains_key("MATERIAL_KEY_TC_GEN") { "MATERIAL_KEY_TC_GEN".to_owned() } else { format!("{value}u") });
    reducer.flags = flags;
    reducer.tc_gen = tc_gen;

    let entries = index.by_name.get(entry)?;
    if !entries.iter().any(|&i| index.items[i].body) { return None; }
    todo.extend(entries.iter().copied());
    let mut reached: BTreeMap<usize, Vec<Text<'_>>> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut open = BTreeSet::new();
    while let Some(i) = todo.pop() {
        if reached.contains_key(&i) { continue; }
        let item = span(i);
        let text = if let Some(&(id, _)) = setting_items.contains(&i).then(|| late.get(item[3].text)).flatten() {
            open.insert(id);
            let default = if item[2].text == "bool" { "false" } else { "0u" };
            vec![Cow::Owned(format!("[[vk::constant_id({id})]] const {} {} = {default};", item[2].text, item[3].text))]
        } else if setting_items.contains(&i) {
            // Read by something copied as it stands.
            let mut text: Vec<Text<'_>> = item.iter().map(|x| Cow::Borrowed(x.text)).collect();
            text[5] = Cow::Owned(reducer.settings[item[3].text].clone());
            text
        } else if index.items[i].body {
            reducer.function(item)?
        } else {
            item.iter().map(|x| Cow::Borrowed(x.text)).collect()
        };
        for word in text.iter().flat_map(|word| names_in(word)) {
            if !seen.insert(word.to_owned()) { continue; }
            todo.extend(names.get(word).into_iter().flatten());
            todo.extend(index.by_name.get(word).into_iter().flatten());
        }
        reached.insert(i, text);
    }

    let mut uses: HashMap<&str, usize> = HashMap::new();
    for word in reached.values().flatten().flat_map(|word| names_in(word)) { *uses.entry(word).or_default() += 1; }
    let mut buffers: HashMap<&str, usize> = HashMap::new();
    for text in reached.values() {
        for w in text.windows(4).filter(|w| w[0] == "ConstantBuffer" && w[1] == "<" && w[3] == ">") { *buffers.entry(&*w[2]).or_default() += 1; }
    }
    let mut out = String::new();
    for (&i, text) in &reached {
        let item = span(i);
        // A uniform block ends at the last member anything names, so a field
        // appended to it concerns only the stages that read it. Only for a type
        // used as nothing but a constant buffer, where no other offset moves.
        let mut text = &text[..];
        let mut cut = false;
        if item[0].text == "struct" && uses[item[1].text] == 1 + buffers.get(item[1].text).copied().unwrap_or(0) {
            if let Some(members) = members(item) {
                let own = |name: &str| text.iter().filter(|word| *word == name).count();
                let keep = members.iter().rposition(|&(_, name)| uses[name] > own(name)).unwrap_or(0);
                if keep + 1 < members.len() { text = &text[..members[keep].0]; cut = true; }
            }
        }
        let mut last = "";
        for word in text {
            let line = word.starts_with('#');
            if line || last.starts_with('#') { out.push('\n'); }
            else if !(last == "[" && word == "[" || last == "]" && word == "]") { out.push(' '); }
            out.push_str(word);
            last = word;
        }
        if cut { out.push_str(" } ;"); }
        out.push('\n');
    }
    let late = open.into_iter().map(|id| (id as u32, late[LATE[id]].1)).collect();
    Some(Reduced { source: out, late })
}
