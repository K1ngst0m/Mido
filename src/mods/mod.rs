//! Common mod formats. Installation and loading use the same manifest and validators.
pub mod archive;
pub mod browser;
pub mod charset;
pub mod code;
pub mod language;
pub mod message;
pub mod model;
pub mod prewarm;
pub mod transaction;

use crate::Result;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use zakuro_fs::Title;
fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}
fn half(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(data[at..at + 2].try_into().unwrap())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(default)]
    pub packages: Vec<String>,
    pub textures: Option<zakuro_gpu::pack::Rules>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub api: u16,
    pub id: String,
    pub version: String,
    pub code_sha256: String,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub conflicts: Vec<String>,
    #[serde(default)]
    pub overrides: Vec<String>,
    #[serde(default)]
    pub ui: BTreeMap<String, String>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub models: BTreeMap<String, String>,
    #[serde(default)]
    pub archive: BTreeMap<String, String>,
    #[serde(default)]
    pub messages: Vec<Message>,
    pub code_patch: Option<String>,
    pub battle_reward: Option<String>,
    pub battle_experience: Option<String>,
    pub skill_cost: Option<String>,
    pub font: Option<charset::Typeface>,
    pub language: Option<language::Language>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub file: String,
    pub id: u32,
    pub from: String,
    pub to: String,
}

pub fn safe_path(p: &str) -> Result<()> {
    if p.is_empty()
        || p.len() > 240
        || p.contains(['\\', ':', '\0'])
        || p.split('/')
            .any(|s| s.is_empty() || s == "." || s == ".." || s.ends_with([' ', '.']))
    {
        return Err(format!("Invalid relative path {p:?}").into());
    }
    Ok(())
}
pub fn original<'a>(t: &'a Title, p: &str) -> Result<&'a [u8]> {
    safe_path(p)?;
    let file = t.romfs.as_ref().ok_or("No RomFS")?.lookup(p)?;
    t.read_romfs(&file, 0, file.data_size as usize)
        .ok_or_else(|| format!("Missing RomFS file: {p}").into())
}
pub fn local(root: &Path, path: &str) -> Result<Vec<u8>> {
    safe_path(path)?;
    let file = root.join(path).canonicalize()?;
    if !file.starts_with(root) || !file.is_file() {
        return Err(format!("Invalid package file {path:?}").into());
    }
    Ok(fs::read(file)?)
}
/// Keep precise diagnostics for setup and logs, while giving both game
/// menus the IDs to act on before a potentially long resource path.
#[derive(Debug)]
pub enum Conflict {
    Excludes(String, String),
    Overlap(String, String, String),
    Requires(String, String),
}
impl std::error::Error for Conflict {}
impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Excludes(a, b) => write!(f, "{a} conflicts with {b}"),
            Self::Overlap(a, b, key) => write!(f, "Conflicting edits to {key} by {a} and {b}"),
            Self::Requires(id, dep) => write!(f, "{id} requires {dep} earlier in load order"),
        }
    }
}
impl Conflict {
    pub fn notice(&self) -> String {
        use crate::i18n as t;
        match self {
            Self::Excludes(a, b) => format!("{}  {a} / {b}", t::MOD_CONFLICT),
            Self::Overlap(a, b, key) => format!("{}  {a} / {b}  ({key})", t::MOD_CONFLICT),
            Self::Requires(id, dep) => format!("{}  {dep} > {id}", t::MOD_DEPENDENCY),
        }
    }
}

pub fn claim(owners: &mut BTreeMap<String, String>, key: String, m: &Manifest) -> Result<()> {
    if let Some(prev) = owners.get(&key) {
        if prev.starts_with('@')
            || !m.overrides.contains(prev)
            || matches!(
                key.as_str(),
                "battle_reward" | "battle_experience" | "skill_cost"
            )
            || prev == &m.id
        {
            return Err(Conflict::Overlap(prev.clone(), m.id.clone(), key).into());
        }
    }
    owners.insert(key, m.id.clone());
    Ok(())
}
