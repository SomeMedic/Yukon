use super::route::{Slot, clean_label};
use super::stale;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{self, ErrorKind};
use std::path::Path;
use uuid::Uuid;
use yukon_fs::beneath::Folder;
use yukon_ui::i18n::t;

const LIMIT: usize = 32;
const MAX_BYTES: usize = 128 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Book {
    version: u8,
    pub owner: String,
    pub projects: Vec<Project>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Project {
    pub revision: Uuid,
    pub name: String,
    sites: [Option<String>; 3],
}

impl Project {
    pub(super) fn get(&self, slot: Slot) -> Option<&str> {
        self.sites[slot as usize].as_deref()
    }

    pub(super) fn slot(&self, site: &str) -> Option<Slot> {
        Slot::ALL
            .into_iter()
            .find(|&slot| self.get(slot) == Some(site))
    }

    pub(super) fn sites(&self) -> impl Iterator<Item = &str> {
        self.sites.iter().flatten().map(String::as_str)
    }

    fn valid(&self) -> bool {
        !self.revision.is_nil()
            && valid_name(&self.name)
            && Slot::ALL.into_iter().all(|slot| {
                self.get(slot).is_none_or(|site| {
                    slot.origin(site).as_deref() == Some(site) && self.slot(site) == Some(slot)
                })
            })
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= 64
        && !name.contains(['/', '\\', '@', '#', '?', '='])
        && clean_label(name)
}

fn valid_owner(owner: &str) -> bool {
    owner.len() == 64 && owner.bytes().all(|c| c.is_ascii_hexdigit())
}

impl Book {
    pub(super) fn project(&self, id: &str) -> Option<&Project> {
        let id = Uuid::parse_str(id).ok()?;
        self.projects.iter().find(|item| item.revision == id)
    }

    fn check(&self) -> io::Result<()> {
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        if self.version != 1
            || !valid_owner(&self.owner)
            || self.projects.len() > LIMIT
            || !self.projects.iter().all(|project| {
                project.valid()
                    && ids.insert(project.revision)
                    && names.insert(project.name.to_lowercase())
            })
        {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    pub(super) fn read(root: &Path, owner: String) -> io::Result<Self> {
        if !valid_owner(&owner) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let folder = Folder::open(root)?;
        let Some(bytes) =
            folder.read_path_bounded(&format!("Environments/{owner}.json"), MAX_BYTES)?
        else {
            return Ok(Self {
                version: 1,
                owner,
                projects: Vec::new(),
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
        root.create_folder("Environments")?;
        root.folder_at("Environments")?
            .replace(&format!("{}.json", self.owner), &bytes)
    }

    fn check_name(&self, name: &str, except: Option<Uuid>) -> Result<(), &'static str> {
        if !valid_name(name) {
            return Err(t(
                "Enter a project name of up to 64 characters. Leave out web addresses.",
            ));
        }
        if self.projects.iter().any(|item| {
            Some(item.revision) != except && item.name.to_lowercase() == name.to_lowercase()
        }) {
            return Err(t("Choose a different project name."));
        }
        Ok(())
    }

    pub(super) fn apply(
        &mut self,
        action: &str,
        input: &str,
    ) -> Result<Option<String>, &'static str> {
        let value = input.trim();
        let parts = action.split(':').collect::<Vec<_>>();
        let revision = Uuid::new_v4();
        match parts.as_slice() {
            ["create"] => {
                if self.projects.len() >= LIMIT {
                    return Err(t("You have 32 projects. Delete one to add another."));
                }
                self.check_name(value, None)?;
                self.projects.insert(
                    0,
                    Project {
                        revision,
                        name: value.to_owned(),
                        sites: Default::default(),
                    },
                );
            }
            ["name" | "delete", id] | ["save" | "remove", id, _] => {
                let project = self.project(id).ok_or_else(stale)?;
                let current = project.revision;
                if parts[0] == "delete" {
                    self.projects.retain(|p| p.revision != current);
                    return Ok(Some(String::new()));
                }
                if parts[0] == "name" {
                    self.check_name(value, Some(current))?;
                }
                let project = self
                    .projects
                    .iter_mut()
                    .find(|p| p.revision == current)
                    .ok_or_else(stale)?;
                if parts[0] == "name" {
                    project.name = value.to_owned();
                } else {
                    let slot = Slot::from_id(parts[2]).ok_or_else(stale)?;
                    project.sites[slot as usize] = if parts[0] == "save" {
                        let site = slot.origin(value).ok_or_else(|| t("Check the address. Only the scheme, host and optional port are allowed."))?;
                        if project.slot(&site).is_some_and(|other| other != slot) {
                            return Err(t(
                                "This project already uses that address for another environment.",
                            ));
                        }
                        Some(site)
                    } else {
                        project.get(slot).ok_or_else(stale)?;
                        None
                    };
                }
                project.revision = revision;
            }
            _ => return Ok(None),
        }
        Ok(Some(format!("edit:{revision}")))
    }
}
