use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Uri};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use rustls_pki_types::ServerName;
use std::io::{Read, Write};
use std::net::{TcpStream as StdTcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;

use crate::common::error::AppError;

pub struct HttpResponse {
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

/// Sends an HTTP/1.1 or HTTPS (rustls) request without requiring extra HTTP client crates.
pub async fn send_request(
    method: Method,
    url: &str,
    headers_list: Vec<(String, String)>,
    body: Option<Vec<u8>>,
    timeout: Duration,
) -> Result<HttpResponse, AppError> {
    let uri: Uri = url
        .parse()
        .map_err(|e| AppError::Validation(format!("Invalid URL '{}': {}", url, e)))?;
    let scheme = uri.scheme_str().unwrap_or("https").to_string();
    let host = uri
        .host()
        .ok_or_else(|| AppError::Validation(format!("URL '{}' missing host", url)))?
        .to_string();
    let port = uri
        .port_u16()
        .unwrap_or(if scheme == "http" { 80 } else { 443 });
    let path_and_query = uri
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/")
        .to_string();

    if scheme != "http" && scheme != "https" {
        return Err(AppError::Validation(format!(
            "Unsupported URL scheme '{}'",
            scheme
        )));
    }

    tokio::task::spawn_blocking(move || {
        let sock_addr = format!("{}:{}", host, port)
            .to_socket_addrs()
            .map_err(|e| AppError::Validation(format!("DNS lookup failed for '{}': {}", host, e)))?
            .next()
            .ok_or_else(|| AppError::Validation(format!("No address resolved for '{}'", host)))?;

        let tcp = StdTcpStream::connect_timeout(&sock_addr, timeout)
            .map_err(|e| AppError::Validation(format!("Connect to '{}' failed: {}", host, e)))?;
        let _ = tcp.set_read_timeout(Some(timeout));
        let _ = tcp.set_write_timeout(Some(timeout));

        let host_header = if (scheme == "http" && port == 80) || (scheme == "https" && port == 443)
        {
            host.clone()
        } else {
            format!("{}:{}", host, port)
        };

        if scheme == "http" {
            let mut stream = tcp;
            send_over_stream(
                &mut stream,
                method,
                &host_header,
                &path_and_query,
                &headers_list,
                body.as_deref(),
            )
        } else {
            let mut root_store = RootCertStore::empty();
            root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let provider = {
                #[allow(deprecated)]
                Arc::new(rustls::crypto::ring::default_provider())
            };
            let config = Arc::new(
                ClientConfig::builder_with_provider(provider)
                    .with_safe_default_protocol_versions()
                    .map_err(|e| AppError::Internal(format!("TLS protocol init failed: {}", e)))?
                    .with_root_certificates(root_store)
                    .with_no_client_auth(),
            );
            let server_name = ServerName::try_from(host.clone())
                .map_err(|e| AppError::Validation(format!("Invalid TLS host '{}': {}", host, e)))?;
            let conn = ClientConnection::new(config, server_name)
                .map_err(|e| AppError::Internal(format!("TLS init failed: {}", e)))?;
            let mut tls = StreamOwned::new(conn, tcp);
            send_over_stream(
                &mut tls,
                method,
                &host_header,
                &path_and_query,
                &headers_list,
                body.as_deref(),
            )
        }
    })
    .await
    .map_err(|e| AppError::Internal(format!("HTTP transport task failed: {}", e)))?
}

fn send_over_stream<S: Read + Write>(
    stream: &mut S,
    method: Method,
    host_header: &str,
    path_and_query: &str,
    headers_list: &[(String, String)],
    body: Option<&[u8]>,
) -> Result<HttpResponse, AppError> {
    let body_bytes = body.unwrap_or(&[]);
    let mut raw = format!(
        "{} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: LedgerAI-Accounting-Platform/1.0\r\nConnection: close\r\n",
        method.as_str(),
        path_and_query,
        host_header
    );
    for (k, v) in headers_list {
        raw.push_str(&format!("{}: {}\r\n", k, v));
    }
    if !body_bytes.is_empty() {
        raw.push_str(&format!("Content-Length: {}\r\n", body_bytes.len()));
    }
    raw.push_str("\r\n");

    stream
        .write_all(raw.as_bytes())
        .and_then(|_| stream.write_all(body_bytes))
        .and_then(|_| stream.flush())
        .map_err(|e| AppError::Validation(format!("External request write failed: {}", e)))?;

    let mut response_buf = Vec::new();
    let _ = stream.read_to_end(&mut response_buf);

    let sep = response_buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| AppError::Validation("Malformed HTTP response from server".into()))?;
    let head_str = String::from_utf8_lossy(&response_buf[..sep]);
    let mut lines = head_str.lines();
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(502);

    let mut headers = HeaderMap::new();
    let mut is_chunked = false;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("transfer-encoding")
                && val.to_ascii_lowercase().contains("chunked")
            {
                is_chunked = true;
            }
            if let (Ok(hn), Ok(hv)) = (
                HeaderName::from_bytes(key.to_ascii_lowercase().as_bytes()),
                HeaderValue::from_str(val),
            ) {
                headers.insert(hn, hv);
            }
        }
    }

    let raw_body = &response_buf[sep + 4..];
    let decoded_body = if is_chunked {
        decode_chunked(raw_body)
    } else {
        raw_body.to_vec()
    };

    Ok(HttpResponse {
        status,
        headers,
        body: decoded_body,
    })
}

fn decode_chunked(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(pos) = data.windows(2).position(|w| w == b"\r\n") {
        let len_hex = String::from_utf8_lossy(&data[..pos]);
        let size =
            usize::from_str_radix(len_hex.split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
        data = &data[pos + 2..];
        if size == 0 || data.len() < size {
            break;
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    out
}
