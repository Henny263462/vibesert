use std::path::{Path, PathBuf};

const SHOWN: &[&str] =
    &["pdf", "txt", "md", "png", "jpg", "jpeg", "gif", "webp", "docx", "doc", "odt", "pptx", "ppt", "odp", "xlsx", "xls", "ods", "mp3", "mp4", "csv"];
const RESERVED: &[&str] = &["con", "prn", "aux", "nul"];

pub fn clean(name: &str) -> String {
    let bad = |letter: char| letter.is_control() || "<>:\"/\\|?*\u{202e}\u{202d}\u{2066}\u{2067}".contains(letter);
    let name: String = name.chars().map(|letter| if bad(letter) { '_' } else { letter }).take(150).collect();
    let name = name.trim().trim_end_matches(['.', ' ']).trim_start_matches('.').to_string();
    let stem = name.split('.').next().unwrap_or_default().to_lowercase();
    let port = stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt"));
    if name.is_empty() || RESERVED.contains(&stem.as_str()) || port { format!("_{name}") } else { name }
}

pub fn free(folder: &Path, name: &str) -> PathBuf {
    let name = clean(name);
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) if !stem.is_empty() => (stem.to_string(), format!(".{end}")),
        _ => (name.clone(), String::new()),
    };
    let tries = (1..).map(|count| if count == 1 { name.clone() } else { format!("{stem} ({count}){end}") });
    tries.map(|name| folder.join(name)).find(|path| !path.exists()).expect("name")
}

pub fn downloads() -> PathBuf {
    match std::env::var_os("VIBESERT_HOME") {
        Some(folder) => PathBuf::from(folder).join("downloads"),
        None => dirs::download_dir().or_else(dirs::home_dir).unwrap_or_default(),
    }
}

pub fn opens(path: &Path) -> bool {
    path.extension().is_some_and(|end| SHOWN.contains(&end.to_string_lossy().to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside_the_folder() {
        assert_eq!(clean("..\\..\\x.exe"), "_.._x.exe");
        assert_eq!(clean("../a:b.pdf. "), "_a_b.pdf");
        assert_eq!((clean("CON.txt").as_str(), clean("com1").as_str(), clean(" ").as_str()), ("_CON.txt", "_com1", "_"));
        assert_eq!(clean("Arbeitsblatt Ü1.pdf"), "Arbeitsblatt Ü1.pdf");
        assert!(opens(Path::new("a.PDF")) && !opens(Path::new("a.exe")) && !opens(Path::new("a.lnk")) && !opens(Path::new("a")));
    }
}
