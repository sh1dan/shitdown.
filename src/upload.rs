use reqwest::blocking::{Client, multipart};
use serde::Deserialize;
use std::{io::Read, path::Path, time::Duration};

pub const LIMIT: u64 = 100 * 1024 * 1024;
const ENDPOINT: &str = "https://shitdown.cc/api/upload?skip-cd=true&long-id=false";

#[derive(Clone, Debug, Deserialize)]
pub struct Uploaded {
    pub link: String,
    pub delete: String,
}

#[allow(dead_code)]
pub fn file(path: &Path) -> Result<Uploaded, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > LIMIT {
        return Err("File exceeds the 100 MiB limit.".into());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    // Send a generic name: the original filename stays on this computer.
    let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("bin");
    let safe_ext: String = ext
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(12)
        .collect();
    send(bytes, format!("upload.{safe_ext}"))
}

pub fn send(bytes: Vec<u8>, name: String) -> Result<Uploaded, String> {
    send_to(ENDPOINT, bytes, name)
}

fn http_client() -> Result<&'static Client, String> {
    static CLIENT: std::sync::OnceLock<Result<Client, String>> = std::sync::OnceLock::new();
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .connect_timeout(Duration::from_secs(15))
                .timeout(Duration::from_secs(310))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn send_to(endpoint: &str, bytes: Vec<u8>, name: String) -> Result<Uploaded, String> {
    if bytes.is_empty() || bytes.len() as u64 > LIMIT {
        return Err("Choose a non-empty file smaller than 100 MiB.".into());
    }
    let client = http_client()?;
    let response = client
        .post(endpoint)
        .multipart(
            multipart::Form::new().part("file", multipart::Part::bytes(bytes).file_name(name)),
        )
        .send()
        .map_err(|e| format!("Upload failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Server returned {}. Try again later.",
            response.status()
        ));
    }
    let result: Uploaded = response
        .json()
        .map_err(|_| "Invalid server response.".to_string())?;
    if !valid_link(&result.link) || !valid_link(&result.delete) {
        return Err("Server returned an unexpected link.".into());
    }
    Ok(result)
}

fn valid_link(value: &str) -> bool {
    reqwest::Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && url.host_str() == Some("shitdown.cc")
            && url.username().is_empty()
            && url.password().is_none()
            && url.port_or_known_default() == Some(443)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "uploads a synthetic PNG to production, then deletes that test file"]
    fn production_upload_roundtrip() {
        let image = image::RgbaImage::from_pixel(8, 8, image::Rgba([202, 255, 64, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let result =
            send(bytes.into_inner(), "screenshot-test.png".into()).expect("upload synthetic image");
        let url = reqwest::Url::parse(&result.delete).unwrap();
        let key = url.query().expect("deletion key");
        let client = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap();
        let fetched = client
            .get(&result.link)
            .send()
            .map(|r| r.status().is_success());
        let deleted = client
            .post("https://shitdown.cc/api/delete")
            .query(&[("key", key)])
            .send()
            .expect("clean up test upload");
        assert!(deleted.status().is_success(), "test upload cleanup failed");
        assert!(fetched.expect("fetch uploaded image"));
    }
    #[test]
    fn refuses_lookalike_and_credential_urls() {
        assert!(valid_link("https://shitdown.cc/abcd1234"));
        for value in [
            "https://shitdown.cc.evil.org/a",
            "http://shitdown.cc/a",
            "https://user@shitdown.cc/a",
            "https://shitdown.cc:444/a",
        ] {
            assert!(!valid_link(value));
        }
    }
    #[test]
    fn multipart_matches_server_contract() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = Vec::new();
            let mut buf = [0; 4096];
            loop {
                let count = socket.read(&mut buf).unwrap();
                if count == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..count]);
                if let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
                    let header = String::from_utf8_lossy(&request[..end]).to_lowercase();
                    let size: usize = header
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: "))
                        .unwrap()
                        .parse()
                        .unwrap();
                    if request.len() >= end + 4 + size {
                        break;
                    }
                }
            }
            let request = String::from_utf8_lossy(&request);
            assert!(request.contains("name=\"file\""));
            assert!(request.contains("filename=\"screenshot.png\""));
            assert!(request.contains("sample-image"));
            let body = r#"{"link":"https://shitdown.cc/abcd1234","delete":"https://shitdown.cc/delete?id=abcd1234&key=secret"}"#;
            write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).unwrap();
        });
        let result = send_to(
            &format!("http://{address}/api/upload"),
            b"sample-image".to_vec(),
            "screenshot.png".into(),
        )
        .unwrap();
        assert_eq!(result.link, "https://shitdown.cc/abcd1234");
        server.join().unwrap();
    }
}
