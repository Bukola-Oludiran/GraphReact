//! The least HTTP the lab needs: one `POST` of JSON over plain `http`,
//! on a connection of its own, with the whole reply read back.
//!
//! No TLS and no keys. That is enough for a runtime on this machine.

use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::header::{ACCEPT, CONTENT_TYPE, HOST};
use hyper::{Method, Request};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;

/// The most of a reply that is read. A chat completion is far smaller.
const MOST_REPLY_BYTES: usize = 16 * 1024 * 1024;

/// How long to wait for the connection itself.
const CONNECT_PATIENCE: Duration = Duration::from_secs(10);

/// Where an endpoint is: `http://host:port/prefix`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    host: String,
    port: u16,
    /// What comes before `/chat/completions`, with no slash at its end.
    prefix: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EndpointError {
    #[error("`{0}` is not an `http://` address; the lab speaks plain http only")]
    NotHttp(String),
    #[error("`{0}` names no host")]
    NoHost(String),
    #[error("`{0}` has a port that is not a number")]
    BadPort(String),
}

impl Endpoint {
    /// Read an address such as `http://127.0.0.1:11434/v1`.
    pub fn parse(base_url: &str) -> Result<Self, EndpointError> {
        let rest = base_url
            .strip_prefix("http://")
            .ok_or_else(|| EndpointError::NotHttp(base_url.to_owned()))?;
        let (authority, path) = match rest.find('/') {
            Some(at) => rest.split_at(at),
            None => (rest, ""),
        };
        let (host, port) = match authority.rsplit_once(':') {
            Some((host, port)) => (
                host,
                port.parse()
                    .map_err(|_| EndpointError::BadPort(base_url.to_owned()))?,
            ),
            None => (authority, 80),
        };
        if host.is_empty() {
            return Err(EndpointError::NoHost(base_url.to_owned()));
        }
        Ok(Self {
            host: host.to_owned(),
            port,
            prefix: path.trim_end_matches('/').to_owned(),
        })
    }

    fn authority(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    /// The path of something under the endpoint, `/chat/completions`
    /// for one.
    fn path(&self, under: &str) -> String {
        format!("{}{under}", self.prefix)
    }
}

impl std::fmt::Display for Endpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "http://{}{}", self.authority(), self.prefix)
    }
}

/// A reply that came back whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

/// A call that got no whole reply.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HttpError {
    #[error("could not connect to {endpoint}: {why}")]
    Connect { endpoint: String, why: String },
    #[error("the connection to {endpoint} was dropped: {why}")]
    Dropped { endpoint: String, why: String },
}

/// `POST` a JSON body to `under` the endpoint and read the reply.
pub async fn post_json(
    endpoint: &Endpoint,
    under: &str,
    body: Vec<u8>,
) -> Result<Reply, HttpError> {
    exchange(endpoint, Method::POST, endpoint.path(under), body).await
}

/// `GET` a path at the root of the endpoint's server, whatever prefix
/// the endpoint itself has: `/api/version` for one.
pub async fn get_at_root(endpoint: &Endpoint, path: &str) -> Result<Reply, HttpError> {
    exchange(endpoint, Method::GET, path.to_owned(), Vec::new()).await
}

/// `POST` a JSON body to a path at the root of the endpoint's server,
/// whatever prefix the endpoint itself has: `/api/show` for one.
pub async fn post_at_root(
    endpoint: &Endpoint,
    path: &str,
    body: Vec<u8>,
) -> Result<Reply, HttpError> {
    exchange(endpoint, Method::POST, path.to_owned(), body).await
}

async fn exchange(
    endpoint: &Endpoint,
    method: Method,
    path: String,
    body: Vec<u8>,
) -> Result<Reply, HttpError> {
    let connect = |why: String| HttpError::Connect {
        endpoint: endpoint.to_string(),
        why,
    };
    let dropped = |why: String| HttpError::Dropped {
        endpoint: endpoint.to_string(),
        why,
    };
    let stream = tokio::time::timeout(
        CONNECT_PATIENCE,
        TcpStream::connect((endpoint.host.as_str(), endpoint.port)),
    )
    .await
    .map_err(|_| connect("no connection within ten seconds".into()))?
    .map_err(|error| connect(error.to_string()))?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|error| connect(error.to_string()))?;
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(HOST, endpoint.authority())
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, "application/json")
        .body(Full::new(Bytes::from(body)))
        .map_err(|error| connect(error.to_string()))?;
    let exchange = async {
        let response = sender
            .send_request(request)
            .await
            .map_err(|error| dropped(error.to_string()))?;
        let status = response.status().as_u16();
        let body = Limited::new(response.into_body(), MOST_REPLY_BYTES)
            .collect()
            .await
            .map_err(|error| dropped(error.to_string()))?
            .to_bytes()
            .to_vec();
        Ok::<_, HttpError>((status, body))
    };
    // The connection is driven here, beside the exchange, and not by a
    // task of its own. So giving this call up closes its connection at
    // once, and whoever is at the other end sees that.
    let mut exchange = std::pin::pin!(exchange);
    let mut connection = std::pin::pin!(connection);
    let mut open = true;
    let (status, body) = loop {
        tokio::select! {
            biased;
            done = &mut exchange => break done?,
            _ = &mut connection, if open => open = false,
        }
    };
    Ok(Reply { status, body })
}

/// One piece of a reply that is passed on as it comes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// The reply has begun: its status, and what kind of body it says
    /// it has.
    Head {
        status: u16,
        content_type: Option<String>,
    },
    /// The next part of its body.
    Chunk(Vec<u8>),
    /// The body is whole.
    End,
    /// The call got no whole reply.
    Failed(String),
}

/// `POST` a JSON body to `under` the endpoint and hand the reply on
/// piece by piece, as it comes. The last piece is [`Piece::End`] or
/// [`Piece::Failed`]. If nobody is taking the pieces any more, the call
/// is given up.
pub async fn post_streaming(
    endpoint: &Endpoint,
    under: &str,
    body: Vec<u8>,
    pieces: tokio::sync::mpsc::Sender<Piece>,
) {
    let failed = match stream(endpoint, under, body, &pieces).await {
        Ok(()) => Piece::End,
        Err(error) => Piece::Failed(error.to_string()),
    };
    let _ = pieces.send(failed).await;
}

async fn stream(
    endpoint: &Endpoint,
    under: &str,
    body: Vec<u8>,
    pieces: &tokio::sync::mpsc::Sender<Piece>,
) -> Result<(), HttpError> {
    let connect = |why: String| HttpError::Connect {
        endpoint: endpoint.to_string(),
        why,
    };
    let dropped = |why: String| HttpError::Dropped {
        endpoint: endpoint.to_string(),
        why,
    };
    let stream = tokio::time::timeout(
        CONNECT_PATIENCE,
        TcpStream::connect((endpoint.host.as_str(), endpoint.port)),
    )
    .await
    .map_err(|_| connect("no connection within ten seconds".into()))?
    .map_err(|error| connect(error.to_string()))?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|error| connect(error.to_string()))?;
    let request = Request::builder()
        .method(Method::POST)
        .uri(endpoint.path(under))
        .header(HOST, endpoint.authority())
        .header(CONTENT_TYPE, "application/json")
        .body(Full::new(Bytes::from(body)))
        .map_err(|error| connect(error.to_string()))?;
    let exchange = async {
        let response = sender
            .send_request(request)
            .await
            .map_err(|error| dropped(error.to_string()))?;
        let head = Piece::Head {
            status: response.status().as_u16(),
            content_type: response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned),
        };
        if pieces.send(head).await.is_err() {
            return Ok(());
        }
        let mut body = response.into_body();
        while let Some(frame) = body.frame().await {
            let frame = frame.map_err(|error| dropped(error.to_string()))?;
            if let Ok(data) = frame.into_data() {
                if pieces.send(Piece::Chunk(data.to_vec())).await.is_err() {
                    return Ok(());
                }
            }
        }
        Ok::<_, HttpError>(())
    };
    let mut exchange = std::pin::pin!(exchange);
    let mut connection = std::pin::pin!(connection);
    let mut open = true;
    loop {
        tokio::select! {
            biased;
            done = &mut exchange => break done,
            _ = &mut connection, if open => open = false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_read_into_host_port_and_prefix() {
        let endpoint = Endpoint::parse("http://127.0.0.1:11434/v1").unwrap();
        assert_eq!(endpoint.authority(), "127.0.0.1:11434");
        assert_eq!(endpoint.path("/chat/completions"), "/v1/chat/completions");
        assert_eq!(endpoint.to_string(), "http://127.0.0.1:11434/v1");
        // A slash at the end, no prefix, and no port.
        let slash = Endpoint::parse("http://localhost:8080/v1/").unwrap();
        assert_eq!(slash.path("/chat/completions"), "/v1/chat/completions");
        let bare = Endpoint::parse("http://localhost").unwrap();
        assert_eq!(bare.authority(), "localhost:80");
        assert_eq!(bare.path("/chat/completions"), "/chat/completions");
    }

    #[test]
    fn an_address_that_is_not_plain_http_is_refused() {
        assert_eq!(
            Endpoint::parse("https://api.example.com/v1"),
            Err(EndpointError::NotHttp("https://api.example.com/v1".into()))
        );
        assert_eq!(
            Endpoint::parse("http://:8080/v1"),
            Err(EndpointError::NoHost("http://:8080/v1".into()))
        );
        assert_eq!(
            Endpoint::parse("http://localhost:eighty"),
            Err(EndpointError::BadPort("http://localhost:eighty".into()))
        );
    }

    #[tokio::test]
    async fn a_call_to_nothing_says_it_could_not_connect() {
        // A port nothing listens on, and that no other test can come to
        // listen on meanwhile: one only the system may take. A port
        // taken and let go again could be given to a stub of another
        // test before the call was made, and one in seven runs it was.
        let endpoint = Endpoint::parse("http://127.0.0.1:1/v1").unwrap();
        let error = post_json(&endpoint, "/chat/completions", b"{}".to_vec())
            .await
            .unwrap_err();
        assert!(matches!(error, HttpError::Connect { .. }), "{error}");
    }
}
