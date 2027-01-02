//! Turns `spec/format.json` into the types the core uses.
use crate::{Any, title};
use serde_json::{Map, Value};

/// The lists the core opens and signs, and what's inside them.
const SHAPES: [&str; 9] = ["latest", "line", "release", "about", "file", "whole", "library", "item", "place"];

/// Whose types these are. The core has only what every reader needs.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Part {
    Core,
    Discussion,
    Renewal,
}

pub(crate) fn rust(format: &str, part: Part) -> Any<String> {
    let format: Value = serde_json::from_str(format)?;
    let imports = match part {
        Part::Discussion => "use alloc::string::String;\nuse ferry_core::{Place, Print, PublicKey, list::List};",
        Part::Renewal => "use alloc::string::String;\nuse ferry_core::{Print, PublicKey, list::List};",
        Part::Core => "use crate::{Kind, Print, PublicKey, list::List};\nuse alloc::{string::String, vec::Vec};",
    };
    let mut out = format!(
        "//! Every list a key can sign. Made from `spec/format.json` by `cargo gate make`. Don't edit it here.\n{imports}\nuse serde::{{Deserialize, Serialize}};\n"
    );
    // Keep each field beside its description and give every optional field the same wire behaviour.
    out += r#"
macro_rules! shape {
    ($name:ident $(+ $extra:ident)*, $doc:literal, $(@list($kind:literal, $most:literal $(, |$this:ident| $check:expr)?))?
        $($(#[$attr:meta])* $field:ident: $ty:ty $([$default:ident])? => $what:literal,)*) => {
        #[doc = $doc]
        #[derive(Clone, PartialEq, Debug, Serialize, Deserialize $(, $extra)*)]
        pub struct $name {
            $(#[doc = $what]
            $(#[$attr])*
            $(#[serde($default, skip_serializing_if = "Option::is_none")])?
            pub $field: $ty,)*
        }
        $(impl List for $name {
            const KIND: &'static str = $kind;
            const MOST: u64 = $most;
            fn by(&self) -> PublicKey { self.by }
            $(fn sound(&$this) -> bool { $check })?
        })?
    };
}
"#;
    let shapes = match part {
        Part::Core => &SHAPES[..],
        Part::Discussion => &["comment", "response", "decision", "note"],
        Part::Renewal => &["build"],
    };
    for &shape in shapes {
        let fields = format["lists"][shape]["fields"].as_object().ok_or_else(|| format!("{shape} has no fields"))?;
        out += &type_of(shape, &format, fields)?;
    }
    Ok(out)
}

fn type_of(shape: &str, format: &Value, fields: &Map<String, Value>) -> Any<String> {
    let list = &format["lists"][shape];
    let name = title(shape);
    let extra = if fields.values().all(|about| about["optional"] == true) { " + Default" } else { "" };
    let mut out = format!("\nshape! {{\n    {name}{extra}, {:?},\n", format!("{}.", text(list, "what")?));
    let check = sound(shape, &format["lists"]);
    if let Some(most) = list["most"].as_u64() {
        let body = check.as_ref().map_or_else(String::new, |c| format!(", |self| {c}"));
        out += &format!("    @list({shape:?}, {most}{body})\n");
    }
    for (field, about) in fields.iter().filter(|(field, _)| !matches!(field.as_str(), "v" | "kind")) {
        if field == "type" {
            out += "    #[serde(rename = \"type\")]\n";
        }
        let kind = kind(about)?;
        let kind = if about["optional"] == true { format!("Option<{kind}> [default]") } else { kind };
        let doc = format!("{}.", text(about, "what")?);
        out += &format!("    {}: {kind} => {doc:?},\n", safe(field));
    }
    out += "}\n";
    if list["most"].is_null()
        && let Some(check) = check
    {
        out += &format!("impl {name} {{\n    fn sound(&self) -> bool {{\n        {check}\n    }}\n}}\n");
    }
    Ok(out)
}

/// Every limit on this shape, as one Rust expression, or nothing if it has none.
fn sound(shape: &str, lists: &Value) -> Option<String> {
    if matches!(shape, "comment" | "response" | "decision" | "note" | "build") {
        return Some("self.valid()".into());
    }
    let mut all = vec![];
    for (field, about) in lists[shape]["fields"].as_object()? {
        let (own, list) = (safe(field), about.get("list"));
        let (least, most) = (about["least"].as_u64(), about["most"].as_u64());
        if let (Some(least), Some(most)) = (least, most) {
            let len = if list.is_some() { ".len()" } else { "" };
            all.push(if about["optional"] == true {
                format!("self.{own}.as_ref().is_none_or(|it| ({least}..={most}).contains(&it{len}))")
            } else {
                format!("({least}..={most}).contains(&self.{own}{len})")
            });
        }
        let inside = list.and_then(Value::as_str).filter(|l| SHAPES.contains(l));
        if let Some(inside) = inside.filter(|inside| sound(inside, lists).is_some()) {
            all.push(format!("self.{own}.iter().all({}::sound)", title(inside)));
        }
        // A rule about the whole list, which the core has by this name.
        if let Some(law) = about["law"].as_str() {
            all.push(format!("crate::kind::{law}(&self.{own}).is_some()"));
        }
    }
    // The way `cargo fmt` would write it.
    let long = all.iter().map(|one| one.len() + 4).sum::<usize>() > 110;
    (!all.is_empty()).then(|| all.join(if long { "\n            && " } else { " && " }))
}

fn kind(about: &Value) -> Any<String> {
    let rust = |word: &str| match word {
        "text" | "web" => Some("String".to_string()),
        "count" => Some("u64".into()),
        "key" => Some("PublicKey".into()),
        "print" => Some("Print".into()),
        "kind" => Some("Kind".into()),
        shape if SHAPES.contains(&shape) => Some(title(shape)),
        _ => None,
    };
    let list = about["list"].as_str().and_then(rust).map(|inside| format!("Vec<{inside}>"));
    list.or_else(|| about["type"].as_str().and_then(rust)).ok_or_else(|| format!("no Rust type for {about}").into())
}
fn safe(field: &str) -> &str {
    if field == "type" { "kind" } else { field }
}
fn text<'a>(of: &'a Value, field: &str) -> Any<&'a str> {
    of[field].as_str().map(|s| s.trim_end_matches('.')).ok_or_else(|| format!("{field} is missing in {of}").into())
}
