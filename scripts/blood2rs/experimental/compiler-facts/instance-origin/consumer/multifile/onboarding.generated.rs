// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
/// `--onboarding` / `--onboarding-step N`: start on the walkthrough's page N (1-based, clamped by boot).
pub(crate) fn cli_open_onboarding(opts: &mut CliOptions, page: u64) -> () {
((*opts)).onboarding = true;
((*opts)).has_explicit_mode = true;
((*opts)).initial_mode = ViewMode::Onboarding;
((*opts)).onboarding_step = if (((page) > (0u64))) {
(page).checked_sub(1u64).expect("Blood integer arithmetic trap")
} else {
0u64
}
}

pub struct CliOptions { pub start_hidden: bool,
pub resident: bool,
pub cli_hotkey: SummonHotkey,
pub custom_roots: Vec<String>,
pub glass_preset: u64,
pub headless: bool,
pub headless_daemon: bool,
pub socket_path: String,
pub allow_private: bool,
pub start_knobs: bool,
pub dev: bool,
pub pin_dev: bool,
pub dev_session_path: String,
pub shader_dir: String,
pub synthetic_catalog: bool,
pub has_explicit_mode: bool,
pub demo: bool,
pub bench: bool,
pub bench_summon: bool,
pub bench_json: bool,
pub bench_screens: bool,
pub bench_screens_json: bool,
pub has_explain: bool,
pub explain_query: String,
pub has_motion_trace: bool,
pub motion_trace_target: String,
pub initial_mode: ViewMode,
pub initial_dict_tab: DictTab,
/// `--headless-card ax|hotkey|…`: open that card, or the ⌘K popover's hotkey recorder, over the
/// first frame (demo or headless proofs only).
pub proof_card: String,
/// `--settings-tab SLUG`: open Settings on that section tab (demo or headless proofs only).
pub proof_settings_tab: String,
/// `--settings-page NAME`: open that full-panel Settings sub-view with demo content (demo or headless proofs only).
pub proof_settings_page: String,
/// `--widgets weather,schedule`: show exactly these Root widgets over demo data (demo or headless proofs only).
pub proof_widgets: String,
/// `--fallbacks ai,g,wiki`: use these fallback commands, in order (demo or headless proofs only).
pub proof_fallbacks: String,
/// `--headless-strip`: select the first Root widget on the first frame (demo or headless proofs only).
pub proof_strip: bool,
/// `--headless-cmd-held`: render with ⌘ held on the first frame (demo or headless proofs only).
pub proof_cmd_held: bool,
/// `--accent copper`: draw with that accent preset (demo or headless proofs only).
pub proof_accent: AccentPreset,
/// `--icon FINISH`: App icon finish (demo or headless proofs only).
pub proof_icon: String,
/// `--blood`: enable the Thread icon variant in demo/headless proofs.
pub proof_blood: bool,
/// `--light` / `--dark`: hold that appearance, so either theme can be proofed (demo or headless only).
pub proof_appearance: AppearanceMode,
/// `--headless-timers empty|single`: override the demo timers fixture in headless proofs.
pub proof_timers: String,
pub proof_monitor: String,
/// `--headless-camera-scan qr|barcode`: seed a synthetic Camera QR/barcode detection in headless proofs.
pub proof_camera_scan: String,
/// `--weather-units c|f`: show the demo forecast in °C or °F (demo or headless proofs only).
pub proof_weather_units: WeatherUnits,
pub proof_weather: String,
/// `--headless-confetti MS`: draw Confetti's Flood frozen MS milliseconds in (demo or headless proofs only).
pub proof_confetti_ms: Option<u32>,
/// `--confetti-seed N`: the seed of the Flood the Confetti proof draws.
pub proof_confetti_seed: u64,
/// `--reduced-motion`: proof with Reduce Motion on (demo or headless proofs only).
pub proof_reduced_motion: bool,
/// `--onboarding`: open the first-run walkthrough; `--onboarding-step N` opens it on page N (1-based).
pub onboarding: bool,
pub onboarding_step: u64,
/// `--help` / `-h`: print `CLI_USAGE` and exit before touching the panel or hotkey.
pub show_help: bool,
/// Positional `switchblade://...` deep link (forwarded to a running daemon, or handled at boot).
pub startup_url: String,
/// `--version` / `-V`: print version and build channel and exit 0.
pub show_version: bool,
/// The first flag `main` can't run with; it prints why and exits 2 without opening the panel.
pub problem: Option<CliProblem> }

#[derive(PartialEq, Clone, Copy)]
pub enum ViewMode { Root, Clipboard, Emoji, Gif, Camera, Processes, Weather, Schedule, Chat, Widgets, Audio, Bluetooth, Snippets, Quicklinks, Dictionary, Timers, Tabs, Windows, MenuItems, CalcHistory, Storage, Settings, AppIcon, Contacts, SystemMonitor, Translate, Scratchpad, Onboarding, Speedtest, Uninstall, Plugin }

/// Preferred global summon chord (`overrides.tsv` `K\t<slug>`; `H\t` is already
/// taken by per-item `UserHotkey` rows, and `Auto` omits the `K\t` row).
#[derive(PartialEq, Clone, Copy)]
pub enum SummonHotkey { Auto, CmdSpace, OptSpace, CtrlSpace, Copilot, DoubleTap {
mods: u32
}, Custom {
mac_keycode: u32,
mods: u32,
key_ascii: u32
} }

#[derive(PartialEq, Clone, Copy)]
pub enum DictTab { Definitions, Thesaurus, Etymology }

#[derive(PartialEq, Clone, Copy)]
pub enum AccentPreset { Sapphire, Monochrome, Copper, Teal }

/// Which theme the built-in presets draw in: the system's, or one held whatever the system says.
#[derive(PartialEq, Clone, Copy)]
pub enum AppearanceMode { System, Dark, Light }

#[derive(PartialEq, Clone, Copy)]
pub enum WeatherUnits { Imperial, Metric }

/// Fixed seed for demo, headless proofs and tests, so every capture draws the same flood.
pub(crate) const CONFETTI_DEMO_SEED: u64 = 0x5357_424c_434e_4654u64;

/// A command line `main` refuses before it opens the panel or registers a hotkey.
pub enum CliProblem { UnknownFlag {
flag: String
}, MissingValue {
flag: String
}, InvalidUrl {
message: String
} }

