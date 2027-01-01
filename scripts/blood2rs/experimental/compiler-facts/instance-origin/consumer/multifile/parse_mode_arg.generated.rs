// Blood-native blood2rs output; compiler-checked source, supported subset.
#![forbid(unsafe_code)]
#![allow(unused_mut, unused_parens, non_snake_case)]
pub(crate) fn parse_mode_arg(v: &str) -> ViewMode {
match ViewMode__parse(&(v)) { Some(b2r_value__) => b2r_value__, None => {ViewMode::Root} }
}

#[derive(PartialEq, Clone, Copy)]
pub enum ViewMode { Root, Clipboard, Emoji, Gif, Camera, Processes, Weather, Schedule, Chat, Widgets, Audio, Bluetooth, Snippets, Quicklinks, Dictionary, Timers, Tabs, Windows, MenuItems, CalcHistory, Storage, Settings, AppIcon, Contacts, SystemMonitor, Translate, Scratchpad, Onboarding, Speedtest, Uninstall, Plugin }

/// Parse a `ViewMode` name or alias shared across CLI `--mode`, `ctl mode`, MCP, and `dev-session.tsv`.
pub fn ViewMode__parse(raw: &str) -> Option<ViewMode> {
match &*(String::from(::heme_rt::made::text::lower(&*((raw).trim_matches(|c: char| matches!(c as u32, 32 | 9 | 10 | 12 | 13)).to_owned())))) {"root" | "main" | "home" => {Some(ViewMode::Root)}, "clipboard" | "clip" => {Some(ViewMode::Clipboard)}, "gif" | "gifs" => {Some(ViewMode::Gif)}, "speedtest" => {Some(ViewMode::Speedtest)}, "emoji" => {Some(ViewMode::Emoji)}, "camera" | "cam" | "mirror" => {Some(ViewMode::Camera)}, "processes" | "proc" | "procs" | "kill" => {Some(ViewMode::Processes)}, "weather" => {Some(ViewMode::Weather)}, "dictionary" | "dict" | "define" | "thesaurus" | "etymology" | "etym" => {Some(ViewMode::Dictionary)}, "timers" | "timer" | "countdown" => {Some(ViewMode::Timers)}, "tabs" | "tab" => {Some(ViewMode::Tabs)}, "windows" | "window" | "win" | "switcher" => {Some(ViewMode::Windows)}, "menu_items" | "menu-items" | "menuitems" | "menus" | "menu" => {Some(ViewMode::MenuItems)}, "calc-history" | "calc_history" | "calchistory" => {Some(ViewMode::CalcHistory)}, "schedule" | "calendar" | "cal" => {Some(ViewMode::Schedule)}, "contacts" | "contact" | "people" | "addressbook" => {Some(ViewMode::Contacts)}, "monitor" | "system-monitor" | "system_monitor" | "sysmon" => {Some(ViewMode::SystemMonitor)}, "translate" | "translator" | "translation" => {Some(ViewMode::Translate)}, "chat" | "opencode" | "ask" => {Some(ViewMode::Chat)}, "scratchpad" | "note" | "notes" | "quick-note" | "quick_note" => {Some(ViewMode::Scratchpad)}, "storage" | "disk" => {Some(ViewMode::Storage)}, "widgets" | "widget" => {Some(ViewMode::Widgets)}, "audio" | "sound" | "volume" => {Some(ViewMode::Audio)}, "bluetooth" | "bt" => {Some(ViewMode::Bluetooth)}, "snippets" | "snippet" | "snip" => {Some(ViewMode::Snippets)}, "quicklinks" | "quicklink" | "ql" => {Some(ViewMode::Quicklinks)}, "settings" | "prefs" | "preferences" => {Some(ViewMode::Settings)}, "studio3d" | "3d" | "app-icon" | "app_icon" | "icon" => {Some(ViewMode::AppIcon)}, "onboarding" | "welcome" | "tour" => {Some(ViewMode::Onboarding)}, "plugin" | "plugins" => {Some(ViewMode::Plugin)}, _ => {None}}
}

