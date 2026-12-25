//! Launch flag model.
//!
//! `QuickOptions` is the state behind the checkbox grid shown next to the Run
//! button. `LaunchOptions` adds the advanced fields that are read from text
//! inputs at launch time and knows how to turn everything into CLI arguments
//! and umu environment variables.

use std::path::PathBuf;

/// The mutually exclusive `--use-angle=` backends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AngleBackend {
    Gl,
    Vulkan,
}

impl AngleBackend {
    pub fn flag(self) -> &'static str {
        match self {
            AngleBackend::Gl => "--use-angle=gl",
            AngleBackend::Vulkan => "--use-angle=vulkan",
        }
    }
}

/// One checkbox in the quick-option area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickArg {
    Angle(AngleBackend),
    /// Sets `PROTON_USE_WINED3D=1` in the launch environment.
    ProtonUseWined3d,
    /// Sets `WINEDLLOVERRIDES=winhttp=n,b` in the launch environment.
    WinedllOverridesWinhttp,
}

impl QuickArg {
    /// Display order of the ANGLE renderer checkboxes.
    pub const ANGLES: [QuickArg; 2] = [
        QuickArg::Angle(AngleBackend::Gl),
        QuickArg::Angle(AngleBackend::Vulkan),
    ];

    /// Quick environment toggles.
    pub const ENV_TOGGLES: [QuickArg; 2] = [
        QuickArg::ProtonUseWined3d,
        QuickArg::WinedllOverridesWinhttp,
    ];

    /// Stable element id.
    pub fn id(self) -> &'static str {
        match self {
            QuickArg::Angle(AngleBackend::Gl) => "quick-angle-gl",
            QuickArg::Angle(AngleBackend::Vulkan) => "quick-angle-vulkan",
            QuickArg::ProtonUseWined3d => "quick-proton-use-wined3d",
            QuickArg::WinedllOverridesWinhttp => "quick-winedlloverrides-winhttp",
        }
    }

    /// The literal text shown as the checkbox label.
    pub fn flag(self) -> &'static str {
        match self {
            QuickArg::Angle(backend) => backend.flag(),
            QuickArg::ProtonUseWined3d => "PROTON_USE_WINED3D=1",
            QuickArg::WinedllOverridesWinhttp => "WINEDLLOVERRIDES=\"winhttp=n,b\"",
        }
    }

    pub fn is_checked(self, quick: &QuickOptions) -> bool {
        match self {
            QuickArg::Angle(backend) => quick.angle == Some(backend),
            QuickArg::ProtonUseWined3d => quick.wined3d,
            QuickArg::WinedllOverridesWinhttp => quick.winedll_winhttp,
        }
    }

    /// Apply a checkbox click. ANGLE flags are mutually exclusive: checking
    /// one replaces the current backend, unchecking it clears the backend.
    pub fn apply(self, quick: &mut QuickOptions, checked: bool) {
        match self {
            QuickArg::Angle(backend) => {
                if checked {
                    quick.angle = Some(backend);
                } else if quick.angle == Some(backend) {
                    quick.angle = None;
                }
            }
            QuickArg::ProtonUseWined3d => quick.wined3d = checked,
            QuickArg::WinedllOverridesWinhttp => quick.winedll_winhttp = checked,
        }
    }
}

/// State of the quick-argument checkboxes.
#[derive(Clone, Debug, Default)]
pub struct QuickOptions {
    pub angle: Option<AngleBackend>,
    pub wined3d: bool,
    pub winedll_winhttp: bool,
}

impl QuickOptions {
    /// Flags produced by the quick checkboxes, in a stable order.
    pub fn args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(angle) = self.angle {
            args.push(angle.flag().to_string());
        }
        args
    }

    /// Environment variables produced by the quick checkboxes.
    pub fn env_vars(&self) -> Vec<(String, String)> {
        let mut vars = Vec::new();
        if self.wined3d {
            vars.push(("PROTON_USE_WINED3D".to_string(), "1".to_string()));
        }
        if self.winedll_winhttp {
            vars.push(("WINEDLLOVERRIDES".to_string(), "winhttp=n,b".to_string()));
        }
        vars
    }
}

/// Everything needed to build one launch command.
#[derive(Clone, Debug, Default)]
pub struct LaunchOptions {
    pub quick: QuickOptions,
    pub extra_args: String,
    pub extra_env: String,
    pub game_id: String,
    pub wine_prefix: String,
    pub proton_path: String,
    /// Whether umu may check for and download Proton / Steam Runtime updates.
    pub allow_updates: bool,
}

/// umu-run's network defaults are a 5 second timeout with 3 retries, so its
/// Proton release lookup and Steam Runtime update check can each stall for
/// tens of seconds before falling back when there is no network. When the
/// user does not allow updates, use a tiny timeout that can never complete a
/// network request so every update check fails immediately; Extra environment
/// is applied afterwards and can override either value.
const NO_UPDATE_HTTP_ENV: [(&str, &str); 2] = [
    ("UMU_HTTP_TIMEOUT", "0.001"),
    ("UMU_HTTP_RETRIES", "0"),
];

impl LaunchOptions {
    /// Arguments passed after the executable path.
    pub fn args(&self) -> Vec<String> {
        let mut args = self.quick.args();
        args.extend(split_args(&self.extra_args));
        args
    }

    /// Non-empty environment variables for `umu-run`. Extra `KEY=VALUE` pairs
    /// are applied last, so they can override the fields above.
    pub fn env_vars(&self) -> Vec<(String, String)> {
        let mut vars = Vec::new();

        let game_id = self.game_id.trim();
        if !game_id.is_empty() {
            vars.push(("GAMEID".to_string(), game_id.to_string()));
        }

        for (key, value) in [
            ("WINEPREFIX", self.wine_prefix.as_str()),
            ("PROTONPATH", self.proton_path.as_str()),
        ] {
            let value = value.trim();
            if !value.is_empty() {
                vars.push((key.to_string(), expand_tilde(value)));
            }
        }

        vars.extend(self.quick.env_vars());
        if !self.allow_updates {
            vars.extend(
                NO_UPDATE_HTTP_ENV
                    .iter()
                    .map(|(key, value)| (key.to_string(), value.to_string())),
            );
        }
        vars.extend(parse_env_vars(&self.extra_env));
        vars
    }
}

/// Parse extra environment variables: whitespace-separated `KEY=VALUE`
/// entries, with `'`/`"` quoting supported for values containing spaces.
/// Tokens without a non-empty key are ignored.
fn parse_env_vars(input: &str) -> Vec<(String, String)> {
    split_args(input)
        .into_iter()
        .filter_map(|token| {
            let (key, value) = token.split_once('=')?;
            if key.is_empty() {
                return None;
            }
            Some((key.to_string(), value.to_string()))
        })
        .collect()
}

/// Split an argument string like a shell would for the subset we support:
/// whitespace separated, with `'` and `"` grouping. There is no variable
/// expansion and no backslash escaping; this is for game arguments, not a
/// shell.
fn split_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in input.chars() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => current.push(ch),
            None => match ch {
                '"' | '\'' => quote = Some(ch),
                c if c.is_whitespace() => {
                    if !current.is_empty() {
                        args.push(std::mem::take(&mut current));
                    }
                }
                c => current.push(c),
            },
        }
    }

    if !current.is_empty() {
        args.push(current);
    }

    args
}

/// Expand a leading `~` the way a login shell would. umu reads WINEPREFIX and
/// PROTONPATH directly from its environment, so the GUI has to do this itself.
fn expand_tilde(value: &str) -> String {
    let Some(home) = std::env::var_os("HOME") else {
        return value.to_string();
    };

    if value == "~" {
        return PathBuf::from(home).to_string_lossy().into_owned();
    }

    if let Some(rest) = value.strip_prefix("~/") {
        return PathBuf::from(home).join(rest).to_string_lossy().into_owned();
    }

    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_args_handles_quotes_and_whitespace() {
        assert_eq!(
            split_args("-windowed  -cfg 'my folder/a.ini' \"two words\""),
            vec!["-windowed", "-cfg", "my folder/a.ini", "two words"]
        );
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn quick_args_contain_only_the_selected_angle_backend() {
        let quick = QuickOptions {
            angle: Some(AngleBackend::Gl),
            ..Default::default()
        };
        assert_eq!(quick.args(), vec!["--use-angle=gl"]);
    }

    #[test]
    fn angle_choices_are_exclusive() {
        let mut quick = QuickOptions::default();

        QuickArg::Angle(AngleBackend::Gl).apply(&mut quick, true);
        assert_eq!(quick.angle, Some(AngleBackend::Gl));

        QuickArg::Angle(AngleBackend::Vulkan).apply(&mut quick, true);
        assert_eq!(quick.angle, Some(AngleBackend::Vulkan));
        assert!(!QuickArg::Angle(AngleBackend::Gl).is_checked(&quick));

        QuickArg::Angle(AngleBackend::Vulkan).apply(&mut quick, false);
        assert_eq!(quick.angle, None);
    }

    #[test]
    fn launch_args_put_quick_flags_before_extra_args() {
        let options = LaunchOptions {
            quick: QuickOptions {
                angle: Some(AngleBackend::Vulkan),
                ..Default::default()
            },
            extra_args: "-windowed -nolauncher".into(),
            ..Default::default()
        };

        assert_eq!(
            options.args(),
            vec!["--use-angle=vulkan", "-windowed", "-nolauncher"]
        );
    }

    #[test]
    fn wined3d_quick_toggle_sets_env_not_an_argument() {
        let mut quick = QuickOptions::default();
        QuickArg::ProtonUseWined3d.apply(&mut quick, true);

        assert!(quick.wined3d);
        assert!(quick.args().is_empty());
        assert_eq!(
            quick.env_vars(),
            vec![("PROTON_USE_WINED3D".to_string(), "1".to_string())]
        );

        QuickArg::ProtonUseWined3d.apply(&mut quick, false);
        assert!(!quick.wined3d);
        assert!(quick.env_vars().is_empty());
    }

    #[test]
    fn wined3d_quick_toggle_is_included_in_launch_env() {
        let options = LaunchOptions {
            quick: QuickOptions {
                wined3d: true,
                ..Default::default()
            },
            extra_env: "PROTON_USE_WINED3D=0 PROTON_LOG=1".into(),
            ..Default::default()
        };

        assert_eq!(
            options.env_vars(),
            vec![
                ("PROTON_USE_WINED3D".to_string(), "1".to_string()),
                ("UMU_HTTP_TIMEOUT".to_string(), "0.001".to_string()),
                ("UMU_HTTP_RETRIES".to_string(), "0".to_string()),
                ("PROTON_USE_WINED3D".to_string(), "0".to_string()),
                ("PROTON_LOG".to_string(), "1".to_string()),
            ]
        );
    }

    #[test]
    fn winedll_overrides_quick_toggle_sets_env_not_an_argument() {
        let mut quick = QuickOptions::default();
        QuickArg::WinedllOverridesWinhttp.apply(&mut quick, true);

        assert!(quick.winedll_winhttp);
        assert!(quick.args().is_empty());
        assert_eq!(
            quick.env_vars(),
            vec![(
                "WINEDLLOVERRIDES".to_string(),
                "winhttp=n,b".to_string()
            )]
        );

        QuickArg::WinedllOverridesWinhttp.apply(&mut quick, false);
        assert!(!quick.winedll_winhttp);
        assert!(quick.env_vars().is_empty());
    }

    #[test]
    fn empty_environment_fields_are_skipped() {
        let options = LaunchOptions {
            game_id: "  ".into(),
            wine_prefix: "".into(),
            proton_path: "GE-Proton".into(),
            ..Default::default()
        };

        assert_eq!(
            options.env_vars(),
            vec![
                ("PROTONPATH".to_string(), "GE-Proton".to_string()),
                ("UMU_HTTP_TIMEOUT".to_string(), "0.001".to_string()),
                ("UMU_HTTP_RETRIES".to_string(), "0".to_string()),
            ]
        );
    }

    #[test]
    fn extra_env_parses_key_value_pairs() {
        let options = LaunchOptions {
            extra_env: "PROTON_LOG=1 WINEDEBUG=-all 'FOO=bar baz' BROKEN =x FOO2=a=b".into(),
            ..Default::default()
        };

        assert_eq!(
            options.env_vars(),
            vec![
                ("UMU_HTTP_TIMEOUT".to_string(), "0.001".to_string()),
                ("UMU_HTTP_RETRIES".to_string(), "0".to_string()),
                ("PROTON_LOG".to_string(), "1".to_string()),
                ("WINEDEBUG".to_string(), "-all".to_string()),
                ("FOO".to_string(), "bar baz".to_string()),
                ("FOO2".to_string(), "a=b".to_string()),
            ]
        );
    }

    #[test]
    fn extra_env_is_applied_after_named_variables() {
        let options = LaunchOptions {
            game_id: "base".into(),
            extra_env: "GAMEID=custom PROTON_LOG=1".into(),
            ..Default::default()
        };

        assert_eq!(
            options.env_vars(),
            vec![
                ("GAMEID".to_string(), "base".to_string()),
                ("UMU_HTTP_TIMEOUT".to_string(), "0.001".to_string()),
                ("UMU_HTTP_RETRIES".to_string(), "0".to_string()),
                ("GAMEID".to_string(), "custom".to_string()),
                ("PROTON_LOG".to_string(), "1".to_string()),
            ]
        );
    }

    #[test]
    fn allowing_updates_omits_the_short_http_override() {
        let options = LaunchOptions {
            allow_updates: true,
            ..Default::default()
        };

        assert!(options.env_vars().is_empty());
    }

    #[test]
    fn extra_env_can_override_http_defaults() {
        let options = LaunchOptions {
            extra_env: "UMU_HTTP_TIMEOUT=5 UMU_HTTP_RETRIES=3".into(),
            ..Default::default()
        };

        assert_eq!(
            options.env_vars(),
            vec![
                ("UMU_HTTP_TIMEOUT".to_string(), "0.001".to_string()),
                ("UMU_HTTP_RETRIES".to_string(), "0".to_string()),
                ("UMU_HTTP_TIMEOUT".to_string(), "5".to_string()),
                ("UMU_HTTP_RETRIES".to_string(), "3".to_string()),
            ]
        );
    }
}
