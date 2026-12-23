use crate::FcgiHookConfig;
use bytes::Bytes;
use cel::Context;
use fastcgi_client::{
    Client, Params, Request as FCGIRequest, StreamExt as _,
    conn::KeepAlive,
    io::{self, AsyncRead, TokioCompat},
    response::{Content, ResponseStream},
};
use http::{
    HeaderName, HeaderValue, StatusCode,
    header::{CONTENT_LENGTH, CONTENT_TYPE},
};
use http_body_util::{BodyExt, StreamBody};
use hyper::body::Frame;
use std::{io::Error, net::SocketAddr, ops::DerefMut, path::PathBuf, str::FromStr, sync::Arc};
#[cfg(target_family = "unix")]
use tokio::net::UnixStream;
use tokio::{
    net::TcpStream,
    sync::{RwLock, mpsc, oneshot},
};
use tokio_stream::wrappers::ReceiverStream;
use vetis::{
    Request, Response, VetisFutureResult,
    errors::VetisError,
    hook::{Hook, HookConfig as _, HookPhase},
    host::{ClientContext, HostContext},
    matcher::Matcher,
};

type SharedClient = Arc<RwLock<FcgiClient>>;

/// A small abstraction over different types of FCGI client
pub enum FcgiClient {
    /// Client over TCP
    Tcp(Client<TokioCompat<TcpStream>, KeepAlive>),
    #[cfg(target_family = "unix")]
    /// Client over UDP
    Unix(Client<TokioCompat<UnixStream>, KeepAlive>),
}

impl FcgiClient {
    /// Return TCP client
    pub fn get_tcp_ref(&self) -> &Client<TokioCompat<TcpStream>, KeepAlive> {
        match self {
            FcgiClient::Tcp(client) => client,
            _ => panic!("Not a TCP client"),
        }
    }

    #[cfg(target_family = "unix")]
    /// Return UNIX sockets client
    pub fn get_unix_ref(&self) -> &Client<TokioCompat<UnixStream>, KeepAlive> {
        match self {
            FcgiClient::Unix(client) => client,
            _ => panic!("Not a UNIX sockets client"),
        }
    }
}

/// FGCI hook
pub struct FcgiHook {
    config: FcgiHookConfig,
    matcher: Option<Box<dyn Matcher>>,
    client: Option<SharedClient>,
}

unsafe impl Send for FcgiHook {}
unsafe impl Sync for FcgiHook {}

impl FcgiHook {
    /// Create a new FCGI hook with provided configuration
    pub fn new(config: FcgiHookConfig) -> Self {
        FcgiHook {
            config,
            matcher: None,
            client: None,
        }
    }
}

impl Hook for FcgiHook {
    fn init<'a>(&'a mut self) -> VetisFutureResult<'a, ()> {
        Box::pin(async move {
            self.matcher = self
                .config
                .matcher()
                .map(|matcher_config| matcher_config.boxed_matcher());

            #[cfg(target_family = "unix")]
            if let Ok(addr) = self.config.gateway.parse::<SocketAddr>() {
                let stream = TcpStream::connect(addr).await.map_err(|e| {
                    VetisError::hook(format!("Could not connect to FastCGI host {}: {}", addr, e))
                })?;
                let client = Client::new_keep_alive_tokio(stream);
                self.client = Some(Arc::new(RwLock::new(FcgiClient::Tcp(client))));
            } else {
                let stream = UnixStream::connect(self.config.gateway.to_string())
                    .await
                    .map_err(|e| {
                        VetisError::hook(format!(
                            "Could not connect to FastCGI socket {}: {}",
                            self.config.gateway, e
                        ))
                    })?;
                let client = Client::new_keep_alive_tokio(stream);
                self.client = Some(Arc::new(RwLock::new(FcgiClient::Unix(client))));
            }

            #[cfg(target_os = "windows")]
            if let Ok(addr) = self.config.gateway.parse::<SocketAddr>() {
                let stream = TcpStream::connect(addr).await.map_err(|e| {
                    VetisError::hook(format!("Could not connect to FastCGI host {}: {}", addr, e))
                })?;
                let client = Client::new_keep_alive_tokio(stream);
                self.client = Some(Arc::new(RwLock::new(FcgiClient::Tcp(client))));
            }

            Ok(())
        })
    }

    fn has_matches(&self, context: &Context) -> bool {
        if let Some(matcher) = &self.matcher {
            matcher.is_match(context)
        } else {
            true
        }
    }

    fn phase(&self) -> HookPhase {
        HookPhase::Rewrite
    }

    fn matcher_mut(&mut self) -> Option<&mut Box<dyn Matcher>> {
        self.matcher.as_mut()
    }

    fn handle<'a>(
        &'a self,
        request: Request,
        _response: Option<Response>,
    ) -> VetisFutureResult<'a, (Request, Option<Response>)> {
        let future = async move {
            let Some(client) = &self.client else {
                return Err(VetisError::hook("FastCGI client is not started!"));
            };

            let path = request.uri().path().to_string();
            let method = request.method().clone();

            let uri = if let Some(query) = request.uri().query() {
                format!("{}?{}", path, query)
            } else {
                path.clone()
            };

            let content_type = if let Some(header_value) = request.headers().get(CONTENT_TYPE)
                && let Ok(value) = header_value.to_str()
            {
                value.to_string()
            } else {
                String::new()
            };

            let content_length = if let Some(header_value) = request.headers().get(CONTENT_LENGTH)
                && let Ok(value) = header_value.to_str()
                && let Ok(int_value) = value.parse::<usize>()
            {
                int_value
            } else {
                0
            };

            let directory = PathBuf::from(self.config.directory());
            let host_context = request.extensions().get::<HostContext>();
            let document_root = if directory.is_relative()
                && let Some(context) = host_context
                && let Some(root_dir) = context.root_directory()
            {
                root_dir.join(&directory)
            } else {
                directory.to_path_buf()
            };

            let resource_and_path_info = path.split_once(&self.config.split.to_string());

            let Some((resource, _path_info)) = resource_and_path_info else {
                return Err(VetisError::hook("Missing script info"));
            };

            let virtual_resource = format!("{resource}.php");
            let script_path = if let Some(resource_without_slash) = resource.strip_prefix("/") {
                document_root.join(format!("{resource_without_slash}.php"))
            } else {
                document_root.join(&virtual_resource)
            };

            let Ok(full_path) = std::fs::canonicalize(&script_path) else {
                return Err(VetisError::hook("Missing script path"));
            };

            let mut params = Params::default()
                .server_software("VeTiS")
                .server_protocol(format!("{:?}", request.version()))
                .request_uri(uri)
                .request_method(method.to_string())
                .content_type(content_type)
                .content_length(content_length)
                .document_root(document_root.to_string_lossy().to_string())
                .script_name(virtual_resource)
                .script_filename(full_path.to_string_lossy().to_string())
                .document_uri("/");

            if let Some(query_string) = request.uri().query() {
                params = params.query_string(query_string.to_string());
            }

            if let Some(client_context) = request.extensions().get::<ClientContext>() {
                let addr = client_context.client_addr();
                params = params
                    .remote_addr(addr.ip().to_string())
                    .remote_port(addr.port());
            }

            if let Some(host_context) = request.extensions().get::<HostContext>() {
                let addr = host_context.server_addr();
                params = params
                    .server_addr(addr.ip().to_string())
                    .server_port(addr.port())
                    .server_name(host_context.hostname().to_string());
            }

            let (body_tx, body_rx) = mpsc::channel::<Result<Frame<Bytes>, Error>>(16);
            let (head_tx, head_rx) =
                tokio::sync::oneshot::channel::<(StatusCode, Vec<(String, String)>)>();

            let client = client.clone();
            let mut worker = FcgiWorker::new(client.clone());
            tokio::spawn(async move { worker.send_request(params, head_tx, body_tx).await });

            let (status, headers) = head_rx.await.unwrap();
            let mut res = Response::builder().status(status);
            for (header, value) in headers {
                res = res.header(
                    HeaderName::from_str(&header).unwrap(),
                    HeaderValue::from_str(&value).unwrap(),
                );
            }

            let stream = ReceiverStream::new(body_rx);
            let body = StreamBody::new(stream);
            let response = Some(res.body(hyper_body_utils::HttpBody::stream(body.into_stream())));

            Ok((request, response))
        };
        Box::pin(future)
    }
}

fn parse_cgi_headers(raw: &[u8]) -> (StatusCode, Vec<(String, String)>) {
    let mut status = StatusCode::OK;
    let mut headers = Vec::new();
    let text = String::from_utf8_lossy(raw);

    for line in text.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("Status") {
                if let Some(code_str) = val.split_whitespace().next() {
                    if let Ok(code) = code_str.parse::<u16>() {
                        status = StatusCode::from_u16(code).unwrap_or(StatusCode::OK);
                    }
                }
            } else {
                headers.push((key.to_string(), val.to_string()));
            }
        }
    }
    (status, headers)
}

/// FastCGI worker
pub struct FcgiWorker {
    client: SharedClient,
}

impl FcgiWorker {
    /// Create a new worker
    pub fn new(client: SharedClient) -> Self {
        Self { client }
    }

    /// Send a request to php-fpm
    pub async fn send_request(
        &mut self,
        params: Params<'_>,
        head_tx: oneshot::Sender<(StatusCode, Vec<(String, String)>)>,
        body_tx: mpsc::Sender<Result<Frame<Bytes>, Error>>,
    ) -> () {
        let mut guard = self.client.write().await;
        match guard.deref_mut() {
            FcgiClient::Tcp(client) => {
                let stream = client
                    .execute_stream(FCGIRequest::new(params, io::empty()))
                    .await
                    .map_err(|e| VetisError::hook(e.to_string()))
                    .unwrap();
                self.read_response(stream, head_tx, body_tx).await;
            }
            #[cfg(target_family = "unix")]
            FcgiClient::Unix(client) => {
                let stream = client
                    .execute_stream(FCGIRequest::new(params, io::empty()))
                    .await
                    .map_err(|e| VetisError::hook(e.to_string()))
                    .unwrap();
                self.read_response(stream, head_tx, body_tx).await;
            }
        }
    }

    /// Read a response from php-fpm
    pub async fn read_response<S>(
        &self,
        mut stream: ResponseStream<S>,
        head_tx: oneshot::Sender<(StatusCode, Vec<(String, String)>)>,
        body_tx: mpsc::Sender<Result<Frame<Bytes>, Error>>,
    ) -> ()
    where
        S: AsyncRead + Unpin,
    {
        let mut header_buf = Vec::new();
        let mut head_tx = Some(head_tx);
        while let Some(chunk_res) = stream.next().await {
            let Ok(chunk) = chunk_res else { break };
            let Content::Stdout(stdout) = chunk else {
                continue;
            };

            if let Some(tx) = head_tx.take() {
                header_buf.extend_from_slice(&stdout);
                if let Some(pos) = header_buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let raw_headers = &header_buf[..pos];
                    let initial_body = Bytes::copy_from_slice(&header_buf[pos + 4..]);

                    let (status, headers) = parse_cgi_headers(raw_headers);
                    let _ = tx.send((status, headers));
                    if !initial_body.is_empty()
                        && body_tx.send(Ok(Frame::data(initial_body))).await.is_err()
                    {
                        break;
                    }
                }
            } else if !stdout.is_empty() && body_tx.send(Ok(Frame::data(stdout))).await.is_err() {
                break;
            }
        }
    }
}
