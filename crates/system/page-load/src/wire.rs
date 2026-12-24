use serde::{Deserialize, Serialize};

use crate::{FetchFailure, FetchOutcome, FetchRequestId, Fetched};

pub const WIRE_VERSION: u16 = 1;
pub const READ_PATH: &str = "/v1/read";
pub const ANSWER_MEDIA_TYPE: &str = "application/vnd.mere.page-load";
const MAGIC: &[u8; 4] = b"MPL1";
const PREFIX: usize = MAGIC.len() + 4;
pub const MAX_URL_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireLimits {
    pub max_head_bytes: usize,
    pub max_body_bytes: usize,
}

impl Default for WireLimits {
    fn default() -> Self {
        Self {
            max_head_bytes: 16 * 1024,
            max_body_bytes: 4 * 1024 * 1024,
        }
    }
}

impl WireLimits {
    pub fn max_answer_bytes(&self) -> usize {
        PREFIX
            .saturating_add(self.max_head_bytes)
            .saturating_add(self.max_body_bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReadRequest {
    pub version: u16,
    pub url: String,
    pub max_bytes: usize,
}

impl ReadRequest {
    pub fn new(url: impl Into<String>, limits: &WireLimits) -> Self {
        Self {
            version: WIRE_VERSION,
            url: url.into(),
            max_bytes: limits.max_body_bytes,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.len() > MAX_URL_BYTES * 2 {
            return Err(WireError::TooLarge);
        }
        let request: Self = serde_json::from_slice(bytes)
            .map_err(|error| WireError::Malformed(error.to_string()))?;
        if request.version != WIRE_VERSION {
            return Err(WireError::Version(request.version));
        }
        if request.url.len() > MAX_URL_BYTES || request.max_bytes == 0 {
            return Err(WireError::Malformed("address or limit out of range".into()));
        }
        Ok(request)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefusalReason {
    Scheme,
    Address,
    PrivateNetwork,
    Port,
    Submission,
    Redirects,
    TooLarge,
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Outcome {
    Document {
        media_type: String,
        status: Option<u8>,
    },
    InputRequired {
        prompt: String,
        sensitive: bool,
        status: Option<u8>,
    },
    CertificateRequired {
        prompt: String,
        status: Option<u8>,
    },
    CertificateChanged {
        target: String,
        pinned: String,
        seen: String,
    },
    OriginFailed {
        message: String,
        status: Option<u8>,
    },
    GatewayRefused {
        reason: RefusalReason,
        message: String,
    },
    GatewayFailed {
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerHead {
    pub version: u16,
    pub requested_url: String,
    pub final_url: String,
    pub redirects: Vec<String>,
    pub gateway_saw_certificate: Option<String>,
    pub outcome: Outcome,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub head: AnswerHead,
    pub body: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    Malformed(String),
    TooLarge,
    Version(u16),
    OtherRequest,
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(error) => write!(f, "the gateway's answer is malformed: {error}"),
            Self::TooLarge => f.write_str("the gateway's answer is over the size limit"),
            Self::Version(version) => write!(f, "the gateway speaks version {version}"),
            Self::OtherRequest => f.write_str("the gateway answered a different address"),
        }
    }
}

impl std::error::Error for WireError {}

fn malformed(what: &str) -> WireError {
    WireError::Malformed(what.into())
}

impl Answer {
    pub fn encode(&self, limits: &WireLimits) -> Result<Vec<u8>, WireError> {
        let head = serde_json::to_vec(&self.head)
            .map_err(|error| WireError::Malformed(error.to_string()))?;
        if head.len() > limits.max_head_bytes || self.body.len() > limits.max_body_bytes {
            return Err(WireError::TooLarge);
        }
        let size = u32::try_from(head.len()).map_err(|_| WireError::TooLarge)?;
        let mut bytes = Vec::with_capacity(PREFIX + head.len() + self.body.len());
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&size.to_le_bytes());
        bytes.extend_from_slice(&head);
        bytes.extend_from_slice(&self.body);
        Ok(bytes)
    }

    pub fn decode(
        bytes: &[u8],
        request: &ReadRequest,
        limits: &WireLimits,
    ) -> Result<Self, WireError> {
        if bytes.len() > limits.max_answer_bytes() {
            return Err(WireError::TooLarge);
        }
        let rest = bytes
            .strip_prefix(MAGIC)
            .ok_or_else(|| malformed("not a page-load answer"))?;
        let (size, rest) = rest
            .split_first_chunk::<4>()
            .ok_or_else(|| malformed("cut short"))?;
        let size = u32::from_le_bytes(*size) as usize;
        if size > limits.max_head_bytes {
            return Err(WireError::TooLarge);
        }
        if rest.len() < size {
            return Err(malformed("cut short"));
        }
        let (head, body) = rest.split_at(size);
        let head: AnswerHead = serde_json::from_slice(head)
            .map_err(|error| WireError::Malformed(error.to_string()))?;
        if head.version != WIRE_VERSION {
            return Err(WireError::Version(head.version));
        }
        if head.requested_url != request.url {
            return Err(WireError::OtherRequest);
        }
        if body.len() > request.max_bytes.min(limits.max_body_bytes) {
            return Err(WireError::TooLarge);
        }
        if scheme(&head.final_url).is_none() || scheme(&head.final_url) != scheme(&request.url) {
            return Err(malformed("the final address changed protocol"));
        }
        if !body.is_empty() && !matches!(head.outcome, Outcome::Document { .. }) {
            return Err(malformed("a body without a document"));
        }
        Ok(Self {
            head,
            body: body.to_vec(),
        })
    }

    pub fn into_outcome(self, request: FetchRequestId) -> FetchOutcome {
        let AnswerHead {
            requested_url,
            final_url,
            outcome,
            ..
        } = self.head;
        let result = match outcome {
            Outcome::Document { media_type, .. } => Ok(Fetched {
                content_type: Some(media_type),
                content_disposition: None,
                body: String::from_utf8_lossy(&self.body).into_owned(),
                bytes: self.body,
                http_response: None,
            }),
            Outcome::InputRequired {
                prompt, sensitive, ..
            } => Err(FetchFailure::InputRequired {
                url: final_url,
                prompt,
                sensitive,
            }),
            Outcome::CertificateRequired { prompt, status } => {
                Err(FetchFailure::ClientCertificateRequired {
                    url: final_url,
                    prompt,
                    code: status,
                })
            },
            Outcome::CertificateChanged {
                target,
                pinned,
                seen,
            } => Err(FetchFailure::CertificateChanged {
                url: final_url,
                target,
                pinned,
                seen,
            }),
            Outcome::OriginFailed { message, status } => Err(FetchFailure::Failed(match status {
                Some(status) => format!("The site answered {status}: {message}"),
                None => format!("The site could not be read: {message}"),
            })),
            Outcome::GatewayRefused { message, .. } => Err(FetchFailure::Failed(format!(
                "The gateway refused this read: {message}"
            ))),
            Outcome::GatewayFailed { message } => Err(FetchFailure::Failed(format!(
                "The gateway failed: {message}"
            ))),
        };
        FetchOutcome {
            request,
            url: requested_url,
            result,
        }
    }
}

/// The node and path of a NomadNet address: 32 hexadecimal characters, a colon and a path.
#[must_use]
pub fn nomadnet(address: &str) -> Option<(&str, &str)> {
    address.split_once(':').filter(|(node, path)| {
        node.len() == 32
            && node.bytes().all(|byte| byte.is_ascii_hexdigit())
            && path.starts_with('/')
    })
}

fn scheme(url: &str) -> Option<&str> {
    if nomadnet(url).is_some() {
        return Some("nomadnet");
    }
    url.split_once("://").map(|(scheme, _)| scheme)
}

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "gemini://capsule.example/notes";

    fn answer(outcome: Outcome, body: &[u8]) -> Answer {
        Answer {
            head: AnswerHead {
                version: WIRE_VERSION,
                requested_url: URL.into(),
                final_url: format!("{URL}/"),
                redirects: vec![format!("{URL}/")],
                gateway_saw_certificate: Some("ab".repeat(32)),
                outcome,
            },
            body: body.to_vec(),
        }
    }

    fn document() -> Outcome {
        Outcome::Document {
            media_type: "text/gemini; lang=en".into(),
            status: Some(20),
        }
    }

    #[test]
    fn original_bytes_and_native_facts_cross_the_wire() {
        let limits = WireLimits::default();
        let request = ReadRequest::new(URL, &limits);
        assert_eq!(ReadRequest::decode(&request.encode()).unwrap(), request);
        let sent = answer(document(), b"# caf\xe9\r\n=> /next Next\n");
        let bytes = sent.encode(&limits).unwrap();
        let read = Answer::decode(&bytes, &request, &limits).unwrap();
        assert_eq!(read, sent);
        let outcome = read.into_outcome(7);
        assert_eq!((outcome.request, outcome.url.as_str()), (7, URL));
        assert_eq!(outcome.result.unwrap().bytes, sent.body);
    }

    #[test]
    fn malformed_oversize_and_foreign_answers_are_refused() {
        let limits = WireLimits {
            max_head_bytes: 1024,
            max_body_bytes: 16,
        };
        let request = ReadRequest::new(URL, &limits);
        let good = answer(document(), b"hello").encode(&limits).unwrap();
        for end in 0..good.len() - b"hello".len() {
            assert!(
                Answer::decode(&good[..end], &request, &limits).is_err(),
                "{end}"
            );
        }
        assert!(answer(document(), &[0; 17]).encode(&limits).is_err());
        let wide = answer(document(), &[0; 17])
            .encode(&WireLimits::default())
            .unwrap();
        assert_eq!(
            Answer::decode(&wide, &request, &limits),
            Err(WireError::TooLarge)
        );
        let mut huge = good.clone();
        huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(
            Answer::decode(&huge, &request, &limits),
            Err(WireError::TooLarge)
        );
        let other = ReadRequest::new("gemini://capsule.example/other", &limits);
        assert_eq!(
            Answer::decode(&good, &other, &limits),
            Err(WireError::OtherRequest)
        );
        let refused = Outcome::GatewayFailed {
            message: "x".into(),
        };
        let with_body = answer(refused, b"x").encode(&limits).unwrap();
        assert!(Answer::decode(&with_body, &request, &limits).is_err());
        let mut moved = answer(document(), b"");
        moved.head.final_url = "https://capsule.example/".into();
        let moved = moved.encode(&limits).unwrap();
        assert!(Answer::decode(&moved, &request, &limits).is_err());
    }

    #[test]
    fn origin_and_gateway_failures_stay_apart() {
        let text = |outcome| {
            answer(outcome, b"")
                .into_outcome(1)
                .result
                .unwrap_err()
                .to_string()
        };
        let origin = text(Outcome::OriginFailed {
            message: "gone".into(),
            status: Some(52),
        });
        let gateway = text(Outcome::GatewayRefused {
            reason: RefusalReason::PrivateNetwork,
            message: "private address".into(),
        });
        assert_eq!(origin, "The site answered 52: gone");
        assert!(gateway.starts_with("The gateway refused"));
        assert!(matches!(
            answer(
                Outcome::InputRequired {
                    prompt: "Password".into(),
                    sensitive: true,
                    status: Some(11),
                },
                b""
            )
            .into_outcome(1)
            .result,
            Err(FetchFailure::InputRequired {
                sensitive: true,
                ..
            })
        ));
    }

    #[test]
    fn a_nomadnet_address_is_a_protocol_of_its_own() {
        let node = "7fc8950ec4e50695be76eddc8e539ee8";
        let page = format!("{node}:/page/index.mu");
        assert_eq!(nomadnet(&page), Some((node, "/page/index.mu")));
        for other in [URL, &page[1..], &format!("{node}:page"), node] {
            assert_eq!(nomadnet(other), None, "{other}");
        }
        let limits = WireLimits::default();
        let request = ReadRequest::new(page.as_str(), &limits);
        let mut read = answer(
            Outcome::Document {
                media_type: "text/micron".into(),
                status: None,
            },
            b">Moss",
        );
        read.head.requested_url = page.clone();
        read.head.final_url = page;
        let bytes = read.encode(&limits).unwrap();
        assert_eq!(Answer::decode(&bytes, &request, &limits).unwrap(), read);
        read.head.final_url = "https://capsule.example/".into();
        let bytes = read.encode(&limits).unwrap();
        assert!(Answer::decode(&bytes, &request, &limits).is_err());
    }
}
