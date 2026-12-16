//! The encrypted index is the commit point. Immutable per-item ciphertext
//! avoids rewriting large image payloads for every keystroke or pin.
use super::*;
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::LocalFree, Security::Cryptography::*, Storage::FileSystem::*,
};

fn invalid() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidData)
}
fn seal(bytes: &[u8], encrypt: bool, scope: &str) -> io::Result<Vec<u8>> {
    let blob = |b: &[u8]| CRYPT_INTEGER_BLOB {
        cbData: b.len() as u32,
        pbData: b.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    let entropy = blob(scope.as_bytes());
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &blob(bytes),
                null(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &blob(bytes),
                null_mut(),
                &entropy,
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let buffer = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let data = buffer.to_vec();
        buffer.fill(0);
        LocalFree(out.pbData.cast());
        Ok(data)
    }
}
fn random_name() -> io::Result<String> {
    let mut nonce = [0u8; 16];
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            nonce.as_mut_ptr(),
            16,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err(invalid());
    }
    Ok(format!("{:032x}", u128::from_ne_bytes(nonce)))
}
fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let tmp = path.with_extension(format!("{}.tmp", random_name()?));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        if unsafe {
            MoveFileExW(
                wide(&tmp).as_ptr(),
                wide(path).as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn pack(content: &Content) -> io::Result<Vec<u8>> {
    let files = serde_json::to_vec(&content.files)?;
    let mut buf = Vec::new();
    for part in [
        content.text.as_bytes(),
        &files,
        content.image.as_ref().map_or(&[][..], |im| im.as_slice()),
        &content.html,
        &content.rtf,
    ] {
        buf.extend((part.len() as u32).to_le_bytes());
        buf.extend(part);
    }
    Ok(buf)
}
fn unpack(mut bytes: &[u8]) -> io::Result<Content> {
    let mut get = |cap| {
        let size =
            u32::from_le_bytes(bytes.get(..4).ok_or_else(invalid)?.try_into().unwrap()) as usize;
        if size > cap {
            return Err(invalid());
        }
        let part = bytes.get(4..4 + size).ok_or_else(invalid)?;
        bytes = &bytes[4 + size..];
        Ok(part)
    };
    let text = String::from_utf8(get(MB * 2)?.to_vec()).map_err(|_| invalid())?;
    let files: Vec<String> = serde_json::from_slice(get(4 * MB)?)?;
    let raw = get(MAX_IMAGE)?;
    let image = if raw.is_empty() {
        None
    } else {
        native::dimensions(raw).ok_or_else(invalid)?;
        Some(Arc::new(raw.to_vec()))
    };
    let html = get(MB)?.to_vec();
    let rtf = get(MB)?.to_vec();
    if !bytes.is_empty() {
        return Err(invalid());
    }
    Ok(Content {
        text,
        files,
        image,
        html,
        rtf,
    })
}

pub(super) struct Store {
    root: PathBuf,
    names: HashMap<u64, String>,
    revision: Option<Vec<u8>>,
}
type Metadata = (String, bool, u64, String);
const DOMAIN: &str = "Jarvis clipboard manifest v1";
impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            names: HashMap::new(),
            revision: None,
        }
    }
    fn index(&self) -> PathBuf {
        self.root.join("index.dpapi")
    }
    fn file(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.clip"))
    }
    pub fn load(&mut self) -> io::Result<History> {
        let mut entries = History::default();
        self.names.clear();
        self.revision = None;
        let index = self.index();
        if !index.try_exists()? {
            return Ok(entries);
        }
        if index.metadata()?.len() > 8 * MB as u64 {
            return Err(invalid());
        }
        let ciphertext = fs::read(index)?;
        let data = seal(&ciphertext, false, DOMAIN)?;
        let (schema, list): (u8, Vec<Metadata>) = serde_json::from_slice(&data)?;
        if schema != 1 || list.len() > 5000 {
            return Err(invalid());
        }
        let mut total = 0;
        for (name, pin, stamp, src) in list {
            if name.len() != 32 || !name.bytes().all(|v| v.is_ascii_hexdigit()) {
                return Err(invalid());
            }
            let path = self.file(&name);
            let size = path.metadata()?.len();
            total += size;
            if size > 32 * MB as u64 || total > 550 * MB as u64 {
                return Err(invalid());
            }
            let data = seal(&fs::read(path)?, false, &name)?;
            let mut entry = Clip::new(unpack(&data)?, src);
            entry.pinned = pin;
            entry.stamp = stamp;
            self.names.insert(entry.id, name);
            entries.0.push(entry);
        }
        self.revision = Some(ciphertext);
        Ok(entries)
    }
    pub fn save(&mut self, history: &History) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        // A restored, damaged or replaced store must be reloaded before we write.
        let path = self.index();
        match &self.revision {
            Some(data)
                if path.metadata()?.len() != data.len() as u64 || fs::read(&path)? != *data =>
            {
                return Err(invalid());
            }
            None if path.try_exists()? => return Err(invalid()),
            _ => {}
        }
        let mut staged = Vec::new();
        let result = self.commit(history, &mut staged);
        if result.is_err() {
            for path in staged {
                let _ = fs::remove_file(path);
            }
        }
        result
    }
    fn commit(&mut self, history: &History, staged: &mut Vec<PathBuf>) -> io::Result<()> {
        let mut names = HashMap::new();
        let mut list = vec![];
        for c in &history.0 {
            let name = if let Some(n) = self.names.get(&c.id) {
                n.clone()
            } else {
                let n = random_name()?;
                let bytes = seal(&pack(&c.content)?, true, &n)?;
                atomic(&self.file(&n), &bytes)?;
                staged.push(self.file(&n));
                n
            };
            list.push((name.clone(), c.pinned, c.stamp, &c.source));
            names.insert(c.id, name);
        }
        let index = seal(&serde_json::to_vec(&(1, list))?, true, DOMAIN)?;
        atomic(&self.index(), &index)?;
        staged.clear();
        self.revision = Some(index);
        let old = std::mem::replace(&mut self.names, names);
        let mut result = Ok(());
        for (id, name) in old {
            if !self.names.contains_key(&id)
                && let Err(e) = fs::remove_file(self.file(&name))
                && e.kind() != io::ErrorKind::NotFound
            {
                result = Err(e);
            }
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_wrong_ciphertext() {
        let dir = std::env::temp_dir().join(format!("jarvis-vault-{}", random_name().unwrap()));
        let mut store = Store::new(dir.clone());
        let text = "Synthetic secret 123456";
        let content = Content {
            text: text.into(),
            html: b"<b>synthetic</b>".to_vec(),
            ..Default::default()
        };
        let mut c = Clip::new(content.clone(), "notepad.exe".into());
        c.pinned = true;
        store.save(&History(vec![c])).unwrap();
        for file in fs::read_dir(&dir).unwrap().flatten() {
            let bytes = fs::read(file.path()).unwrap();
            assert!(!bytes.windows(text.len()).any(|v| v == text.as_bytes()));
        }
        let got = store.load().unwrap();
        assert!(got.0[0].pinned);
        assert!(got.0[0].content.as_ref() == &content);
        store.save(&History::default()).unwrap();
        assert!(store.load().unwrap().0.is_empty());
        fs::write(store.index(), b"corrupt").unwrap();
        assert!(store.save(&History::default()).is_err());
        assert_eq!(fs::read(store.index()).unwrap(), b"corrupt");
        assert!(store.load().is_err());
        assert!(store.save(&History::default()).is_err());
        fs::remove_file(store.index()).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
