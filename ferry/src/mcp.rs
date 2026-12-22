//! Ferry for AI agents, over MCP. The person who starts it chooses one folder, and an agent can't reach any other.
//!
//! It speaks 2026-07-28, answers apps on older versions, and has the Events extension (SEP-3415) for what's new.
use crate::{
    R,
    actions::{self, Action, Asked, Kind},
    shelf::Shelf,
};
use serde_json::{Map, Value, json};
use std::{
    io::{BufRead, Write},
    path::Path,
};

const NOW: &str = "2026-07-28";
const OLD: [&str; 2] = ["2025-11-25", "2025-06-18"];
const EVENTS: &str = "io.modelcontextprotocol/events";
/// Every kind of news, and what it says.
const NEWS: [(&str, &str); 3] = [
    ("work.added", "A new work is on the shelf"),
    ("work.removed", "A work is gone from the shelf"),
    ("page.damaged", "Pages changed on the disk, and nobody edited them"),
];

/// A JSON-RPC error: its number, its words, and anything a program needs to know.
struct Wrong(i64, String, Value);
impl Wrong {
    fn told(why: impl ToString) -> Wrong {
        Wrong(-32602, why.to_string(), Value::Null)
    }
}
type Said = Result<Value, Wrong>;

pub(crate) fn run(folder: &Path, home: &Path) -> R<()> {
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let reply = match serde_json::from_str::<Value>(&line?) {
            Err(_) => json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Not JSON" } }),
            Ok(m) => {
                let Some(id) = m.get("id") else { continue };
                match answer(&m, folder, home) {
                    Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                    Err(Wrong(code, message, data)) => {
                        let mut error = json!({ "code": code, "message": message });
                        if !data.is_null() {
                            error["data"] = data;
                        }
                        json!({ "jsonrpc": "2.0", "id": id, "error": error })
                    }
                }
            }
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}

fn about() -> Value {
    json!({ "name": "ferry", "version": env!("CARGO_PKG_VERSION") })
}
fn can() -> Value {
    json!({ "tools": {}, "extensions": { EVENTS: {} } })
}
fn done(mut result: Value) -> Said {
    result["resultType"] = "complete".into();
    result["_meta"] = json!({ "io.modelcontextprotocol/serverInfo": about() });
    Ok(result)
}
/// Says how long an answer stays true. These only change when the program does.
fn lasting(mut result: Value) -> Said {
    result["ttlMs"] = 3_600_000.into();
    result["cacheScope"] = "public".into();
    done(result)
}

fn answer(m: &Value, folder: &Path, home: &Path) -> Said {
    let p = &m["params"];
    let version = &p["_meta"]["io.modelcontextprotocol/protocolVersion"];
    if !version.is_null() && version != NOW {
        let data = json!({ "supported": [NOW], "requested": version });
        return Err(Wrong(-32022, "Unsupported protocol version".into(), data));
    }
    let failed = |e: Box<dyn std::error::Error + Send + Sync>| Wrong(-32603, e.to_string(), Value::Null);
    match m["method"].as_str().unwrap_or("") {
        "initialize" => {
            let version = OLD.into_iter().find(|v| p["protocolVersion"] == *v).unwrap_or(OLD[0]);
            Ok(json!({ "protocolVersion": version, "capabilities": can(), "serverInfo": about() }))
        }
        "ping" => Ok(json!({})),
        "server/discover" => lasting(json!({ "supportedVersions": [NOW], "capabilities": can() })),
        "tools/list" => lasting(json!({ "tools": actions::ALL.iter().map(tool).collect::<Vec<_>>() })),
        "tools/call" => {
            let name = p["name"].as_str().unwrap_or("");
            let action = actions::find(name).ok_or_else(|| Wrong::told(format!("Unknown tool: {name}")))?;
            let told = p["arguments"].as_object().cloned().unwrap_or_default();
            allowed(action, &told).map_err(Wrong::told)?;
            let (data, wrong) = match (action.run)(&Asked { folder, home, told: &told, say: &|_| {} }) {
                Ok(a) => (a.data, false),
                Err(e) => (json!({ "error": e.to_string() }), true),
            };
            let text = data.to_string();
            done(json!({ "content": [{ "type": "text", "text": text }], "structuredContent": data, "isError": wrong }))
        }
        "events/list" => lasting(json!({ "events": NEWS.iter().map(|(name, says)| json!({
            "name": name, "description": says, "delivery": ["poll"],
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "payloadSchema": { "type": "object" }
        })).collect::<Vec<_>>() })),
        "events/poll" => poll(p, &Shelf::open(home, folder).map_err(failed)?),
        _ => Err(Wrong(-32601, "Method not found".into(), Value::Null)),
    }
}

fn tool(a: &Action) -> Value {
    let mut properties = Map::new();
    for need in a.needs {
        let kind = match need.kind {
            Kind::Text => json!({ "type": "string", "description": need.says }),
            Kind::Number => json!({ "type": "integer", "minimum": 0, "description": need.says }),
            Kind::Yes => json!({ "type": "boolean", "description": need.says }),
        };
        properties.insert(need.name.into(), kind);
    }
    let must: Vec<&str> = a.needs.iter().filter(|n| n.must).map(|n| n.name).collect();
    json!({
        "name": a.name,
        "description": a.says,
        "inputSchema": { "type": "object", "properties": properties, "required": must, "additionalProperties": false },
        "annotations": { "readOnlyHint": !a.changes, "destructiveHint": false, "openWorldHint": a.name == "copy" }
    })
}
/// Whether an action was told what it needs, and nothing it doesn't understand.
fn allowed(a: &Action, told: &Map<String, Value>) -> Result<(), String> {
    for (name, value) in told {
        let need = a.needs.iter().find(|n| n.name == name).ok_or_else(|| format!("{} doesn't take {name}", a.name))?;
        let fits = match need.kind {
            Kind::Text => value.is_string(),
            Kind::Number => value.is_u64(),
            Kind::Yes => value.is_boolean(),
        };
        if !fits {
            return Err(format!("{name} is the wrong kind of thing"));
        }
    }
    let missing = a.needs.iter().find(|n| n.must && !told.contains_key(n.name));
    missing.map_or(Ok(()), |n| Err(format!("{} needs {}", a.name, n.name)))
}

/// News of one kind since a cursor. The cursor is the number of the last news seen, so nothing is remembered here.
fn poll(p: &Value, shelf: &Shelf) -> Said {
    let failed = |e: Box<dyn std::error::Error + Send + Sync>| Wrong(-32603, e.to_string(), Value::Null);
    let name = p["name"].as_str().unwrap_or("");
    if !NEWS.iter().any(|(n, _)| *n == name) {
        return Err(Wrong(-32023, format!("There is no event called {name}"), json!({ "kind": "event" })));
    }
    let (first, last) = shelf.news_ends().map_err(failed)?;
    let after = match &p["cursor"] {
        Value::Null => last,
        c => c.as_str().and_then(|c| c.parse().ok()).ok_or_else(|| Wrong::told("That cursor isn't one of ours"))?,
    };
    // Older news than we keep, or a cursor from an index that was thrown away.
    let truncated = after + 1 < first || after > last;
    let after = if after > last { last } else { after };
    let most = p["maxEvents"].as_u64().map_or(50, |n| n.clamp(1, 500) as usize);
    let all = shelf.news(after, most).map_err(failed)?;
    let cursor = all.last().map_or(after, |n| n.id);
    let event = |n: &crate::shelf::News| json!({ "eventId": n.id.to_string(), "name": n.kind, "timestamp": n.at, "data": n.about });
    let events: Vec<Value> = all.iter().filter(|n| n.kind == name).map(event).collect();
    done(json!({
        "events": events, "cursor": cursor.to_string(), "truncated": truncated, "hasMore": cursor < last, "nextPollMs": 30_000
    }))
}
