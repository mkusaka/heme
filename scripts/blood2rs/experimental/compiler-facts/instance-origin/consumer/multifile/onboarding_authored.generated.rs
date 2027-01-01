// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
#[test]
#[doc = "switchblade.origin CLI default initializes every field"]
fn b2r_test_16() {
{ let mut opts: CliOptions = CliOptions {start_hidden: false, resident: false, cli_hotkey: SummonHotkey::Auto, custom_roots: Vec::new(), glass_preset: 0u64, headless: false, headless_daemon: false, socket_path: "".to_owned(), allow_private: false, start_knobs: false, dev: false, pin_dev: false, dev_session_path: "".to_owned(), shader_dir: "".to_owned(), synthetic_catalog: false, has_explicit_mode: false, demo: false, bench: false, bench_summon: false, bench_json: false, bench_screens: false, bench_screens_json: false, has_explain: false, explain_query: "".to_owned(), has_motion_trace: false, motion_trace_target: "all".to_owned(), initial_mode: ViewMode::Root, initial_dict_tab: DictTab::Definitions, proof_card: "".to_owned(), proof_settings_tab: "".to_owned(), proof_settings_page: "".to_owned(), proof_widgets: "".to_owned(), proof_fallbacks: "".to_owned(), proof_strip: false, proof_cmd_held: false, proof_accent: AccentPreset::Sapphire, proof_icon: "".to_owned(), proof_blood: false, proof_appearance: AppearanceMode::System, proof_timers: "".to_owned(), proof_monitor: "".to_owned(), proof_camera_scan: "".to_owned(), proof_weather_units: WeatherUnits::Imperial, proof_weather: "".to_owned(), proof_confetti_ms: None, proof_confetti_seed: CONFETTI_DEMO_SEED, proof_reduced_motion: false, onboarding: false, onboarding_step: 0u64, show_help: false, startup_url: "".to_owned(), show_version: false, problem: None}; {
assert!((((opts).start_hidden) == (false)), "Blood assertion");
assert!((((opts).resident) == (false)), "Blood assertion");
assert!(matches!((opts).cli_hotkey, SummonHotkey::Auto), "Blood assertion");
assert!((((((opts).custom_roots).len() as u64)) == (0u64)), "Blood assertion");
assert!((((opts).glass_preset) == (0u64)), "Blood assertion");
assert!((((opts).headless) == (false)), "Blood assertion");
assert!((((opts).headless_daemon) == (false)), "Blood assertion");
assert!(((&*((opts).socket_path)) == (&*(""))), "Blood assertion");
assert!((((opts).allow_private) == (false)), "Blood assertion");
assert!((((opts).start_knobs) == (false)), "Blood assertion");
assert!((((opts).dev) == (false)), "Blood assertion");
assert!((((opts).pin_dev) == (false)), "Blood assertion");
assert!(((&*((opts).dev_session_path)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).shader_dir)) == (&*(""))), "Blood assertion");
assert!((((opts).synthetic_catalog) == (false)), "Blood assertion");
assert!((((opts).has_explicit_mode) == (false)), "Blood assertion");
assert!((((opts).demo) == (false)), "Blood assertion");
assert!((((opts).bench) == (false)), "Blood assertion");
assert!((((opts).bench_summon) == (false)), "Blood assertion");
assert!((((opts).bench_json) == (false)), "Blood assertion");
assert!((((opts).bench_screens) == (false)), "Blood assertion");
assert!((((opts).bench_screens_json) == (false)), "Blood assertion");
assert!((((opts).has_explain) == (false)), "Blood assertion");
assert!(((&*((opts).explain_query)) == (&*(""))), "Blood assertion");
assert!((((opts).has_motion_trace) == (false)), "Blood assertion");
assert!(((&*((opts).motion_trace_target)) == (&*("all"))), "Blood assertion");
assert!(matches!((opts).initial_mode, ViewMode::Root), "Blood assertion");
assert!(matches!((opts).initial_dict_tab, DictTab::Definitions), "Blood assertion");
assert!(((&*((opts).proof_card)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_tab)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_page)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_widgets)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_fallbacks)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_strip) == (false)), "Blood assertion");
assert!((((opts).proof_cmd_held) == (false)), "Blood assertion");
assert!(matches!((opts).proof_accent, AccentPreset::Sapphire), "Blood assertion");
assert!(((&*((opts).proof_icon)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_blood) == (false)), "Blood assertion");
assert!(matches!((opts).proof_appearance, AppearanceMode::System), "Blood assertion");
assert!(((&*((opts).proof_timers)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_monitor)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_camera_scan)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_weather_units, WeatherUnits::Imperial), "Blood assertion");
assert!(((&*((opts).proof_weather)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_confetti_ms, None), "Blood assertion");
assert!((((opts).proof_confetti_seed) == (6005341523435996756u64)), "Blood assertion");
assert!((((opts).proof_reduced_motion) == (false)), "Blood assertion");
assert!((((opts).onboarding) == (false)), "Blood assertion");
assert!((((opts).onboarding_step) == (0u64)), "Blood assertion");
assert!((((opts).show_help) == (false)), "Blood assertion");
assert!(((&*((opts).startup_url)) == (&*(""))), "Blood assertion");
assert!((((opts).show_version) == (false)), "Blood assertion");
assert!(matches!((opts).problem, None), "Blood assertion")
} }
}

#[test]
#[doc = "switchblade.origin CLI onboarding all fields page 0"]
fn b2r_test_17() {
{ let mut opts: CliOptions = CliOptions {start_hidden: false, resident: false, cli_hotkey: SummonHotkey::Auto, custom_roots: Vec::new(), glass_preset: 0u64, headless: false, headless_daemon: false, socket_path: "".to_owned(), allow_private: false, start_knobs: false, dev: false, pin_dev: false, dev_session_path: "".to_owned(), shader_dir: "".to_owned(), synthetic_catalog: false, has_explicit_mode: false, demo: false, bench: false, bench_summon: false, bench_json: false, bench_screens: false, bench_screens_json: false, has_explain: false, explain_query: "".to_owned(), has_motion_trace: false, motion_trace_target: "all".to_owned(), initial_mode: ViewMode::Root, initial_dict_tab: DictTab::Definitions, proof_card: "".to_owned(), proof_settings_tab: "".to_owned(), proof_settings_page: "".to_owned(), proof_widgets: "".to_owned(), proof_fallbacks: "".to_owned(), proof_strip: false, proof_cmd_held: false, proof_accent: AccentPreset::Sapphire, proof_icon: "".to_owned(), proof_blood: false, proof_appearance: AppearanceMode::System, proof_timers: "".to_owned(), proof_monitor: "".to_owned(), proof_camera_scan: "".to_owned(), proof_weather_units: WeatherUnits::Imperial, proof_weather: "".to_owned(), proof_confetti_ms: None, proof_confetti_seed: CONFETTI_DEMO_SEED, proof_reduced_motion: false, onboarding: false, onboarding_step: 0u64, show_help: false, startup_url: "".to_owned(), show_version: false, problem: None}; {
cli_open_onboarding(&mut (opts), 0u64);
assert!((((opts).start_hidden) == (false)), "Blood assertion");
assert!((((opts).resident) == (false)), "Blood assertion");
assert!(matches!((opts).cli_hotkey, SummonHotkey::Auto), "Blood assertion");
assert!((((((opts).custom_roots).len() as u64)) == (0u64)), "Blood assertion");
assert!((((opts).glass_preset) == (0u64)), "Blood assertion");
assert!((((opts).headless) == (false)), "Blood assertion");
assert!((((opts).headless_daemon) == (false)), "Blood assertion");
assert!(((&*((opts).socket_path)) == (&*(""))), "Blood assertion");
assert!((((opts).allow_private) == (false)), "Blood assertion");
assert!((((opts).start_knobs) == (false)), "Blood assertion");
assert!((((opts).dev) == (false)), "Blood assertion");
assert!((((opts).pin_dev) == (false)), "Blood assertion");
assert!(((&*((opts).dev_session_path)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).shader_dir)) == (&*(""))), "Blood assertion");
assert!((((opts).synthetic_catalog) == (false)), "Blood assertion");
assert!((((opts).has_explicit_mode) == (true)), "Blood assertion");
assert!((((opts).demo) == (false)), "Blood assertion");
assert!((((opts).bench) == (false)), "Blood assertion");
assert!((((opts).bench_summon) == (false)), "Blood assertion");
assert!((((opts).bench_json) == (false)), "Blood assertion");
assert!((((opts).bench_screens) == (false)), "Blood assertion");
assert!((((opts).bench_screens_json) == (false)), "Blood assertion");
assert!((((opts).has_explain) == (false)), "Blood assertion");
assert!(((&*((opts).explain_query)) == (&*(""))), "Blood assertion");
assert!((((opts).has_motion_trace) == (false)), "Blood assertion");
assert!(((&*((opts).motion_trace_target)) == (&*("all"))), "Blood assertion");
assert!(matches!((opts).initial_mode, ViewMode::Onboarding), "Blood assertion");
assert!(matches!((opts).initial_dict_tab, DictTab::Definitions), "Blood assertion");
assert!(((&*((opts).proof_card)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_tab)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_page)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_widgets)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_fallbacks)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_strip) == (false)), "Blood assertion");
assert!((((opts).proof_cmd_held) == (false)), "Blood assertion");
assert!(matches!((opts).proof_accent, AccentPreset::Sapphire), "Blood assertion");
assert!(((&*((opts).proof_icon)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_blood) == (false)), "Blood assertion");
assert!(matches!((opts).proof_appearance, AppearanceMode::System), "Blood assertion");
assert!(((&*((opts).proof_timers)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_monitor)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_camera_scan)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_weather_units, WeatherUnits::Imperial), "Blood assertion");
assert!(((&*((opts).proof_weather)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_confetti_ms, None), "Blood assertion");
assert!((((opts).proof_confetti_seed) == (6005341523435996756u64)), "Blood assertion");
assert!((((opts).proof_reduced_motion) == (false)), "Blood assertion");
assert!((((opts).onboarding) == (true)), "Blood assertion");
assert!((((opts).onboarding_step) == (0u64)), "Blood assertion");
assert!((((opts).show_help) == (false)), "Blood assertion");
assert!(((&*((opts).startup_url)) == (&*(""))), "Blood assertion");
assert!((((opts).show_version) == (false)), "Blood assertion");
assert!(matches!((opts).problem, None), "Blood assertion")
} }
}

#[test]
#[doc = "switchblade.origin CLI onboarding all fields page 1"]
fn b2r_test_18() {
{ let mut opts: CliOptions = CliOptions {start_hidden: false, resident: false, cli_hotkey: SummonHotkey::Auto, custom_roots: Vec::new(), glass_preset: 0u64, headless: false, headless_daemon: false, socket_path: "".to_owned(), allow_private: false, start_knobs: false, dev: false, pin_dev: false, dev_session_path: "".to_owned(), shader_dir: "".to_owned(), synthetic_catalog: false, has_explicit_mode: false, demo: false, bench: false, bench_summon: false, bench_json: false, bench_screens: false, bench_screens_json: false, has_explain: false, explain_query: "".to_owned(), has_motion_trace: false, motion_trace_target: "all".to_owned(), initial_mode: ViewMode::Root, initial_dict_tab: DictTab::Definitions, proof_card: "".to_owned(), proof_settings_tab: "".to_owned(), proof_settings_page: "".to_owned(), proof_widgets: "".to_owned(), proof_fallbacks: "".to_owned(), proof_strip: false, proof_cmd_held: false, proof_accent: AccentPreset::Sapphire, proof_icon: "".to_owned(), proof_blood: false, proof_appearance: AppearanceMode::System, proof_timers: "".to_owned(), proof_monitor: "".to_owned(), proof_camera_scan: "".to_owned(), proof_weather_units: WeatherUnits::Imperial, proof_weather: "".to_owned(), proof_confetti_ms: None, proof_confetti_seed: CONFETTI_DEMO_SEED, proof_reduced_motion: false, onboarding: false, onboarding_step: 0u64, show_help: false, startup_url: "".to_owned(), show_version: false, problem: None}; {
cli_open_onboarding(&mut (opts), 1u64);
assert!((((opts).start_hidden) == (false)), "Blood assertion");
assert!((((opts).resident) == (false)), "Blood assertion");
assert!(matches!((opts).cli_hotkey, SummonHotkey::Auto), "Blood assertion");
assert!((((((opts).custom_roots).len() as u64)) == (0u64)), "Blood assertion");
assert!((((opts).glass_preset) == (0u64)), "Blood assertion");
assert!((((opts).headless) == (false)), "Blood assertion");
assert!((((opts).headless_daemon) == (false)), "Blood assertion");
assert!(((&*((opts).socket_path)) == (&*(""))), "Blood assertion");
assert!((((opts).allow_private) == (false)), "Blood assertion");
assert!((((opts).start_knobs) == (false)), "Blood assertion");
assert!((((opts).dev) == (false)), "Blood assertion");
assert!((((opts).pin_dev) == (false)), "Blood assertion");
assert!(((&*((opts).dev_session_path)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).shader_dir)) == (&*(""))), "Blood assertion");
assert!((((opts).synthetic_catalog) == (false)), "Blood assertion");
assert!((((opts).has_explicit_mode) == (true)), "Blood assertion");
assert!((((opts).demo) == (false)), "Blood assertion");
assert!((((opts).bench) == (false)), "Blood assertion");
assert!((((opts).bench_summon) == (false)), "Blood assertion");
assert!((((opts).bench_json) == (false)), "Blood assertion");
assert!((((opts).bench_screens) == (false)), "Blood assertion");
assert!((((opts).bench_screens_json) == (false)), "Blood assertion");
assert!((((opts).has_explain) == (false)), "Blood assertion");
assert!(((&*((opts).explain_query)) == (&*(""))), "Blood assertion");
assert!((((opts).has_motion_trace) == (false)), "Blood assertion");
assert!(((&*((opts).motion_trace_target)) == (&*("all"))), "Blood assertion");
assert!(matches!((opts).initial_mode, ViewMode::Onboarding), "Blood assertion");
assert!(matches!((opts).initial_dict_tab, DictTab::Definitions), "Blood assertion");
assert!(((&*((opts).proof_card)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_tab)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_page)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_widgets)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_fallbacks)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_strip) == (false)), "Blood assertion");
assert!((((opts).proof_cmd_held) == (false)), "Blood assertion");
assert!(matches!((opts).proof_accent, AccentPreset::Sapphire), "Blood assertion");
assert!(((&*((opts).proof_icon)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_blood) == (false)), "Blood assertion");
assert!(matches!((opts).proof_appearance, AppearanceMode::System), "Blood assertion");
assert!(((&*((opts).proof_timers)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_monitor)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_camera_scan)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_weather_units, WeatherUnits::Imperial), "Blood assertion");
assert!(((&*((opts).proof_weather)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_confetti_ms, None), "Blood assertion");
assert!((((opts).proof_confetti_seed) == (6005341523435996756u64)), "Blood assertion");
assert!((((opts).proof_reduced_motion) == (false)), "Blood assertion");
assert!((((opts).onboarding) == (true)), "Blood assertion");
assert!((((opts).onboarding_step) == (0u64)), "Blood assertion");
assert!((((opts).show_help) == (false)), "Blood assertion");
assert!(((&*((opts).startup_url)) == (&*(""))), "Blood assertion");
assert!((((opts).show_version) == (false)), "Blood assertion");
assert!(matches!((opts).problem, None), "Blood assertion")
} }
}

#[test]
#[doc = "switchblade.origin CLI onboarding all fields page 18446744073709551615"]
fn b2r_test_20() {
{ let mut opts: CliOptions = CliOptions {start_hidden: false, resident: false, cli_hotkey: SummonHotkey::Auto, custom_roots: Vec::new(), glass_preset: 0u64, headless: false, headless_daemon: false, socket_path: "".to_owned(), allow_private: false, start_knobs: false, dev: false, pin_dev: false, dev_session_path: "".to_owned(), shader_dir: "".to_owned(), synthetic_catalog: false, has_explicit_mode: false, demo: false, bench: false, bench_summon: false, bench_json: false, bench_screens: false, bench_screens_json: false, has_explain: false, explain_query: "".to_owned(), has_motion_trace: false, motion_trace_target: "all".to_owned(), initial_mode: ViewMode::Root, initial_dict_tab: DictTab::Definitions, proof_card: "".to_owned(), proof_settings_tab: "".to_owned(), proof_settings_page: "".to_owned(), proof_widgets: "".to_owned(), proof_fallbacks: "".to_owned(), proof_strip: false, proof_cmd_held: false, proof_accent: AccentPreset::Sapphire, proof_icon: "".to_owned(), proof_blood: false, proof_appearance: AppearanceMode::System, proof_timers: "".to_owned(), proof_monitor: "".to_owned(), proof_camera_scan: "".to_owned(), proof_weather_units: WeatherUnits::Imperial, proof_weather: "".to_owned(), proof_confetti_ms: None, proof_confetti_seed: CONFETTI_DEMO_SEED, proof_reduced_motion: false, onboarding: false, onboarding_step: 0u64, show_help: false, startup_url: "".to_owned(), show_version: false, problem: None}; {
cli_open_onboarding(&mut (opts), 18446744073709551615u64);
assert!((((opts).start_hidden) == (false)), "Blood assertion");
assert!((((opts).resident) == (false)), "Blood assertion");
assert!(matches!((opts).cli_hotkey, SummonHotkey::Auto), "Blood assertion");
assert!((((((opts).custom_roots).len() as u64)) == (0u64)), "Blood assertion");
assert!((((opts).glass_preset) == (0u64)), "Blood assertion");
assert!((((opts).headless) == (false)), "Blood assertion");
assert!((((opts).headless_daemon) == (false)), "Blood assertion");
assert!(((&*((opts).socket_path)) == (&*(""))), "Blood assertion");
assert!((((opts).allow_private) == (false)), "Blood assertion");
assert!((((opts).start_knobs) == (false)), "Blood assertion");
assert!((((opts).dev) == (false)), "Blood assertion");
assert!((((opts).pin_dev) == (false)), "Blood assertion");
assert!(((&*((opts).dev_session_path)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).shader_dir)) == (&*(""))), "Blood assertion");
assert!((((opts).synthetic_catalog) == (false)), "Blood assertion");
assert!((((opts).has_explicit_mode) == (true)), "Blood assertion");
assert!((((opts).demo) == (false)), "Blood assertion");
assert!((((opts).bench) == (false)), "Blood assertion");
assert!((((opts).bench_summon) == (false)), "Blood assertion");
assert!((((opts).bench_json) == (false)), "Blood assertion");
assert!((((opts).bench_screens) == (false)), "Blood assertion");
assert!((((opts).bench_screens_json) == (false)), "Blood assertion");
assert!((((opts).has_explain) == (false)), "Blood assertion");
assert!(((&*((opts).explain_query)) == (&*(""))), "Blood assertion");
assert!((((opts).has_motion_trace) == (false)), "Blood assertion");
assert!(((&*((opts).motion_trace_target)) == (&*("all"))), "Blood assertion");
assert!(matches!((opts).initial_mode, ViewMode::Onboarding), "Blood assertion");
assert!(matches!((opts).initial_dict_tab, DictTab::Definitions), "Blood assertion");
assert!(((&*((opts).proof_card)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_tab)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_page)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_widgets)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_fallbacks)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_strip) == (false)), "Blood assertion");
assert!((((opts).proof_cmd_held) == (false)), "Blood assertion");
assert!(matches!((opts).proof_accent, AccentPreset::Sapphire), "Blood assertion");
assert!(((&*((opts).proof_icon)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_blood) == (false)), "Blood assertion");
assert!(matches!((opts).proof_appearance, AppearanceMode::System), "Blood assertion");
assert!(((&*((opts).proof_timers)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_monitor)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_camera_scan)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_weather_units, WeatherUnits::Imperial), "Blood assertion");
assert!(((&*((opts).proof_weather)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_confetti_ms, None), "Blood assertion");
assert!((((opts).proof_confetti_seed) == (6005341523435996756u64)), "Blood assertion");
assert!((((opts).proof_reduced_motion) == (false)), "Blood assertion");
assert!((((opts).onboarding) == (true)), "Blood assertion");
assert!((((opts).onboarding_step) == (18446744073709551614u64)), "Blood assertion");
assert!((((opts).show_help) == (false)), "Blood assertion");
assert!(((&*((opts).startup_url)) == (&*(""))), "Blood assertion");
assert!((((opts).show_version) == (false)), "Blood assertion");
assert!(matches!((opts).problem, None), "Blood assertion")
} }
}

#[test]
#[doc = "switchblade.origin CLI onboarding all fields page 2"]
fn b2r_test_19() {
{ let mut opts: CliOptions = CliOptions {start_hidden: false, resident: false, cli_hotkey: SummonHotkey::Auto, custom_roots: Vec::new(), glass_preset: 0u64, headless: false, headless_daemon: false, socket_path: "".to_owned(), allow_private: false, start_knobs: false, dev: false, pin_dev: false, dev_session_path: "".to_owned(), shader_dir: "".to_owned(), synthetic_catalog: false, has_explicit_mode: false, demo: false, bench: false, bench_summon: false, bench_json: false, bench_screens: false, bench_screens_json: false, has_explain: false, explain_query: "".to_owned(), has_motion_trace: false, motion_trace_target: "all".to_owned(), initial_mode: ViewMode::Root, initial_dict_tab: DictTab::Definitions, proof_card: "".to_owned(), proof_settings_tab: "".to_owned(), proof_settings_page: "".to_owned(), proof_widgets: "".to_owned(), proof_fallbacks: "".to_owned(), proof_strip: false, proof_cmd_held: false, proof_accent: AccentPreset::Sapphire, proof_icon: "".to_owned(), proof_blood: false, proof_appearance: AppearanceMode::System, proof_timers: "".to_owned(), proof_monitor: "".to_owned(), proof_camera_scan: "".to_owned(), proof_weather_units: WeatherUnits::Imperial, proof_weather: "".to_owned(), proof_confetti_ms: None, proof_confetti_seed: CONFETTI_DEMO_SEED, proof_reduced_motion: false, onboarding: false, onboarding_step: 0u64, show_help: false, startup_url: "".to_owned(), show_version: false, problem: None}; {
cli_open_onboarding(&mut (opts), 2u64);
assert!((((opts).start_hidden) == (false)), "Blood assertion");
assert!((((opts).resident) == (false)), "Blood assertion");
assert!(matches!((opts).cli_hotkey, SummonHotkey::Auto), "Blood assertion");
assert!((((((opts).custom_roots).len() as u64)) == (0u64)), "Blood assertion");
assert!((((opts).glass_preset) == (0u64)), "Blood assertion");
assert!((((opts).headless) == (false)), "Blood assertion");
assert!((((opts).headless_daemon) == (false)), "Blood assertion");
assert!(((&*((opts).socket_path)) == (&*(""))), "Blood assertion");
assert!((((opts).allow_private) == (false)), "Blood assertion");
assert!((((opts).start_knobs) == (false)), "Blood assertion");
assert!((((opts).dev) == (false)), "Blood assertion");
assert!((((opts).pin_dev) == (false)), "Blood assertion");
assert!(((&*((opts).dev_session_path)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).shader_dir)) == (&*(""))), "Blood assertion");
assert!((((opts).synthetic_catalog) == (false)), "Blood assertion");
assert!((((opts).has_explicit_mode) == (true)), "Blood assertion");
assert!((((opts).demo) == (false)), "Blood assertion");
assert!((((opts).bench) == (false)), "Blood assertion");
assert!((((opts).bench_summon) == (false)), "Blood assertion");
assert!((((opts).bench_json) == (false)), "Blood assertion");
assert!((((opts).bench_screens) == (false)), "Blood assertion");
assert!((((opts).bench_screens_json) == (false)), "Blood assertion");
assert!((((opts).has_explain) == (false)), "Blood assertion");
assert!(((&*((opts).explain_query)) == (&*(""))), "Blood assertion");
assert!((((opts).has_motion_trace) == (false)), "Blood assertion");
assert!(((&*((opts).motion_trace_target)) == (&*("all"))), "Blood assertion");
assert!(matches!((opts).initial_mode, ViewMode::Onboarding), "Blood assertion");
assert!(matches!((opts).initial_dict_tab, DictTab::Definitions), "Blood assertion");
assert!(((&*((opts).proof_card)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_tab)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_settings_page)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_widgets)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_fallbacks)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_strip) == (false)), "Blood assertion");
assert!((((opts).proof_cmd_held) == (false)), "Blood assertion");
assert!(matches!((opts).proof_accent, AccentPreset::Sapphire), "Blood assertion");
assert!(((&*((opts).proof_icon)) == (&*(""))), "Blood assertion");
assert!((((opts).proof_blood) == (false)), "Blood assertion");
assert!(matches!((opts).proof_appearance, AppearanceMode::System), "Blood assertion");
assert!(((&*((opts).proof_timers)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_monitor)) == (&*(""))), "Blood assertion");
assert!(((&*((opts).proof_camera_scan)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_weather_units, WeatherUnits::Imperial), "Blood assertion");
assert!(((&*((opts).proof_weather)) == (&*(""))), "Blood assertion");
assert!(matches!((opts).proof_confetti_ms, None), "Blood assertion");
assert!((((opts).proof_confetti_seed) == (6005341523435996756u64)), "Blood assertion");
assert!((((opts).proof_reduced_motion) == (false)), "Blood assertion");
assert!((((opts).onboarding) == (true)), "Blood assertion");
assert!((((opts).onboarding_step) == (1u64)), "Blood assertion");
assert!((((opts).show_help) == (false)), "Blood assertion");
assert!(((&*((opts).startup_url)) == (&*(""))), "Blood assertion");
assert!((((opts).show_version) == (false)), "Blood assertion");
assert!(matches!((opts).problem, None), "Blood assertion")
} }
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
pub enum ViewMode { Root, Clipboard, Emoji, Gif, Camera, Processes, Weather, Schedule, Chat, Widgets, Audio, Bluetooth, Snippets, Quicklinks, Dictionary, Timers, Tabs, Windows, MenuItems, CalcHistory, Storage, Settings, AppIcon, Contacts, SystemMonitor, Translate, Scratchpad, Onboarding, Speedtest, Uninstall, Plugin }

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

