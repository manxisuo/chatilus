use std::path::{Path, PathBuf};

const KEY_PREFIX: &str = "sand.client.slice.";
const TRANSCRIPT_MARKER: &str = "transcript.replicas.";
const ROSTER_SUFFIX: &str = "roster.last-roster";

pub fn default_grokbot_persistence_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        return std::env::var("APPDATA")
            .map(|appdata| {
                PathBuf::from(appdata)
                    .join("Grok Bot")
                    .join("sand-client-persistence")
            })
            .unwrap_or_else(|_| {
                PathBuf::from(r"AppData\Roaming\Grok Bot\sand-client-persistence")
            });
    }

    if cfg!(target_os = "macos") {
        return std::env::var("HOME")
            .map(|home| {
                PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("Grok Bot")
                    .join("sand-client-persistence")
            })
            .unwrap_or_else(|_| {
                PathBuf::from("Library/Application Support/Grok Bot/sand-client-persistence")
            });
    }

    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg)
            .join("Grok Bot")
            .join("sand-client-persistence");
    }

    std::env::var("HOME")
        .map(|home| {
            PathBuf::from(home)
                .join(".config")
                .join("Grok Bot")
                .join("sand-client-persistence")
        })
        .unwrap_or_else(|_| PathBuf::from(".config/Grok Bot/sand-client-persistence"))
}

pub fn resolve_grokbot_persistence(input: &Path) -> Option<PathBuf> {
    if input.is_file() {
        if is_transcript_blob(input) || is_roster_blob(input) {
            return input.parent().map(Path::to_path_buf);
        }
        return None;
    }
    if !input.is_dir() {
        return None;
    }
    if dir_has_transcript(input) {
        return Some(input.to_path_buf());
    }
    let nested = input.join("sand-client-persistence");
    if dir_has_transcript(&nested) {
        return Some(nested);
    }
    None
}

pub fn attachment_cache_dir(persistence_dir: &Path) -> Option<PathBuf> {
    let cache = persistence_dir.parent()?.join("attachment-image-cache");
    cache.is_dir().then_some(cache)
}

#[derive(Debug, Clone)]
pub struct GrokBotBlob {
    pub path: PathBuf,
    pub key: String,
}

pub fn list_grokbot_blobs(dir: &Path) -> Vec<GrokBotBlob> {
    let mut blobs = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return blobs;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(key) = blob_key(&path) else {
            continue;
        };
        if key.starts_with(KEY_PREFIX) {
            blobs.push(GrokBotBlob { path, key });
        }
    }
    blobs.sort_by(|left, right| left.key.cmp(&right.key));
    blobs
}

pub fn transcript_id(key: &str) -> Option<&str> {
    let id = key.rsplit_once(TRANSCRIPT_MARKER)?.1;
    (!id.is_empty()).then_some(id)
}

pub fn is_roster_key(key: &str) -> bool {
    key.ends_with(ROSTER_SUFFIX)
}

fn dir_has_transcript(dir: &Path) -> bool {
    list_grokbot_blobs(dir)
        .iter()
        .any(|blob| transcript_id(&blob.key).is_some() && json_object_file(&blob.path))
}

fn is_transcript_blob(path: &Path) -> bool {
    blob_key(path)
        .as_deref()
        .is_some_and(|key| transcript_id(key).is_some() && json_object_file(path))
}

fn is_roster_blob(path: &Path) -> bool {
    blob_key(path)
        .as_deref()
        .is_some_and(|key| is_roster_key(key) && json_object_file(path))
}

fn blob_key(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let encoded = name.strip_suffix(".blob")?;
    decode_base32_utf8(encoded)
}

fn json_object_file(path: &Path) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut reader = std::io::BufReader::new(file);
    let mut byte = [0u8; 1];
    use std::io::Read;
    reader.read_exact(&mut byte).is_ok_and(|_| byte[0] == b'{')
}

fn decode_base32_utf8(input: &str) -> Option<String> {
    let bytes = decode_base32(input)?;
    String::from_utf8(bytes).ok()
}

fn decode_base32(input: &str) -> Option<Vec<u8>> {
    let mut buffer: u64 = 0;
    let mut bits: u32 = 0;
    let mut out = Vec::new();
    let mut saw_data = false;

    for ch in input.bytes() {
        if ch == b'=' {
            continue;
        }
        let value = match ch {
            b'A'..=b'Z' => ch - b'A',
            b'a'..=b'z' => ch - b'a',
            b'2'..=b'7' => ch - b'2' + 26,
            _ => return None,
        };
        saw_data = true;
        buffer = (buffer << 5) | u64::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }

    saw_data.then_some(out)
}

pub fn encode_base32(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut buffer: u64 = 0;
    let mut bits: u32 = 0;
    let mut out = String::new();
    for byte in data {
        buffer = (buffer << 8) | u64::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            let index = ((buffer >> bits) & 0x1f) as usize;
            out.push(ALPHABET[index] as char);
        }
    }
    if bits > 0 {
        let index = ((buffer << (5 - bits)) & 0x1f) as usize;
        out.push(ALPHABET[index] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_standard_base32_hello() {
        assert_eq!(decode_base32_utf8("NBSWY3DP").as_deref(), Some("hello"));
        assert_eq!(decode_base32_utf8("nbswy3dp").as_deref(), Some("hello"));
    }

    #[test]
    fn roundtrips_persistence_key() {
        let key = "sand.client.slice.account.local.transcript.replicas.conv-1";
        let encoded = encode_base32(key.as_bytes());
        assert_eq!(decode_base32_utf8(&encoded).as_deref(), Some(key));
        assert_eq!(transcript_id(key), Some("conv-1"));
    }
}
