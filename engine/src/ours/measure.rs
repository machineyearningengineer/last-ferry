// Measure sending owned shelf facts and rebuilding owned facts at the peer.
// The Protobuf variant is a sequence of length-delimited messages.
use super::{Fact, Ours, Print, PushFormat, R, compact::NAMES};
use prost::Message;
use std::{hint::black_box, time::Instant};

#[derive(Clone, PartialEq, Message)]
struct Record {
    #[prost(bytes = "vec", tag = "1")]
    about: Vec<u8>,
    #[prost(string, tag = "2")]
    what: String,
    #[prost(int64, tag = "3")]
    spot: i64,
    #[prost(string, tag = "4")]
    value: String,
    #[prost(int64, tag = "5")]
    at: i64,
    #[prost(uint32, tag = "6")]
    kind: u32,
}
fn sample(i: u32, mixed: bool) -> Fact {
    let about = Print::of(&i.to_le_bytes()).as_bytes().to_vec();
    let (what, spot, value) = match (mixed, i % 5) {
        (true, 0) => ("mark", 17, String::new()),
        (true, 1) => ("done", 0, "1".into()),
        (true, 2) => ("note", 0, format!("\"海\"\n{}", "read ".repeat(60))),
        _ => ("place", 0, (1 + i % 300).to_string()),
    };
    Fact { about, what: what.into(), spot, value, at: 1_800_000_000_000 + i64::from(i) }
}
#[test]
#[ignore = "run with --release and --nocapture for local timings"]
fn compare_push_formats() -> R<()> {
    let ours = Ours::from(&[3; 32])?;
    for (count, mixed) in [(1, false), (20000, false), (20000, true)] {
        let facts = (0..count).map(|i| sample(i, mixed)).collect::<Vec<_>>();
        let records = facts
            .iter()
            .map(|f| Record {
                about: f.about.clone(),
                what: f.what.clone(),
                spot: f.spot,
                value: f.value.clone(),
                at: f.at,
                kind: 0,
            })
            .collect::<Vec<_>>();
        let mut tagged = records.clone();
        for r in &mut tagged {
            if let Some(index) = NAMES.iter().position(|&name| name == r.what) {
                r.kind = index as u32 + 1;
                r.what.clear();
            }
        }
        for format in ["json", "cbor-text", "cbor", "protobuf-text", "protobuf"] {
            let input = if format == "protobuf" { &tagged } else { &records };
            let mut times = vec![];
            let mut size = 0;
            for _ in 0..21 {
                let start = Instant::now();
                let mut data = vec![];
                let got = match format {
                    "json" | "cbor" => {
                        let encoding = if format == "cbor" { PushFormat::Cbor } else { PushFormat::Json };
                        ours.push(facts.iter(), 16 << 20, encoding, |b| {
                            assert!(data.is_empty());
                            data.extend_from_slice(b);
                            Ok(())
                        })?;
                        size = data.len();
                        ours.open(data)?
                    }
                    "cbor-text" => {
                        data.push(2);
                        let mut enc = minicbor::Encoder::new(&mut data);
                        for f in &facts {
                            enc.array(5)?.bytes(&f.about)?.str(&f.what)?.i64(f.spot)?.str(&f.value)?.i64(f.at)?;
                        }
                        let sealed = ours.sealed(data)?.1;
                        size = sealed.len();
                        ours.open(sealed.to_vec())?
                    }
                    _ => {
                        data.push(3);
                        for r in input {
                            r.encode_length_delimited(&mut data)?;
                        }
                        let mut sealed = ours.sealed(data)?.1.to_vec();
                        size = sealed.len();
                        let raw = ours.unseal(&mut sealed)?;
                        let mut payload = &raw[1..];
                        {
                            let mut out = vec![];
                            while !payload.is_empty() {
                                let Record { about, what, spot, value, at, kind } =
                                    Record::decode_length_delimited(&mut payload)?;
                                let what = if kind == 0 { what } else { NAMES[kind as usize - 1].into() };
                                let fact = Fact { about, what, spot, value, at };
                                assert!(Fact::within_limits(&fact.about, &fact.what, &fact.value, fact.at));
                                out.push(fact);
                            }
                            out
                        }
                    }
                };
                times.push(start.elapsed().as_nanos());
                assert_eq!(black_box(&got), &facts);
            }
            times.sort_unstable();
            eprintln!("{count} mixed={mixed} {format} {size} bytes median {} ns", times[10]);
        }
    }
    Ok(())
}
