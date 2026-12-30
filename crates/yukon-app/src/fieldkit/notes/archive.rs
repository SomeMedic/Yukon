use super::*;
use std::io::{self, ErrorKind};
use std::path::Path;
use yukon_fs::beneath::Folder;

pub(super) const LIMIT: usize = 512;
const MAX_BYTES: usize = 6 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Book {
    version: u8,
    owner: String,
    pub(super) notes: Vec<Note>,
}

fn valid_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|c| c.is_ascii_hexdigit())
}

impl Book {
    fn check(&self) -> io::Result<()> {
        let mut ids = HashSet::new();
        if self.version != 1
            || !valid_key(&self.owner)
            || self.notes.len() > LIMIT
            || self.notes.iter().any(|note| {
                !ids.insert(note.revision)
                    || !valid_text(&note.text)
                    || note.label.len() > 768
                    || note.label.chars().any(char::is_control)
                    || !super::super::safe_url(&note.site)
                    || !url::Url::parse(&note.site)
                        .is_ok_and(|url| url.origin().ascii_serialization() == note.site)
                    || note.page.as_ref().is_some_and(|page| !valid_key(page))
            })
        {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    pub(super) fn read(root: &Path, owner: String) -> io::Result<Self> {
        if !valid_key(&owner) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let folder = Folder::open(root)?;
        let Some(bytes) = folder.read_path_bounded(&format!("Notes/{owner}.json"), MAX_BYTES)?
        else {
            return Ok(Self {
                version: 1,
                owner,
                notes: Vec::new(),
            });
        };
        let book: Book = serde_json::from_slice(&bytes)?;
        if book.owner != owner {
            return Err(ErrorKind::PermissionDenied.into());
        }
        book.check()?;
        Ok(book)
    }

    pub(super) fn write(&self, root: &Path) -> io::Result<()> {
        self.check()?;
        let bytes = serde_json::to_vec(self)?;
        if bytes.len() > MAX_BYTES {
            return Err(ErrorKind::FileTooLarge.into());
        }
        let root = Folder::open(root)?;
        root.create_folder("Notes")?;
        root.folder_at("Notes")?
            .replace(&format!("{}.json", self.owner), &bytes)
    }

    pub(super) fn change(
        &mut self,
        action: &str,
        body: &str,
        pages: &[Page],
    ) -> Result<&'static str, &'static str> {
        let missing = t("This note changed in another window. Reopen it before saving.");
        if let Some(key) = action.strip_prefix("remove:") {
            let at = self.position(key).ok_or(missing)?;
            self.notes.remove(at);
            return Ok(t("Note deleted."));
        }
        let text = body.trim();
        if !valid_text(text) {
            return Err(t("Enter a note of up to 8 KB."));
        }
        let mut note = if let Some(key) = action.strip_prefix("update:") {
            let at = self.position(key).ok_or(missing)?;
            self.notes.remove(at)
        } else {
            let item =
                draft(action, pages).ok_or_else(|| t("The tab changed. Choose a page again."))?;
            if self.notes.len() >= LIMIT {
                return Err(t("You have 512 notes. Delete an older one first."));
            }
            item
        };
        note.text = text.to_owned();
        note.revision = Uuid::new_v4();
        self.notes.insert(0, note);
        Ok(t("Note saved on this device."))
    }

    pub(super) fn position(&self, key: &str) -> Option<usize> {
        let id = Uuid::parse_str(key).ok()?;
        self.notes.iter().position(|note| note.revision == id)
    }
}

fn valid_text(body: &str) -> bool {
    !body.trim().is_empty()
        && body.len() <= 8192
        && !body
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\t')
}
