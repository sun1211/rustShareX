//! An in-memory server shared by the remote storage tests.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use sx_feature_remote_storage::{ProviderInfo, RemoteBackend, RemoteItem, RemoteSession};

/// Paths of one in-memory server; a value of `None` is a folder.
pub type Files = Arc<Mutex<BTreeMap<String, Option<Vec<u8>>>>>;

pub struct Backend(pub Files);

struct Session(Files);

pub fn item(path: &str, content: &Option<Vec<u8>>) -> RemoteItem {
    RemoteItem {
        name: path.rsplit('/').next().unwrap().to_owned(),
        path: path.to_owned(),
        is_directory: content.is_none(),
        size: content.as_ref().map(|c| c.len() as u64),
        modified_ms: None,
    }
}

impl RemoteBackend for Backend {
    fn providers(&self) -> Vec<ProviderInfo> {
        vec![ProviderInfo {
            id: "ftp:0".into(),
            label: "FTP: Home".into(),
            root: "/pics".into(),
        }]
    }

    fn open(&self, provider: &str) -> Result<Box<dyn RemoteSession>, String> {
        // Only the one account exists
        if provider == "ftp:0" {
            Ok(Box::new(Session(self.0.clone())))
        } else {
            Err(String::new())
        }
    }
}

impl RemoteSession for Session {
    fn list(&mut self, path: &str) -> Result<Vec<RemoteItem>, String> {
        let files = self.0.lock().unwrap();
        // A folder that is not there cannot be listed
        if !files.contains_key(path) {
            return Err("550 No such directory".into());
        }
        let prefix = format!("{path}/");
        Ok(files
            .iter()
            .filter(|(p, _)| p.strip_prefix(&prefix).is_some_and(|rest| !rest.contains('/')))
            .map(|(p, c)| item(p, c))
            .collect())
    }
    fn download(&mut self, path: &str) -> Result<Vec<u8>, String> {
        self.0
            .lock()
            .unwrap()
            .get(path)
            .cloned()
            .flatten()
            .ok_or_else(|| "missing".to_owned())
    }
    fn upload(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .insert(path.to_owned(), Some(bytes.to_vec()));
        Ok(())
    }
    fn make_directory(&mut self, path: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(path.to_owned(), None);
        Ok(())
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), String> {
        let mut files = self.0.lock().unwrap();
        let content = files.remove(from).ok_or("missing")?;
        files.insert(to.to_owned(), content);
        Ok(())
    }
    fn remove(&mut self, path: &str, _is_directory: bool) -> Result<(), String> {
        let prefix = format!("{path}/");
        self.0
            .lock()
            .unwrap()
            .retain(|p, _| p != path && !p.starts_with(&prefix));
        Ok(())
    }
    fn url(&mut self, path: &str) -> Result<String, String> {
        Ok(format!("https://cdn.example.com{path}"))
    }
    fn close(&mut self) {}
}
