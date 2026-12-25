// The library contains only a random lookup ID. Detach it before deleting the
// credential so even a locked keychain cannot silently undo a local sign-out.
use super::*;
use keyring::Entry;
use uuid::Uuid;

const SERVICE: &str = "com.malevolentgods.launcher.preview.mg-connect";
const POINTER: &str = "connect-session";

pub(super) fn present(root: &Path) -> bool {
    root.join(POINTER).exists()
}

fn id(root: &Path) -> Result<Uuid> {
    Ok(Uuid::parse_str(&fs::read_to_string(root.join(POINTER))?)?)
}

fn entry(id: Uuid) -> Result<Entry> {
    Ok(Entry::new(SERVICE, &id.to_string())?)
}

pub(super) fn read(root: &Path) -> Result<Option<Session>> {
    if !present(root) {
        return Ok(None);
    }
    let entry = entry(id(root)?)?;
    match entry.get_password() {
        Ok(data) => Ok(Some(serde_json::from_str(&data)?)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn clear(root: &Path) -> Result<()> {
    let key = id(root).ok();
    let removed = fs::remove_file(root.join(POINTER));
    if let Some(key) = key {
        // Use a unique ID per sign-in. Cleanup cannot erase a newer login.
        std::thread::spawn(move || {
            if let Ok(item) = entry(key) {
                let _ = item.delete_credential();
            }
        });
    }
    match removed {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

// Credential writes can prompt or block. Prepare outside the account lock,
// then publish only if the request still owns the account ticket.
pub(super) struct Prepared(Option<Uuid>);
impl Prepared {
    pub(super) fn write(session: &Session) -> Result<Self> {
        let key = Uuid::new_v4();
        entry(key)?.set_password(&serde_json::to_string(session)?)?;
        Ok(Self(Some(key)))
    }
    pub(super) fn publish(mut self, root: &Path) -> Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(root)?;
        use std::io::Write;
        write!(file, "{}", self.0.unwrap())?;
        file.persist(root.join(POINTER))?;
        self.0 = None;
        Ok(())
    }
}
impl Drop for Prepared {
    fn drop(&mut self) {
        if let Some(key) = self.0
            && let Ok(item) = entry(key)
        {
            let _ = item.delete_credential();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corrupt_pointer_is_recoverable_on_sign_out() -> Result<()> {
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join(POINTER), "invalid")?;
        assert!(read(dir.path()).is_err());
        clear(dir.path())?;
        assert!(read(dir.path())?.is_none());
        Ok(())
    }

    #[test]
    #[ignore = "writes and removes a disposable credential in the native user store"]
    fn native_session_round_trip() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = Session {
            url: "wss://connect.example.org".into(),
            secret: Uuid::new_v4().to_string(),
            email: "test@example.org".into(),
            until: now_ms() + SHORT,
            legacy: true,
        };
        let prepared = Prepared::write(&s)?;
        let key = prepared.0.unwrap();
        prepared.publish(dir.path())?;
        let loaded = read(dir.path());
        let pointer = fs::read_to_string(dir.path().join(POINTER))?;
        clear(dir.path())?;
        assert_eq!(loaded?.unwrap().secret, s.secret);
        assert!(!pointer.contains(&s.secret));
        assert!(read(dir.path())?.is_none());
        for _ in 0..50 {
            if matches!(entry(key)?.get_password(), Err(keyring::Error::NoEntry)) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err("Credential still present after sign-out".into())
    }
}
