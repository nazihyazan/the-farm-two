use farm::GameState;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}};
use std::io::{self, Write};

#[derive(Clone, Serialize, Deserialize)]
pub struct Save {
    pub state: GameState,
    pub code: String,
    #[serde(default)] pub academy: BTreeSet<String>,
    #[serde(default)] pub trials: BTreeMap<String,u8>,
    #[serde(default)] pub season: usize,
    #[serde(default)] pub flat_view: bool,
    #[serde(default)] pub exercise_drafts: BTreeMap<String,String>,
}
impl Save {
    pub fn fresh(code: String) -> Self {
        Self { state:farm::economy::new_game(0),code,academy:BTreeSet::new(),trials:BTreeMap::new(),season:0,flat_view:false,exercise_drafts:BTreeMap::new() }
    }
}
pub fn directory() -> PathBuf {
    if let Some(p)=std::env::var_os("FARM_SAVE_DIR") {return p.into()}
    #[cfg(target_os="windows")]
    let root=std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os="macos")]
    let root=std::env::var_os("HOME").map(|p|PathBuf::from(p).join("Library/Application Support"));
    #[cfg(not(any(target_os="windows",target_os="macos")))]
    let root=std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(||std::env::var_os("HOME").map(|p|PathBuf::from(p).join(".local/share")));
    root.unwrap_or_else(std::env::temp_dir).join("the-farm-two")
}
pub fn load(path:&Path)->Result<Save,String> {
    let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
    if file.metadata().map_err(|e|e.to_string())?.len()>8*1024*1024 {return Err("Save exceeds 8 MiB".into())}
    let data:Save=serde_json::from_reader(file).map_err(|e|e.to_string())?;
    if !data.state.is_valid() || data.code.len()>200_000 || data.exercise_drafts.values().any(|s|s.len()>200_000) || data.exercise_drafts.values().map(String::len).sum::<usize>()>2_000_000 {return Err("Invalid farm save".into())}
    Ok(data)
}
pub fn write(path:&Path, save:&Save)->io::Result<()> {
    if !save.state.is_valid() || save.code.len()>200_000 || save.exercise_drafts.values().any(|s|s.len()>200_000)
        || save.exercise_drafts.values().map(String::len).sum::<usize>()>2_000_000 {
        return Err(io::Error::new(io::ErrorKind::InvalidData,"invalid or oversized save"));
    }
    let parent=path.parent().ok_or_else(||io::Error::other("Missing save directory"))?;
    std::fs::create_dir_all(parent)?;
    let temp=parent.join(format!(".save-{}-{}.tmp",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    let result=(|| {
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp)?;
        serde_json::to_writer(&mut file,save).map_err(io::Error::other)?;
        file.flush()?;file.sync_all()?;
        std::fs::rename(&temp,path)?;
        #[cfg(unix)]
        std::fs::File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err(){let _=std::fs::remove_file(temp);}
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_saves_keep_working_and_lesson_drafts_round_trip() {
        let fresh=Save::fresh("fn main() {}".into());
        let mut old=serde_json::to_value(&fresh).unwrap();
        old.as_object_mut().unwrap().remove("exercise_drafts");
        old.as_object_mut().unwrap().remove("flat_view");
        let mut restored:Save=serde_json::from_value(old).unwrap();
        assert!(restored.exercise_drafts.is_empty());
        assert!(!restored.flat_view);
        restored.exercise_drafts.insert("hello-farm".into(),"fn main() { println!(\"hi\"); }".into());
        let data=serde_json::to_vec(&restored).unwrap();
        let decoded:Save=serde_json::from_slice(&data).unwrap();
        assert_eq!(decoded.exercise_drafts,restored.exercise_drafts);
        assert_eq!(decoded.state.rng,restored.state.rng);
    }
}
