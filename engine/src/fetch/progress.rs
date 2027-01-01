//! Only use the configured origin. Unlike a catalogue read, a progress request never follows a redirect.
use super::{
    Fail, Line,
    again::{patience, patiently, trouble, why},
    said, whole,
};
use ureq::http::Request;

impl Line {
    pub(crate) fn progress(&self, path: &str, key: Option<&str>, body: Option<&str>) -> Result<Vec<u8>, Fail> {
        let method = match (body, key) {
            (None, _) => "GET",
            (Some(_), None) => "PATCH",
            (Some(_), Some(_)) => "POST",
        };
        let mut ask = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.origin))
            .header("Accept", "application/json");
        if let Some(key) = key {
            ask = ask.header("x-api-key", key);
        } else if let Some(login) = &self.login {
            ask = ask.header("Authorization", login);
        }
        if body.is_some() {
            ask = ask.header("Content-Type", "application/json");
        }
        let ask = ask.body(body.unwrap_or_default()).map_err(|_| said("Check the server address and sign-in"))?;
        let got = if body.is_some() {
            self.agent.run(ask).map_err(|e| why(&e))?
        } else {
            patiently(patience(), || self.agent.run(ask.clone()))?
        };
        match got.status().as_u16() {
            200 => whole(got.into_body()),
            204 if body.is_some() => Ok(vec![]),
            401 | 403 => Err(Fail::Login),
            n @ 500.. => Err(trouble(n)),
            _ => Err(said("This server couldn’t exchange reading progress")),
        }
    }
}
