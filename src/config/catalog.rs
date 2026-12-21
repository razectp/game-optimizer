use std::collections::BTreeSet;

/// Built-in known game process names.
pub struct GameCatalog;

impl GameCatalog {
    /// Default allowlist of known game process names.
    pub fn builtin_names() -> BTreeSet<String> {
        [
            "mir4g",
            "mir4",
            "mir4launcher",
            "wemade",
            "eldenring",
            "gta5",
            "gtav",
            "rdr2",
            "cs2",
            "valorant",
            "valorant-win64-shipping",
            "fortniteclient-win64-shipping",
            "league of legends",
            "leagueclient",
            "leagueclientux",
            "overwatch",
            "wow",
            "wowclassic",
            "dota2",
            "hl2",
            "csgo",
            "rocketleague",
            "apex_legends",
            "r5apex",
            "destiny2",
            "pathofexile",
            "pathofexile_x64",
            "pathofexilesteam",
            "lostark",
            "blackdesert64",
            "ffxiv_dx11",
            "genshinimpact",
            "starrail",
            "zenlesszonezero",
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    }

    /// Editors, shells, and media tools that should keep their working set.
    pub fn builtin_never_trim_names() -> BTreeSet<String> {
        [
            "cursor",
            "code",
            "code - insiders",
            "devenv",
            "idea64",
            "rider64",
            "windowsterminal",
            "powershell",
            "pwsh",
            "cmd",
            "windows terminal",
            "ffmpeg",
            "ffplay",
            "ffprobe",
            "handbrake",
            "handbrakecli",
            "obs64",
            "obs32",
            "obs",
            "afterfx",
            "blender",
            "capcut",
            "shotcut",
            "kdenlive",
            "resolve",
            "davinci resolve",
            "adobe premiere pro",
            "premiere pro",
            "adobe media encoder",
            "nvencc",
            "qsvencc",
            "vceencc",
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    }

    /// Browsers whose working set may be emptied to free RAM for games.
    pub fn builtin_reclaim_names() -> BTreeSet<String> {
        [
            "chrome",
            "chromium",
            "msedge",
            "microsoftedge",
            "firefox",
            "firefoxdeveloperedition",
            "librewolf",
            "waterfox",
            "brave",
            "opera",
            "operagx",
            "vivaldi",
            "thorium",
            "floorp",
            "palemoon",
            "seamonkey",
            "iexplore",
            "plugin-container",
            "arc",
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    }
}

/// Normalize a process name for allowlist comparison.
pub fn normalize_process_name(name: &str) -> String {
    let trimmed = name.trim().to_lowercase();
    trimmed.strip_suffix(".exe").unwrap_or(&trimmed).to_string()
}

/// Path fragments that strongly suggest a game install tree.
pub fn game_path_markers() -> &'static [&'static str] {
    &[
        r"\steam\steamapps\common\",
        r"\epic games\",
        r"\xboxgames\",
        r"\wemade\",
        r"\mir4\",
        r"\riot games\",
        r"\ubisoft\ubisoft game launcher\games\",
        r"\ea games\",
        r"\origin games\",
        r"\gog galaxy\games\",
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_exe_and_case() {
        assert_eq!(normalize_process_name("SampleGame.EXE"), "samplegame");
        assert_eq!(normalize_process_name("  samplegame  "), "samplegame");
    }

    #[test]
    fn builtin_includes_common_titles() {
        let names = GameCatalog::builtin_names();
        assert!(names.contains("mir4g"));
        assert!(names.contains("cs2"));
    }

    #[test]
    fn reclaim_allowlist_is_browsers_not_encoders() {
        let reclaim = GameCatalog::builtin_reclaim_names();
        assert!(reclaim.contains("chrome"));
        assert!(reclaim.contains("msedge"));
        assert!(reclaim.contains("firefox"));
        assert!(!reclaim.contains("ffmpeg"));
        assert!(!reclaim.contains("obs64"));
    }
}
