// A direct peer accepts a single ordinary facts note per request. Wait for each
// acknowledgement before sending the next. A retry compares the peer's new
// snapshot, so it skips any facts already applied, even after a lost reply.
use super::{Fact, Fault, Ours, R, SHAPE, compact, row};

/// Negotiated for a direct push only. A folder always uses the original signed snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PushFormat {
    Json,
    Cbor,
}

impl Ours {
    pub(super) fn push<'a>(
        &self,
        facts: impl Iterator<Item = &'a Fact>,
        limit: usize,
        format: PushFormat,
        mut put: impl FnMut(&[u8]) -> R<()>,
    ) -> R<()> {
        let binary = format == PushFormat::Cbor;
        let prefix = if binary { vec![compact::VERSION] } else { format!("[{SHAPE},[").into_bytes() };
        let suffix: &[u8] = if binary { b"" } else { b"]]" };
        let comma = usize::from(!binary);
        let mut count = 0;
        let overhead = self.seal.algorithm().tag_len() + suffix.len();
        let mut body = prefix.clone();
        let mut item = Vec::new();
        let send = |mut bytes: Vec<u8>, put: &mut dyn FnMut(&[u8]) -> R<()>| -> R<()> {
            bytes.extend_from_slice(suffix);
            put(&self.sealed(bytes)?.1)
        };
        for fact in facts {
            item.clear();
            if binary {
                compact::write(fact, &mut item)?;
            } else {
                serde_json::to_writer(&mut item, &row(fact))?;
            }
            if prefix.len() + item.len() + overhead > limit {
                return Err(Fault::TooBig.into());
            }
            if body.len() > prefix.len() {
                if body.len() + comma + item.len() + overhead > limit || (binary && count == compact::MAX_ROWS) {
                    send(std::mem::replace(&mut body, prefix.clone()), &mut put)?;
                    count = 0;
                } else if !binary {
                    body.push(b',');
                }
            }
            body.extend_from_slice(&item);
            count += 1;
        }
        if body.len() > prefix.len() {
            send(body, &mut put)?;
        }
        Ok(())
    }
}
