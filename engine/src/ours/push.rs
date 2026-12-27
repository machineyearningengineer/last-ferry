// A direct peer accepts a single ordinary facts note per request. Wait for each
// acknowledgement before sending the next. A retry compares the peer's new
// snapshot, so it skips any facts already applied, even after a lost reply.
use super::{Fact, Fault, Ours, R, SHAPE, row};

impl Ours {
    pub(super) fn push<'a>(
        &self,
        facts: impl Iterator<Item = &'a Fact>,
        limit: usize,
        mut put: impl FnMut(&[u8]) -> R<()>,
    ) -> R<()> {
        let prefix = format!("[{SHAPE},[").into_bytes();
        let suffix = b"]]";
        let overhead = self.seal.algorithm().tag_len() + suffix.len();
        let mut body = prefix.clone();
        let mut item = Vec::new();
        let send = |mut bytes: Vec<u8>, put: &mut dyn FnMut(&[u8]) -> R<()>| -> R<()> {
            bytes.extend_from_slice(suffix);
            put(&self.sealed(bytes)?.1)
        };
        for fact in facts {
            item.clear();
            serde_json::to_writer(&mut item, &row(fact))?;
            if prefix.len() + item.len() + overhead > limit {
                return Err(Fault::TooBig.into());
            }
            if body.len() > prefix.len() {
                if body.len() + 1 + item.len() + overhead > limit {
                    send(std::mem::replace(&mut body, prefix.clone()), &mut put)?;
                } else {
                    body.push(b',');
                }
            }
            body.extend_from_slice(&item);
        }
        if body.len() > prefix.len() {
            send(body, &mut put)?;
        }
        Ok(())
    }
}
