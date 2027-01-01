//! Host-owned capabilities. Guests receive bounded data, never OS handles.
use super::transport;
use serde_json::Value;
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

pub(super) async fn directory(method: &str, params: Value) -> Result<Value, String> {
    transport::filesystem_call(method, params).await
}
pub(super) fn https_url(value: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(value).map_err(|_| "invalid_input: invalid HTTPS source URL")?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return Err("invalid_input: use HTTPS port 443 without credentials or fragment".into());
    }
    Ok(url)
}
fn public_address(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, _, _] = v.octets();
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_multicast()
                && !v.is_documentation()
                && !v.is_broadcast()
                && a != 0
                && a < 224
                && !(a == 100 && (64..=127).contains(&b))
                && !(a == 192 && b == 0)
                && !(a == 198 && (b == 18 || b == 19))
        }
        IpAddr::V6(v) => {
            let s = v.segments();
            (s[0] & 0xe000) == 0x2000 && !(s[0] == 0x2001 && s[1] == 0x0db8)
        }
    }
}
/// Exact URL configured by the user, with no guest networking, redirects,
/// credentials, proxies, or private-address destinations. Pin DNS results.
pub(super) async fn https_json(value: &str) -> Result<Value, String> {
    let url = https_url(value)?;
    let host = url
        .host_str()
        .ok_or("Missing HTTPS source host")?
        .trim_matches(['[', ']']);
    let addrs = tokio::time::timeout(Duration::from_secs(3), tokio::net::lookup_host((host, 443)))
        .await
        .map_err(|_| "HTTPS source DNS timed out")?
        .map_err(|_| "HTTPS source DNS failed")?
        .take(16)
        .collect::<Vec<SocketAddr>>();
    if addrs.is_empty() || addrs.iter().any(|a| !public_address(a.ip())) {
        return Err("HTTPS source must resolve to public addresses".into());
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(8))
        .resolve_to_addrs(host, &addrs)
        .build()
        .map_err(|_| "HTTPS source client failed")?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|_| "HTTPS source request failed")?;
    if !response.status().is_success() {
        return Err(format!(
            "HTTPS source returned {}",
            response.status().as_u16()
        ));
    }
    const LIMIT: usize = 1024 * 1024;
    if response
        .content_length()
        .is_some_and(|len| len > LIMIT as u64)
    {
        return Err("HTTPS source response exceeds 1 MiB".into());
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "HTTPS source read failed")?
    {
        if body.len() + chunk.len() > LIMIT {
            return Err("HTTPS source response exceeds 1 MiB".into());
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| "HTTPS source did not return valid JSON".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn denies_insecure_and_private_sources() {
        for url in [
            "http://example.com",
            "https://user:pass@example.com",
            "https://example.com:444",
            "file:///tmp/file",
        ] {
            assert!(https_url(url).is_err());
        }
        for ip in [
            "127.0.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "10.1.2.3",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "::ffff:127.0.0.1",
            "fc00::1",
            "fe80::1",
        ] {
            assert!(!public_address(ip.parse().unwrap()));
        }
        assert!(public_address("8.8.8.8".parse().unwrap()));
    }
}

// Scoped primitives: no filename classification, Capture mapping or scan
// policy in the host. Only a configured directory is available.
use super::{digest, MAX_IMAGE};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Component, Path, PathBuf},
};

pub(super) struct DirectorySession {
    dir: Dir,
    root: PathBuf,
    pub(super) receipts: BTreeMap<String, Value>,
    pub(super) assets: BTreeMap<String, Vec<u8>>,
    calls: usize,
    bytes: usize,
}
impl DirectorySession {
    pub(super) fn new(root: PathBuf) -> Result<Self, String> {
        let dir = Dir::open_ambient_dir(&root, ambient_authority())
            .map_err(|_| "Drop folder unavailable")?;
        Ok(Self {
            dir,
            root,
            receipts: BTreeMap::new(),
            assets: BTreeMap::new(),
            calls: 0,
            bytes: 0,
        })
    }
    fn checked_path(&self, raw: &str, allow_root: bool) -> Result<PathBuf, String> {
        if raw.is_empty() && allow_root {
            return Ok(PathBuf::from("."));
        }
        if raw.is_empty() || raw.len() > 2048 || raw.contains('\\') {
            return Err("Invalid relative path".into());
        }
        let mut path = PathBuf::new();
        for component in Path::new(raw).components() {
            let Component::Normal(name) = component else {
                return Err("Invalid relative path".into());
            };
            if name.to_string_lossy().starts_with('.') {
                return Err("Hidden paths are not accessible".into());
            }
            path.push(name);
            let metadata = self
                .dir
                .symlink_metadata(&path)
                .map_err(|_| "Path unavailable")?;
            if metadata.is_symlink() {
                return Err("Symbolic links are not accessible".into());
            }
        }
        Ok(path)
    }
    pub(super) fn invoke(&mut self, request: &Value) -> Result<Value, String> {
        self.calls += 1;
        if self.calls > 256 {
            return Err("File capability call limit exceeded".into());
        }
        let raw = request["path"].as_str().ok_or("Missing relative path")?;
        match request["op"].as_str() {
            Some("list") => {
                let path = self.checked_path(raw, true)?;
                let mut entries = Vec::new();
                for entry in self
                    .dir
                    .read_dir(&path)
                    .map_err(|_| "Could not list directory")?
                    .take(4096)
                {
                    let entry = entry.map_err(|_| "Could not list an entry")?;
                    let name = entry.file_name();
                    let Some(name) = name.to_str() else {
                        continue;
                    };
                    if name.starts_with('.') {
                        continue;
                    }
                    let metadata = entry.metadata().map_err(|_| "Entry metadata unavailable")?;
                    let kind = entry.file_type().map_err(|_| "Entry type unavailable")?;
                    let age = metadata
                        .modified()
                        .ok()
                        .and_then(|m| m.into_std().elapsed().ok())
                        .map(|d| d.as_millis() as u64);
                    entries.push(json!({"name":name,"directory":kind.is_dir(),"file":kind.is_file(),"symlink":kind.is_symlink(),"bytes":metadata.len(),"ageMs":age}));
                }
                entries.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                Ok(json!({"entries":entries}))
            }
            Some("read") => {
                let path = self.checked_path(raw, false)?;
                let max = request["maxBytes"]
                    .as_u64()
                    .filter(|n| *n > 0 && *n <= MAX_IMAGE as u64)
                    .ok_or("Invalid file read limit")? as usize;
                if self.bytes >= 8 * 1024 * 1024 {
                    return Err("File capability read budget exceeded".into());
                }
                let metadata = self
                    .dir
                    .symlink_metadata(&path)
                    .map_err(|_| "File unavailable")?;
                if !metadata.is_file() || metadata.len() > max as u64 {
                    return Err("Unsupported file or size limit exceeded".into());
                }
                let mut options = OpenOptions::new();
                options.read(true);
                #[cfg(unix)]
                {
                    use cap_std::fs::OpenOptionsExt;
                    options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
                }
                let file = self
                    .dir
                    .open_with(&path, &options)
                    .map_err(|_| "Could not open file")?;
                if !file
                    .metadata()
                    .map_err(|_| "File metadata unavailable")?
                    .is_file()
                {
                    return Err("Not a regular file".into());
                }
                let mut data = Vec::new();
                file.take(max as u64 + 1)
                    .read_to_end(&mut data)
                    .map_err(|_| "Could not read file")?;
                if data.len() > max || self.bytes + data.len() > 8 * 1024 * 1024 {
                    return Err("File read budget exceeded".into());
                }
                self.bytes += data.len();
                let hash = digest(&[&data]);
                let id = digest(&[
                    self.root.to_string_lossy().as_bytes(),
                    raw.as_bytes(),
                    hash.as_bytes(),
                ]);
                self.receipts
                    .insert(id.clone(), json!({"relativePath":raw,"digest":hash,"rootDigest":digest(&[self.root.to_string_lossy().as_bytes()])}));
                if request["referenceOnly"] == true {
                    let size = data.len();
                    self.assets.insert(id.clone(), data);
                    Ok(json!({"externalId":id,"bytes":size}))
                } else {
                    Ok(json!({"externalId":id,"data":STANDARD.encode(data)}))
                }
            }
            _ => Err("Unsupported file capability".into()),
        }
    }
}

#[cfg(test)]
mod directory_tests {
    use super::*;
    #[test]
    fn scoped_primitives_deny_traversal_symlinks_and_hidden_paths() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("drop");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(temp.path().join("secret.txt"), "outside").unwrap();
        std::fs::write(root.join("note.md"), "inside").unwrap();
        std::fs::write(root.join(".hidden"), "hidden").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(temp.path().join("secret.txt"), root.join("link")).unwrap();
        let mut cap = DirectorySession::new(root).unwrap();
        assert!(cap
            .invoke(&json!({"op":"read","path":"../secret.txt","maxBytes":100}))
            .is_err());
        assert!(cap
            .invoke(&json!({"op":"read","path":".hidden","maxBytes":100}))
            .is_err());
        #[cfg(unix)]
        assert!(cap
            .invoke(&json!({"op":"read","path":"link","maxBytes":100}))
            .is_err());
        assert!(cap
            .invoke(&json!({"op":"delete","path":"note.md"}))
            .is_err());
        let read = cap
            .invoke(&json!({"op":"read","path":"note.md","maxBytes":100}))
            .unwrap();
        assert_eq!(
            STANDARD.decode(read["data"].as_str().unwrap()).unwrap(),
            b"inside"
        );
        assert!(cap
            .receipts
            .contains_key(read["externalId"].as_str().unwrap()));
    }
}
