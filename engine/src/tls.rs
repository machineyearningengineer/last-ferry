//! A private line between two ferries: TLS 1.3, with keys agreed in a way a quantum computer can't undo.
//!
//! TLS keeps everybody else out. It doesn't say who's there, because nobody hands out certificates for homes. So the ferry
//! signs the line itself, with the key in the link. Somebody in the middle has two lines, and neither is the one signed.
use crate::{
    R,
    line::{Place, Stop},
    wire::{Timed, Wire},
};
use ferry_core::{
    Fault, Print, SecretKey,
    format::Line,
    http::{self, Heard},
    list,
};
use rustls::{
    ClientConfig, ClientConnection, ConnectionCommon, DigitallySignedStruct, DistinguishedName, Error, ServerConfig,
    ServerConnection, SignatureScheme, StreamOwned,
    client::{
        Resumption,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    crypto::{
        CryptoProvider,
        aws_lc_rs::{self, cipher_suite, kx_group},
        verify_tls13_signature,
    },
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime},
    version::TLS13,
};
use std::{
    io::{self, Read},
    ops::DerefMut,
    sync::{Arc, OnceLock},
};

/// The first byte of every private line. No plain request starts with it.
pub(crate) const HELLO: u8 = 22;

/// One way to agree on a key, so there's nothing weaker to be talked down to. X25519 is there in case ML-KEM turns out to
/// have a mistake in it, and ML-KEM in case of a quantum computer.
fn ways() -> Arc<CryptoProvider> {
    Arc::new(CryptoProvider {
        kx_groups: vec![kx_group::X25519MLKEM768],
        cipher_suites: vec![cipher_suite::TLS13_AES_256_GCM_SHA384, cipher_suite::TLS13_CHACHA20_POLY1305_SHA256],
        ..aws_lc_rs::default_provider()
    })
}

/// How a ferry answers. The certificate is made up each time it starts, and nobody believes what it says.
pub(crate) fn server() -> R<Arc<ServerConfig>> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|_| "couldn't make a key for private lines")?;
    let pkcs8 = [&hex(b"302e020100300506032b657004220420"), &seed[..]].concat();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(pkcs8));
    let signer = aws_lc_rs::sign::any_supported_type(&key)?;
    let public = signer.public_key().ok_or("that key has no other half")?;
    let ed25519 = hex(b"300506032b6570");
    let name = der(0x30, &[&der(0x31, &[&der(0x30, &[&hex(b"0603550403"), &der(0x0c, &[b"ferry"])])])]);
    let dates = der(0x30, &[&der(0x17, &[b"250101000000Z"]), &der(0x18, &[b"99991231235959Z"])]);
    let about = der(0x30, &[&hex(b"a003020102020101"), &ed25519, &name, &dates, &name, &public]);
    let sign = signer.choose_scheme(&[SignatureScheme::ED25519]).ok_or("that key can't sign")?;
    let paper = der(0x30, &[&about, &ed25519, &der(0x03, &[&[0], &sign.sign(&about)?])]);
    let mut config = ServerConfig::builder_with_provider(ways())
        .with_protocol_versions(&[&TLS13])?
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(paper)], key)?;
    // Nothing is remembered about a line once it's closed.
    config.send_tls13_tickets = 0;
    Ok(Arc::new(config))
}
fn hex(text: &[u8]) -> Vec<u8> {
    let digit = |b: u8| if b > b'9' { b - b'a' + 10 } else { b - b'0' };
    text.as_chunks::<2>().0.iter().map(|[a, b]| digit(*a) << 4 | digit(*b)).collect()
}
/// One piece of a certificate. All of ours are short.
fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let inside = parts.concat();
    let long = inside.len() as u8;
    let size = if long < 128 { vec![long] } else { vec![0x81, long] };
    [&[tag], &size[..], &inside].concat()
}

/// Believes any certificate, because the ferry proves who it is straight afterwards. It still checks that whoever sent it
/// has its key, which is part of what makes every line different.
#[derive(Debug)]
struct Anybody(Arc<CryptoProvider>);
impl ServerCertVerifier for Anybody {
    fn verify_server_cert(
        &self,
        _: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        _: &[u8],
        _: &CertificateDer<'_>,
        _: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        Err(Error::General("only TLS 1.3".into()))
    }
    fn verify_tls13_signature(
        &self,
        said: &[u8],
        paper: &CertificateDer<'_>,
        sig: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(said, paper, sig, &self.0.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![SignatureScheme::ED25519]
    }
    fn root_hint_subjects(&self) -> Option<&[DistinguishedName]> {
        None
    }
}
fn client() -> R<Arc<ClientConfig>> {
    static ONE: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    if let Some(made) = ONE.get() {
        return Ok(made.clone());
    }
    let ways = ways();
    let mut config = ClientConfig::builder_with_provider(ways.clone())
        .with_protocol_versions(&[&TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Anybody(ways)))
        .with_no_client_auth();
    config.enable_sni = false;
    config.resumption = Resumption::disabled();
    Ok(ONE.get_or_init(|| Arc::new(config)).clone())
}

/// Says hello, before the time they were given runs out.
fn hello<C, D>(line: &mut C, s: &mut Timed) -> io::Result<()>
where
    C: DerefMut<Target = ConnectionCommon<D>>,
{
    while line.is_handshaking() || line.wants_write() {
        if line.wants_write() {
            line.write_tls(s)?;
        } else if line.read_tls(s)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        } else if let Err(e) = line.process_new_packets() {
            // They're told why, if they're still listening.
            let _ = line.write_tls(s);
            return Err(io::Error::new(io::ErrorKind::InvalidData, e));
        }
    }
    Ok(())
}
/// What only the two ends of this line know, the way RFC 9266 works it out.
fn secret<D>(line: &ConnectionCommon<D>) -> R<Print> {
    Ok(Print::of(&line.export_keying_material([0; 32], b"EXPORTER-Channel-Binding", Some(b""))?))
}

/// Somebody wants a private line. It comes with what to sign, if they ask who we are.
pub(crate) fn answer(mut s: Timed, config: &Arc<ServerConfig>) -> R<(impl Wire + use<>, Print)> {
    let mut line = ServerConnection::new(config.clone())?;
    hello(&mut line, &mut s)?;
    let secret = secret(&line)?;
    Ok((StreamOwned::new(line, s), secret))
}
/// The line broke. That isn't the same as hanging up: what they said last may have been lost.
fn broke(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::ConnectionReset | io::ErrorKind::BrokenPipe)
}
/// Whether somebody who answered in the open says they have no room. Every version of Ferry says it with the same
/// number. A website that's only busy says it too, and is worth the same wait.
fn no_room(s: &mut Timed) -> bool {
    let (mut head, mut b): (Vec<u8>, _) = (vec![], [0; 1024]);
    while http::end(&head, 0).is_none() && head.len() <= http::HEAD {
        match s.read(&mut b) {
            Ok(0) => return false,
            Ok(n) => head.extend(b.iter().take(n)),
            Err(e) => return broke(&e),
        }
    }
    matches!(http::answer(&head, 0, 0), Ok(Heard::Full))
}
/// Never a word about plain links here. Anybody in the way could make this happen, to get us to ask in the open.
const STRANGER: &str = "whoever answered isn't a ferry, or it's too old to open a private line";
/// A ferry that's starting again behind a proxy, or that stops halfway, looks like this too. So don't say it isn't one.
const HUNG_UP: &str = "it hung up before opening a private line. It may be starting, or too old, or it isn't a ferry";

/// Opens a private line. Whoever answers still has to prove who they are, with [`proved`].
pub(crate) fn call(mut s: Timed) -> R<(impl Wire + Send + use<>, Print)> {
    let mut line = ClientConnection::new(client()?, ServerName::try_from("ferry")?)?;
    // If they hung up before we'd finished, what they said is still there to read.
    let mut cut = false;
    while !cut && line.wants_write() {
        match line.write_tls(&mut s) {
            Err(e) if broke(&e) => cut = true,
            sent => {
                sent?;
            }
        }
    }
    // A ferry with no room says so in the open. If the line broke before we heard anything, it may have.
    match s.first() {
        Err(e) if broke(&e) => return Err(Stop::Full.into()),
        Ok(None) if cut => return Err(Stop::Full.into()),
        Ok(Some(b'H')) if no_room(&mut s) => return Err(Stop::Full.into()),
        Ok(Some(b'H')) => return Err(STRANGER.into()),
        Ok(None) => return Err(HUNG_UP.into()),
        first => {
            first?;
        }
    }
    hello(&mut line, &mut s).map_err(|e| match e.kind() {
        io::ErrorKind::InvalidData => STRANGER.into(),
        io::ErrorKind::UnexpectedEof => HUNG_UP.into(),
        _ => Box::<dyn std::error::Error + Send + Sync>::from(e),
    })?;
    let secret = secret(&line)?;
    Ok((StreamOwned::new(line, s), secret))
}
/// The ferry's signature on this line.
pub(crate) fn prove(secret: Print, key: &SecretKey) -> R<Vec<u8>> {
    Ok(list::seal(&Line { by: key.public(), line: secret }, key)?)
}
pub(crate) fn proved(raw: &[u8], secret: Print, to: &Place) -> R<()> {
    match list::open_with::<Line>(raw, to.by) {
        Ok((lock, _)) if lock < to.lock => Err(Fault::OldKey.into()),
        Ok((_, said)) if said.line == secret => Ok(()),
        Err(Fault::NotSigned) | Ok(_) => Err("whoever answered isn't the ferry this link is for".into()),
        Err(e) => Err(e.into()),
    }
}
