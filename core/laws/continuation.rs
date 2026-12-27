//! A restored view is local. A reviewed handoff contains only its public anchor.
use ferry_continuation::{Checkpoint, MAX_BYTES, passage};
use ferry_core::Print;
use serde_json::json;

#[test]
fn only_the_reviewed_anchor_and_recipient_leave_a_window() -> Result<(), &'static str> {
    let release = Print::of(b"comic");
    let to = Print::of(b"recipient");
    let mut view = json!({"version":1,"intent":"draft","primary":{"release":release,"place":"2"},"draft":"private"});
    let original = Checkpoint::decode(view.to_string().as_bytes())?;
    let upgraded = original.encode()?;
    assert_eq!(Checkpoint::decode(&upgraded)?.encode()?, upgraded);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&upgraded).ok().map(|v| v["version"].clone()),
        Some(json!(2))
    );
    let public = original.project(to)?;
    for text in ["path /tmp/private", "search", "credential", "quotation"] {
        view["draft"] = json!(text);
        assert_eq!(Checkpoint::decode(view.to_string().as_bytes())?.project(to)?, public);
    }
    assert_ne!(original.project(release)?, public);
    let expected = json!({"version":1,"recipient":to,"primary":{"release":release,"place":"2"}});
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&public).ok(), Some(expected));
    Ok(())
}

#[test]
fn unsupported_or_inconsistent_state_cannot_become_a_command() {
    let anchor = json!({"release": Print::of(b"comic"), "place":"2"});
    let ok = json!({"version":2,"intent":"preview","primary":anchor});
    for bad in [
        json!({"version":3}),
        json!({"intent":"pair"}),
        json!({"intent":"draft"}),
        json!({"intent":"compare"}),
        json!({"draft":"ignored"}),
        json!({"secondary":anchor}),
        json!({"primary":{"release":"not a release","place":"2"}}),
        json!({"primary":{"release":Print::of(b"x"),"place":"0"}}),
        json!({"primary":{"release":Print::of(b"x"),"place":"1","selection":[9999,0,10001,10]}}),
    ] {
        let mut v = ok.clone();
        for (key, value) in bad.as_object().into_iter().flatten() {
            v[key] = value.clone();
        }
        assert!(Checkpoint::decode(v.to_string().as_bytes()).is_err());
    }
    assert!(Checkpoint::decode(&vec![b' '; MAX_BYTES + 1]).is_err());
    assert!(Checkpoint::decode(&[b'['; 500]).is_err());
}

#[test]
fn published_handoff_reopens_only_as_a_preview() -> Result<(), &'static str> {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../spec/continuation/cases.json")).map_err(|_| "cases")?;
    let parse = |raw: &[u8]| serde_json::from_slice::<serde_json::Value>(raw).map_err(|_| "invalid fixture");
    let upgrade = Checkpoint::decode(cases["original"].to_string().as_bytes())?;
    assert_eq!(parse(&upgrade.encode()?)?, cases["upgraded"]);
    let selected = Checkpoint::decode(cases["selected"].to_string().as_bytes())?;
    let recipient =
        Print::read(cases["public"]["recipient"].as_str().ok_or("no recipient")?).ok_or("invalid recipient")?;
    let bytes = selected.project(recipient)?;
    assert_eq!(parse(&bytes)?, cases["public"]);
    let received = Checkpoint::receive(&bytes, recipient)?;
    assert_eq!(parse(&received.encode()?)?, cases["received"]);
    assert_eq!(received.project(recipient)?, bytes);
    assert!(Checkpoint::receive(&bytes, Print::of(b"different")).is_err());
    for selection in [json!(null), json!([0, 0, 0, 5]), json!([5, 6, 1, 2]), json!([0, 0, 3, 10001])] {
        let mut bad = cases["public"].clone();
        bad["primary"]["selection"] = selection;
        assert!(Checkpoint::receive(bad.to_string().as_bytes(), recipient).is_err());
    }
    for place in [" 3", "0", "5001", r#"{"file":3,"private":"draft"}"#] {
        let mut bad = cases["public"].clone();
        bad["primary"]["place"] = json!(place);
        assert!(Checkpoint::receive(bad.to_string().as_bytes(), recipient).is_err());
    }
    Ok(())
}

#[test]
fn redelivered_handoffs_keep_the_same_preview_across_source_activities() -> Result<(), &'static str> {
    let recipient = Print::of(b"reader");
    let primary = json!({"release":Print::of(b"comic"),"place":"3","selection":[2,3,100,200]});
    let preview = json!({"version":2,"intent":"preview","primary":primary});
    let expected = Checkpoint::decode(preview.to_string().as_bytes())?.encode()?;
    for source in [
        json!({"version":2,"intent":"read","primary":primary}),
        json!({"version":2,"intent":"compare","primary":primary,"secondary":{"release":Print::of(b"other"),"place":"1"}}),
        json!({"version":2,"intent":"draft","primary":primary,"draft":"private"}),
        preview,
    ] {
        let local = Checkpoint::decode(source.to_string().as_bytes())?;
        let bytes = local.project(recipient)?;
        for _ in 0..3 {
            let received = Checkpoint::receive(&bytes, recipient)?;
            assert_eq!(received.encode()?, expected);
            assert_eq!(received.project(recipient)?, bytes);
            assert!(Checkpoint::receive(&bytes, Print::of(b"other reader")).is_err());
        }
    }
    Ok(())
}

#[test]
fn positional_arrays_are_not_named_records_or_anchors() {
    let release = Print::of(b"comic");
    let to = Print::of(b"recipient");
    let anchor = json!({"release":release,"place":"1"});
    let tuple = json!([release, "1", [1, 2, 3, 4]]);
    let misplaced = [
        json!([2, "read", anchor, null, null]),
        json!({"version":2,"intent":"read","primary":tuple}),
        json!({"version":2,"intent":"compare","primary":anchor,"secondary":tuple}),
    ];
    for bad in misplaced {
        assert!(Checkpoint::decode(bad.to_string().as_bytes()).is_err(), "{bad}");
    }
    for bad in [json!([1, to, anchor]), json!({"version":1,"recipient":to,"primary":tuple})] {
        assert!(Checkpoint::receive(bad.to_string().as_bytes(), to).is_err(), "{bad}");
    }
}

#[test]
fn limits_apply_to_bytes_and_shape_even_if_json_would_otherwise_parse() -> Result<(), &'static str> {
    let to = Print::of(b"recipient");
    let mut record = json!({"version":2, "intent":"draft", "draft":"é".repeat(4096),
        "primary":{"release":Print::of(b"comic"),"place":"2"}});
    let mut raw = record.to_string().into_bytes();
    raw.resize(MAX_BYTES, b' ');
    let valid = Checkpoint::decode(&raw)?;
    raw.push(b' ');
    assert!(Checkpoint::decode(&raw).is_err());
    let mut preview = valid.project(to)?;
    preview.resize(512, b' ');
    Checkpoint::receive(&preview, to)?;
    preview.push(b' ');
    assert!(Checkpoint::receive(&preview, to).is_err());

    record["draft"] = json!(format!("{}x", "é".repeat(4096)));
    assert!(Checkpoint::decode(record.to_string().as_bytes()).is_err());
    record["draft"] = json!("short");
    record["primary"]["selection"] = json!(vec![0; 4000]);
    let wide = record.to_string();
    assert!(wide.len() < MAX_BYTES);
    assert!(Checkpoint::decode(wide.as_bytes()).is_err());
    let deep = format!(r#"{{"primary":{}0{}}}"#, "[".repeat(4000), "]".repeat(4000));
    assert!(deep.len() < MAX_BYTES);
    assert!(Checkpoint::decode(deep.as_bytes()).is_err());
    Ok(())
}

#[test]
fn a_fixed_public_anchor_has_identical_bytes_across_private_activities() -> Result<(), &'static str> {
    let release = Print::of(b"comic");
    let recipient = Print::of(b"recipient");
    for selection in [None, Some([0, 1, 9000, 10000])] {
        let mut primary = json!({"release":release,"place":"3"});
        if let Some(rectangle) = selection {
            primary["selection"] = json!(rectangle);
        }
        let expected = json!({"version":1,"recipient":recipient,"primary":primary});
        let mut bytes = None;
        for mut record in [
            json!({"intent":"read"}),
            json!({"intent":"preview"}),
            json!({"intent":"compare","secondary":{"release":Print::of(b"other edition"),"place":"4"}}),
            json!({"intent":"draft","draft":"path /private/book.cbz, search, token=synthetic, 「quoted words」"}),
        ] {
            record["version"] = json!(2);
            record["primary"] = primary.clone();
            let preview = Checkpoint::decode(record.to_string().as_bytes())?.project(recipient)?;
            assert_eq!(serde_json::from_slice::<serde_json::Value>(&preview).ok().as_ref(), Some(&expected));
            assert_eq!(bytes.get_or_insert_with(|| preview.clone()), &preview);
            assert_eq!(Checkpoint::receive(&preview, recipient)?.project(recipient)?, preview);
        }
        for key in ["draft", "secondary", "path", "quote", "search", "credential", "history", "stats"] {
            for nested in [false, true] {
                let mut bad = expected.clone();
                let target = if nested { &mut bad["primary"] } else { &mut bad };
                target[key] = json!("synthetic");
                assert!(Checkpoint::receive(bad.to_string().as_bytes(), recipient).is_err());
            }
        }
    }
    Ok(())
}

#[test]
fn only_a_unique_unchanged_page_in_a_newer_signed_revision_can_be_offered() {
    use ferry_core::{
        SecretKey,
        format::{File, Release},
        list,
    };
    let seal = |who, pages: &[u8], number, replaces| {
        let key = SecretKey::from_bytes([[who; 32]; 2]);
        let files = pages
            .iter()
            .map(|n| File {
                print: Print::of(&[*n]),
                bytes: 1,
                kind: ferry_core::Kind::read("image/png").unwrap(),
                wide: Some(12),
                tall: Some(16),
                whole: None,
                alt: None,
            })
            .collect();
        list::seal(
            &Release {
                by: key.public(),
                title: "Revisions".into(),
                files,
                number,
                replaces,
                note: None,
                was: None,
                docks: vec![],
                about: None,
            },
            &key,
        )
        .unwrap()
    };
    let old = seal(1, &[2, 7, 2], 1, None);
    let root = Some(Print::of(&old));
    let revised = seal(1, &[7, 2, 8], 2, root);
    let view = |intent: &str, page: &str| {
        Checkpoint::decode(
            json!({"version":2,"intent":intent,
            "primary":{"release":root,"place":page}})
            .to_string()
            .as_bytes(),
        )
        .unwrap()
    };
    let saved = view("read", "2");
    let found = saved.alternative(&old, &revised).unwrap();
    assert_eq!(found.release, Print::of(&revised));
    assert_eq!(found.page(), Some(1));
    assert!(saved.alternative(&revised, &old).is_none());
    assert!(view("read", "1").alternative(&old, &revised).is_none());
    assert!(view("read", "4").alternative(&old, &revised).is_none());
    assert!(view("preview", "2").alternative(&old, &revised).is_none());
    for wrong in [
        seal(1, &[7, 7], 2, root),
        seal(1, &[8, 9], 2, root),
        seal(2, &[7], 2, root),
        seal(1, &[7], 2, Some(Print::of(b"unrelated"))),
        seal(1, &[7], 1, None),
        old.clone(),
        revised[..revised.len() - 1].to_vec(),
    ] {
        assert!(saved.alternative(&old, &wrong).is_none());
    }
}

#[test]
fn a_private_passage_requires_its_original_offset_or_one_selected_revision() {
    let place = ferry_core::Place::read(r#"{"file":2,"part":"Text/一.xhtml","characters":3,"words":"船出"}"#).unwrap();
    let (saved, revised, other) = (Print::of(b"old"), Print::of(b"revised"), Print::of(b"other"));
    let find = |selected, release, text| passage(&place, saved, selected, release, 2, "Text/一.xhtml", text);
    // A crab, an e and a combining accent are three scalar values.
    assert_eq!(find(None, saved, "🦀e\u{301}船出、船出"), Some(3));
    assert_eq!(find(Some(revised), saved, "🦀e\u{301}船出、船出"), Some(3));
    assert_eq!(find(None, saved, "🦀é船出"), None);
    assert_eq!(find(Some(saved), saved, "🦀é船出"), None);
    assert_eq!(find(None, revised, "🦀e\u{301}船出"), None);
    assert_eq!(find(Some(revised), other, "🦀é船出"), None);
    assert_eq!(find(Some(revised), revised, "🦀é船出"), Some(2));
    assert_eq!(find(Some(revised), revised, "🦀e\u{301}船出、船出"), None);
    assert_eq!(find(Some(revised), revised, "岸"), None);
    for release in [saved, revised] {
        assert_eq!(passage(&place, saved, Some(revised), release, 1, "Text/一.xhtml", "abc船出"), None);
        assert_eq!(passage(&place, saved, Some(revised), release, 2, "text/一.xhtml", "abc船出"), None);
    }
}

#[test]
fn overlapping_quotations_are_ambiguous_only_for_private_relocation() {
    let saved = Print::of(b"old");
    let next = Print::of(b"new");
    let place = ferry_core::Place::read(r#"{"file":1,"part":"p","characters":1,"words":"船船"}"#).unwrap();
    assert_eq!(passage(&place, saved, None, saved, 1, "p", "船船船"), Some(1));
    assert_eq!(passage(&place, saved, Some(next), next, 1, "p", "船船船"), None);
    assert_eq!(place.find("船船船"), Some(1));
    assert_eq!(place.find("船船船船"), Some(1));
    let picture = ferry_core::Place::read("1").unwrap();
    assert_eq!(passage(&picture, saved, None, saved, 1, "p", "船船船"), None);
}
