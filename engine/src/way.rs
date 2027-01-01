//! Proving somebody let you in, before the ferry you're asking says anything at all.
//!
//! Both ends know a secret, and it's never sent. What's sent is made from the secret and from this one private line, so it
//! opens nothing else: somebody in the middle has two lines, and what they hear on one doesn't fit the other. A ferry's own
//! key is in it too, so nobody can pass it on to another ferry.
use crate::R;
use aws_lc_rs::hmac::{HMAC_SHA256, Key, sign, verify};
use ferry_core::{Print, PublicKey, http::Caller};
use std::fmt;

/// What somebody comes in with, and what they are once they're in.
#[derive(Clone, PartialEq)]
pub(crate) struct Way {
    pub(crate) caller: Caller,
    pub(crate) scope: Option<Print>,
    /// As good as the secret it was made from, so it's only ever written where nobody else can read.
    key: Print,
}
/// So it can't end up in something we print.
impl fmt::Debug for Way {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.caller)
    }
}
impl Way {
    pub(crate) fn new(caller: Caller, key: Print) -> Way {
        Way { caller, key, scope: None }
    }
    /// From the secret in a link. The ferry that made the link only keeps what's made from it.
    pub(crate) fn from_link(caller: Caller, secret: Print) -> Way {
        Way::new(caller, Print::of(secret.as_bytes()))
    }
    /// To write down.
    pub(crate) fn key(&self) -> Print {
        self.key
    }
    fn about(&self, to: PublicKey, line: Print) -> Vec<u8> {
        let whose = match self.caller {
            Caller::Guest => "guest",
            Caller::Mine => "device",
            Caller::Pairing => "pairing",
            Caller::Member => "member",
            Caller::Stranger | Caller::Owner => "nobody",
        };
        format!("ferry line 1 {whose} {to} {line}").into_bytes()
    }
    /// What to send. `line` is what only the two ends of this line know.
    pub(crate) fn prove(&self, to: PublicKey, line: Print) -> R<Print> {
        let tag = sign(&Key::new(HMAC_SHA256, self.key.as_bytes()), &self.about(to, line));
        Ok(Print::from_bytes(tag.as_ref().try_into()?))
    }
    /// Whether that's what they sent. It takes as long however wrong it is.
    pub(crate) fn proved(&self, me: PublicKey, line: Print, proof: Print) -> bool {
        let key = Key::new(HMAC_SHA256, self.key.as_bytes());
        verify(&key, &self.about(me, line), proof.as_bytes()).is_ok()
    }
    /// Why the other end wouldn't have let us in. It says the same to everybody, so this is all we can know.
    pub(crate) fn refused(way: Option<&Way>) -> &'static str {
        match way.map(|way| way.caller) {
            Some(Caller::Mine) => {
                "it doesn't know this device. Update Ferry on both, then pair them again if it still says this. If it isn't \
                 yours, ask them for an invitation"
            }
            Some(Caller::Pairing) => "it said no. If the link is new, update Ferry on both",
            Some(_) => {
                "it didn't let you in. Your invitation may have ended, or somebody else answered. Ask them for a new link"
            }
            None => "it only lets in people it has invited. Ask them for a link of your own",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferry_core::SecretKey;

    #[test]
    fn a_proof_fits_one_line_to_one_ferry() {
        let [me, other] = [1, 2].map(|n| SecretKey::from_bytes([[n; 32]; 2]).public());
        let (one, two) = (Print::of(b"one line"), Print::of(b"another"));
        let way = Way::from_link(Caller::Guest, Print::of(b"secret"));
        let proof = way.prove(me, one).unwrap();
        assert!(way.proved(me, one, proof));
        assert!(!way.proved(me, two, proof), "played again on another line");
        assert!(!way.proved(other, one, proof), "passed on to another ferry");
        assert!(!Way::from_link(Caller::Guest, Print::of(b"secrex")).proved(me, one, proof));
        assert!(!Way::new(Caller::Mine, way.key()).proved(me, one, proof), "a guest isn't one of your devices");
        assert!(!format!("{way:?}").contains(&way.key().to_string()));
    }
}
