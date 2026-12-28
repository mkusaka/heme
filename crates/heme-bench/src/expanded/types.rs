//! `apps/bbench/expanded/types.blood`.
use crate::*;

// Defined in apps/bbench/types.blood:327 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct Sample {
//         round: u64,
//         seq: u64,
//         wall_ns: u64,
//         peak_rss_bytes: u64,
//         user_ns: u64,
//         sys_ns: u64,
//         /// `None` on Windows and for ingested JSONL.
//         minor_faults: Option<u64>,
//         /// `None` on Windows and for ingested JSONL.
//         major_faults: Option<u64>,
//         /// `None` on Windows and for ingested JSONL.
//         voluntary_csw: Option<u64>,
//         /// `None` on Windows and for ingested JSONL.
//         involuntary_csw: Option<u64>,
//         exit_code: i32,
//         /// Zero-based command index of the immediately preceding timed invocation (`None` for `seq == 0`).
//         predecessor: Option<u64> = Option.None,
//         hw: Option<std.perf.HwSample> = Option.None,
//         /// Worst-case PMU `time_enabled` delta recorded on this sample (when `--hw` or JSONL provides it).
//         @std.Json(omit_empty: true) hw_time_enabled: Option<u64> = Option.None,
//         /// Worst-case PMU `time_running` delta recorded on this sample (when `--hw` or JSONL provides it).
//         @std.Json(omit_empty: true) hw_time_running: Option<u64> = Option.None,
//         /// PMU residency state for this sample (`"unavailable"`, `"resident"`, or `"scaled"`).
//         hw_mux_status: HwMuxStatus = HwMuxStatus.Unavailable,
//         /// Total page faults (minor + major on Unix, the job's total page-fault count on Windows).
//         @std.Json(omit_empty: true) page_faults: Option<u64> = Option.None,
//     }
impl rt::Json for Sample {
fn absent() -> Result<Sample, Bad> {
Ok(Sample { round: <u64 as rt::Json>::absent()?, seq: <u64 as rt::Json>::absent()?, wall_ns: <u64 as rt::Json>::absent()?, peak_rss_bytes: <u64 as rt::Json>::absent()?, user_ns: <u64 as rt::Json>::absent()?, sys_ns: <u64 as rt::Json>::absent()?, minor_faults: <Option<u64> as rt::Json>::absent()?, major_faults: <Option<u64> as rt::Json>::absent()?, voluntary_csw: <Option<u64> as rt::Json>::absent()?, involuntary_csw: <Option<u64> as rt::Json>::absent()?, exit_code: <i32 as rt::Json>::absent()?, predecessor: None, hw: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable, page_faults: None })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<Sample, Bad> {
<Sample as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<Sample, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
let mut v10: Option<u64> = None;
let mut v11: Option<u64> = None;
let mut v12: Option<u64> = None;
let mut v13: Option<u64> = None;
let mut v14: Option<u64> = None;
let mut v15: Option<u64> = None;
let mut v16: Option<u64> = None;
let mut v17: Option<u64> = None;
let mut v18: Option<u64> = None;
let mut v19: Option<u64> = None;
let mut v20: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "Sample")?;
let mut v21: bool = true;
let mut v22: u64 = 0;
loop {
let v23: u64 = match rt::json_derive_scan_next_field(v0, v1, v21, b"\x06\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\r\0\0\0\0\0\0\0\0\0\0\0b\0\x16\0\0\0\0\0\x0f\x01\0\0\0\0\0\0~\0\0\x007\0E\0\0\0 \x01\0\0\0\0S\0\x08\x001\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0s\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0@\x01\0\0\0\0&\0\0\0\0\0\0\0\x0b\x01\x01\0/\0\x05\0round\x03\x01seq\x07\x02wall_ns\x0e\x03peak_rss_bytes\x07\x04user_ns\x06\x05sys_ns\x0c\x06minor_faults\x0c\x07major_faults\r\x08voluntary_csw\x0f\tinvoluntary_csw\t\nexit_code\x0b\x0bpredecessor\x02\x0chw\x0f\rhw_time_enabled\x0f\x0ehw_time_running\r\x0fhw_mux_status\x0b\x10page_faults", &mut v22)? {
None => break,
Some(v23) => {
v21 = false;
match v23 {
Some(v24) => v24,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v23 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "round", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "seq", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "wall_ns", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "peak_rss_bytes", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "user_ns", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "sys_ns", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "minor_faults", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "major_faults", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "voluntary_csw", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "involuntary_csw", "a unique field", rt::json::Token::Str));
},
10 => if matches!(v14, None) {
v14 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "exit_code", "a unique field", rt::json::Token::Str));
},
11 => if matches!(v15, None) {
v15 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "predecessor", "a unique field", rt::json::Token::Str));
},
12 => if matches!(v16, None) {
v16 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "hw", "a unique field", rt::json::Token::Str));
},
13 => if matches!(v17, None) {
v17 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "hw_time_enabled", "a unique field", rt::json::Token::Str));
},
14 => if matches!(v18, None) {
v18 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "hw_time_running", "a unique field", rt::json::Token::Str));
},
15 => if matches!(v19, None) {
v19 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "hw_mux_status", "a unique field", rt::json::Token::Str));
},
16 => if matches!(v20, None) {
v20 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "page_faults", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v21: u64 = *v1;
let v22: u64 = match v4 {
Some(v22) => {
*v1 = v22;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v23| rt::json_derive_bad_in_field(v23, "round"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "round", "u64", rt::json::Token::Missing)),
};
let v23: u64 = match v5 {
Some(v23) => {
*v1 = v23;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "seq"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "seq", "u64", rt::json::Token::Missing)),
};
let v24: u64 = match v6 {
Some(v24) => {
*v1 = v24;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v25| rt::json_derive_bad_in_field(v25, "wall_ns"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "wall_ns", "u64", rt::json::Token::Missing)),
};
let v25: u64 = match v7 {
Some(v25) => {
*v1 = v25;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "peak_rss_bytes"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "peak_rss_bytes", "u64", rt::json::Token::Missing)),
};
let v26: u64 = match v8 {
Some(v26) => {
*v1 = v26;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v27| rt::json_derive_bad_in_field(v27, "user_ns"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "user_ns", "u64", rt::json::Token::Missing)),
};
let v27: u64 = match v9 {
Some(v27) => {
*v1 = v27;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v28| rt::json_derive_bad_in_field(v28, "sys_ns"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "sys_ns", "u64", rt::json::Token::Missing)),
};
let v28: Option<u64> = match v10 {
Some(v28) => {
*v1 = v28;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v29| rt::json_derive_bad_in_field(v29, "minor_faults"))?
},
_ => None,
};
let v29: Option<u64> = match v11 {
Some(v29) => {
*v1 = v29;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "major_faults"))?
},
_ => None,
};
let v30: Option<u64> = match v12 {
Some(v30) => {
*v1 = v30;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v31| rt::json_derive_bad_in_field(v31, "voluntary_csw"))?
},
_ => None,
};
let v31: Option<u64> = match v13 {
Some(v31) => {
*v1 = v31;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v32| rt::json_derive_bad_in_field(v32, "involuntary_csw"))?
},
_ => None,
};
let v32: i32 = match v14 {
Some(v32) => {
*v1 = v32;
<i32 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v33| rt::json_derive_bad_in_field(v33, "exit_code"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "exit_code", "i32", rt::json::Token::Missing)),
};
*v1 = v21;
let mut v33: Sample = Sample { round: v22, seq: v23, wall_ns: v24, peak_rss_bytes: v25, user_ns: v26, sys_ns: v27, minor_faults: v28, major_faults: v29, voluntary_csw: v30, involuntary_csw: v31, exit_code: v32, predecessor: None, hw: None, hw_time_enabled: None, hw_time_running: None, hw_mux_status: HwMuxStatus::Unavailable, page_faults: None };
match v15 {
Some(v34) => {
*v1 = v34;
v33.predecessor = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "predecessor"))?;
},
_ => {},
}
match v16 {
Some(v34) => {
*v1 = v34;
v33.hw = <Option<HwSample> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "hw"))?;
},
_ => {},
}
match v17 {
Some(v34) => {
*v1 = v34;
v33.hw_time_enabled = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "hw_time_enabled"))?;
},
_ => {},
}
match v18 {
Some(v34) => {
*v1 = v34;
v33.hw_time_running = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "hw_time_running"))?;
},
_ => {},
}
match v19 {
Some(v34) => {
*v1 = v34;
v33.hw_mux_status = <HwMuxStatus as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "hw_mux_status"))?;
},
_ => {},
}
match v20 {
Some(v34) => {
*v1 = v34;
v33.page_faults = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "page_faults"))?;
},
_ => {},
}
*v1 = v21;
Ok(v33)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{");
rt::json::put(v1, v2, "\"round\":");
rt::Json::to_json(&self.round, v1, v2);
rt::json::put(v1, v2, ",\"seq\":");
rt::Json::to_json(&self.seq, v1, v2);
rt::json::put(v1, v2, ",\"wall_ns\":");
rt::Json::to_json(&self.wall_ns, v1, v2);
rt::json::put(v1, v2, ",\"peak_rss_bytes\":");
rt::Json::to_json(&self.peak_rss_bytes, v1, v2);
rt::json::put(v1, v2, ",\"user_ns\":");
rt::Json::to_json(&self.user_ns, v1, v2);
rt::json::put(v1, v2, ",\"sys_ns\":");
rt::Json::to_json(&self.sys_ns, v1, v2);
rt::json::put(v1, v2, ",\"minor_faults\":");
rt::Json::to_json(&self.minor_faults, v1, v2);
rt::json::put(v1, v2, ",\"major_faults\":");
rt::Json::to_json(&self.major_faults, v1, v2);
rt::json::put(v1, v2, ",\"voluntary_csw\":");
rt::Json::to_json(&self.voluntary_csw, v1, v2);
rt::json::put(v1, v2, ",\"involuntary_csw\":");
rt::Json::to_json(&self.involuntary_csw, v1, v2);
rt::json::put(v1, v2, ",\"exit_code\":");
rt::Json::to_json(&self.exit_code, v1, v2);
rt::json::put(v1, v2, ",\"predecessor\":");
rt::Json::to_json(&self.predecessor, v1, v2);
rt::json::put(v1, v2, ",\"hw\":");
rt::Json::to_json(&self.hw, v1, v2);
if !matches!(self.hw_time_enabled, None) {
rt::json::put(v1, v2, ",\"hw_time_enabled\":");
rt::Json::to_json(&self.hw_time_enabled, v1, v2);
}
if !matches!(self.hw_time_running, None) {
rt::json::put(v1, v2, ",\"hw_time_running\":");
rt::Json::to_json(&self.hw_time_running, v1, v2);
}
rt::json::put(v1, v2, ",\"hw_mux_status\":");
rt::Json::to_json(&self.hw_mux_status, v1, v2);
if !matches!(self.page_faults, None) {
rt::json::put(v1, v2, ",\"page_faults\":");
rt::Json::to_json(&self.page_faults, v1, v2);
}
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:359 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct HwStats {
//         instructions_median: Option<u64> = Option.None,
//         cycles_median: Option<u64> = Option.None,
//         branch_misses_median: Option<u64> = Option.None,
//         /// `instructions_median / cycles_median` when both are available and `cycles_median > 0`.
//         ipc: Option<f64> = Option.None,
//         /// `baseline.instructions_median / candidate.instructions_median` (`> 1.0` means fewer instructions, matching `speedup.ratio`; `None` for baseline/disqualified).
//         instructions_ratio: Option<f64> = Option.None,
//     }
impl rt::Json for HwStats {
fn absent() -> Result<HwStats, Bad> {
Ok(HwStats { instructions_median: None, cycles_median: None, branch_misses_median: None, ipc: None, instructions_ratio: None })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<HwStats, Bad> {
<HwStats as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<HwStats, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "HwStats")?;
let mut v9: bool = true;
let mut v10: u64 = 0;
loop {
let v11: u64 = match rt::json_derive_scan_next_field(v0, v1, v9, b"\0\x13\0instructions_median\r\x01cycles_median\x14\x02branch_misses_median\x03\x03ipc\x12\x04instructions_ratio", &mut v10)? {
None => break,
Some(v11) => {
v9 = false;
match v11 {
Some(v12) => v12,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v11 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v10, "instructions_median", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v10, "cycles_median", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v10, "branch_misses_median", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v10, "ipc", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v10, "instructions_ratio", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v9: u64 = *v1;
*v1 = v9;
let mut v10: HwStats = HwStats { instructions_median: None, cycles_median: None, branch_misses_median: None, ipc: None, instructions_ratio: None };
match v4 {
Some(v11) => {
*v1 = v11;
v10.instructions_median = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v12| rt::json_derive_bad_in_field(v12, "instructions_median"))?;
},
_ => {},
}
match v5 {
Some(v11) => {
*v1 = v11;
v10.cycles_median = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v12| rt::json_derive_bad_in_field(v12, "cycles_median"))?;
},
_ => {},
}
match v6 {
Some(v11) => {
*v1 = v11;
v10.branch_misses_median = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v12| rt::json_derive_bad_in_field(v12, "branch_misses_median"))?;
},
_ => {},
}
match v7 {
Some(v11) => {
*v1 = v11;
v10.ipc = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v12| rt::json_derive_bad_in_field(v12, "ipc"))?;
},
_ => {},
}
match v8 {
Some(v11) => {
*v1 = v11;
v10.instructions_ratio = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v12| rt::json_derive_bad_in_field(v12, "instructions_ratio"))?;
},
_ => {},
}
*v1 = v9;
Ok(v10)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"instructions_median\":");
rt::Json::to_json(&self.instructions_median, v1, v2);
rt::json::put(v1, v2, ",\"cycles_median\":");
rt::Json::to_json(&self.cycles_median, v1, v2);
rt::json::put(v1, v2, ",\"branch_misses_median\":");
rt::Json::to_json(&self.branch_misses_median, v1, v2);
rt::json::put(v1, v2, ",\"ipc\":");
rt::Json::to_json(&self.ipc, v1, v2);
rt::json::put(v1, v2, ",\"instructions_ratio\":");
rt::Json::to_json(&self.instructions_ratio, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:371 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct ParityRecord {
//         checked: bool,
//         status: str,
//         matches_baseline: bool,
//         exit_code: i32,
//         stdout_bytes: u64,
//         stdout_blake3: str,
//         sorted: bool,
//         reason: str,
//         /// Hash algorithm name (`"blake3"` or `"sha256"`) when a digest was recorded.
//         @std.Json(omit_empty: true) parity_hash: Option<str> = Option.None,
//         /// Full lowercase hexadecimal digest for the configured parity hash algorithm.
//         @std.Json(omit_empty: true) digest: Option<str> = Option.None,
//     }
impl rt::Json for ParityRecord {
fn absent() -> Result<ParityRecord, Bad> {
Ok(ParityRecord { checked: <bool as rt::Json>::absent()?, status: <Str as rt::Json>::absent()?, matches_baseline: <bool as rt::Json>::absent()?, exit_code: <i32 as rt::Json>::absent()?, stdout_bytes: <u64 as rt::Json>::absent()?, stdout_blake3: <Str as rt::Json>::absent()?, sorted: <bool as rt::Json>::absent()?, reason: <Str as rt::Json>::absent()?, parity_hash: None, digest: None })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<ParityRecord, Bad> {
<ParityRecord as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<ParityRecord, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
let mut v10: Option<u64> = None;
let mut v11: Option<u64> = None;
let mut v12: Option<u64> = None;
let mut v13: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "ParityRecord")?;
let mut v14: bool = true;
let mut v15: u64 = 0;
loop {
let v16: u64 = match rt::json_derive_scan_next_field(v0, v1, v14, b"\x05i\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0$\0=\0T\0\0\0\0\0L\0\0\0\x12\0\0\0\0\0\0\0\\\0\0\0\0\0/\0\0\0\x01\0\n\0\x07\0checked\x06\x01status\x10\x02matches_baseline\t\x03exit_code\x0c\x04stdout_bytes\r\x05stdout_blake3\x06\x06sorted\x06\x07reason\x0b\x08parity_hash\x06\tdigest", &mut v15)? {
None => break,
Some(v16) => {
v14 = false;
match v16 {
Some(v17) => v17,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v16 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "checked", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "status", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "matches_baseline", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "exit_code", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "stdout_bytes", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "stdout_blake3", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "sorted", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "reason", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "parity_hash", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v15, "digest", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v14: u64 = *v1;
let v15: bool = match v4 {
Some(v15) => {
*v1 = v15;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v16| rt::json_derive_bad_in_field(v16, "checked"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "checked", "bool", rt::json::Token::Missing)),
};
let v16: Str = match v5 {
Some(v16) => {
*v1 = v16;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v17| rt::json_derive_bad_in_field(v17, "status"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "status", "str", rt::json::Token::Missing)),
};
let v17: bool = match v6 {
Some(v17) => {
*v1 = v17;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v18| rt::json_derive_bad_in_field(v18, "matches_baseline"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "matches_baseline", "bool", rt::json::Token::Missing)),
};
let v18: i32 = match v7 {
Some(v18) => {
*v1 = v18;
<i32 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v19| rt::json_derive_bad_in_field(v19, "exit_code"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "exit_code", "i32", rt::json::Token::Missing)),
};
let v19: u64 = match v8 {
Some(v19) => {
*v1 = v19;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v20| rt::json_derive_bad_in_field(v20, "stdout_bytes"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "stdout_bytes", "u64", rt::json::Token::Missing)),
};
let v20: Str = match v9 {
Some(v20) => {
*v1 = v20;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v21| rt::json_derive_bad_in_field(v21, "stdout_blake3"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "stdout_blake3", "str", rt::json::Token::Missing)),
};
let v21: bool = match v10 {
Some(v21) => {
*v1 = v21;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v22| rt::json_derive_bad_in_field(v22, "sorted"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "sorted", "bool", rt::json::Token::Missing)),
};
let v22: Str = match v11 {
Some(v22) => {
*v1 = v22;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v23| rt::json_derive_bad_in_field(v23, "reason"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "reason", "str", rt::json::Token::Missing)),
};
*v1 = v14;
let mut v23: ParityRecord = ParityRecord { checked: v15, status: v16, matches_baseline: v17, exit_code: v18, stdout_bytes: v19, stdout_blake3: v20, sorted: v21, reason: v22, parity_hash: None, digest: None };
match v12 {
Some(v24) => {
*v1 = v24;
v23.parity_hash = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v25| rt::json_derive_bad_in_field(v25, "parity_hash"))?;
},
_ => {},
}
match v13 {
Some(v24) => {
*v1 = v24;
v23.digest = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v25| rt::json_derive_bad_in_field(v25, "digest"))?;
},
_ => {},
}
*v1 = v14;
Ok(v23)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{");
rt::json::put(v1, v2, "\"checked\":");
rt::Json::to_json(&self.checked, v1, v2);
rt::json::put(v1, v2, ",\"status\":");
rt::Json::to_json(&self.status, v1, v2);
rt::json::put(v1, v2, ",\"matches_baseline\":");
rt::Json::to_json(&self.matches_baseline, v1, v2);
rt::json::put(v1, v2, ",\"exit_code\":");
rt::Json::to_json(&self.exit_code, v1, v2);
rt::json::put(v1, v2, ",\"stdout_bytes\":");
rt::Json::to_json(&self.stdout_bytes, v1, v2);
rt::json::put(v1, v2, ",\"stdout_blake3\":");
rt::Json::to_json(&self.stdout_blake3, v1, v2);
rt::json::put(v1, v2, ",\"sorted\":");
rt::Json::to_json(&self.sorted, v1, v2);
rt::json::put(v1, v2, ",\"reason\":");
rt::Json::to_json(&self.reason, v1, v2);
if !matches!(self.parity_hash, None) {
rt::json::put(v1, v2, ",\"parity_hash\":");
rt::Json::to_json(&self.parity_hash, v1, v2);
}
if !matches!(self.digest, None) {
rt::json::put(v1, v2, ",\"digest\":");
rt::Json::to_json(&self.digest, v1, v2);
}
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:388 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct BinaryMeta {
//         path: str,
//         format: str,
//         arch: str,
//         file_bytes: u64,
//         stripped_bytes: u64,
//         text_bytes: u64,
//         /// Bytes of debug sections/segments (ELF .debug_*/.zdebug_*, Mach-O __DWARF, PE .debug*/.zdebug*/.pdb), excluding symbol tables, capped at file_bytes.
//         pub debug_bytes: u64 = 0,
//         is_stripped: bool,
//         linkage: str,
//         needed_libs: Vec<str>,
//         /// Disassembler basename used for `--check-isa` (e.g. `"llvm-objdump"` or `"objdump"`).
//         @std.Json(omit_empty: true) isa_tool: Option<str> = Option.None,
//         /// Disassembled x86-64 instructions referencing `%zmm*` registers.
//         @std.Json(omit_empty: true) zmm_insns: Option<u64> = Option.None,
//         /// Disassembled x86-64 instructions referencing `%ymm*` registers.
//         @std.Json(omit_empty: true) ymm_insns: Option<u64> = Option.None,
//         /// Total disassembled instruction lines scanned.
//         @std.Json(omit_empty: true) disasm_lines: Option<u64> = Option.None,
//         /// Explanatory note when ISA scanning was skipped (e.g. `"not x86-64"`).
//         @std.Json(omit_empty: true) isa_note: Option<str> = Option.None,
//         /// Number of unique resolved `DT_NEEDED` shared libraries scanned during ISA inspection.
//         @std.Json(omit_empty: true) dep_isa_scanned: Option<u64> = Option.None,
//         /// Per-library `%zmm` or unverified findings from scanning resolved `DT_NEEDED` shared libraries.
//         dep_isa_findings: Vec<str> = [],
//     }
impl rt::Json for BinaryMeta {
fn absent() -> Result<BinaryMeta, Bad> {
Ok(BinaryMeta { path: <Str as rt::Json>::absent()?, format: <Str as rt::Json>::absent()?, arch: <Str as rt::Json>::absent()?, file_bytes: <u64 as rt::Json>::absent()?, stripped_bytes: <u64 as rt::Json>::absent()?, text_bytes: <u64 as rt::Json>::absent()?, debug_bytes: 0, is_stripped: <bool as rt::Json>::absent()?, linkage: <Str as rt::Json>::absent()?, needed_libs: <Vec<Str> as rt::Json>::absent()?, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<BinaryMeta, Bad> {
<BinaryMeta as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<BinaryMeta, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
let mut v10: Option<u64> = None;
let mut v11: Option<u64> = None;
let mut v12: Option<u64> = None;
let mut v13: Option<u64> = None;
let mut v14: Option<u64> = None;
let mut v15: Option<u64> = None;
let mut v16: Option<u64> = None;
let mut v17: Option<u64> = None;
let mut v18: Option<u64> = None;
let mut v19: Option<u64> = None;
let mut v20: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "BinaryMeta")?;
let mut v21: bool = true;
let mut v22: u64 = 0;
loop {
let v23: u64 = match rt::json_derive_scan_next_field(v0, v1, v21, b"\x06\0\0\0\0\0\0\0\0%\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0!\0\0\0\x02\x01\0\0\x1b\x01W\0w\0\0\0\0\x001\0J\0\0\0\0\0\0\0\0\0\r\x01m\0\0\0\0\0\x15\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0`\0=\0\x0f\0\x01\0\0\x006\x01\0\0\0\0\0\0\x07\0\0\0\0\0\0\0\0\0\0\0\x04\0path\x06\x01format\x04\x02arch\n\x03file_bytes\x0e\x04stripped_bytes\n\x05text_bytes\x0b\x06debug_bytes\x0b\x07is_stripped\x07\x08linkage\x0b\tneeded_libs\x08\nisa_tool\t\x0bzmm_insns\t\x0cymm_insns\x0c\rdisasm_lines\x08\x0eisa_note\x0f\x0fdep_isa_scanned\x10\x10dep_isa_findings", &mut v22)? {
None => break,
Some(v23) => {
v21 = false;
match v23 {
Some(v24) => v24,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v23 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "path", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "format", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "arch", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "file_bytes", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "stripped_bytes", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "text_bytes", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "debug_bytes", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "is_stripped", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "linkage", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "needed_libs", "a unique field", rt::json::Token::Str));
},
10 => if matches!(v14, None) {
v14 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "isa_tool", "a unique field", rt::json::Token::Str));
},
11 => if matches!(v15, None) {
v15 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "zmm_insns", "a unique field", rt::json::Token::Str));
},
12 => if matches!(v16, None) {
v16 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "ymm_insns", "a unique field", rt::json::Token::Str));
},
13 => if matches!(v17, None) {
v17 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "disasm_lines", "a unique field", rt::json::Token::Str));
},
14 => if matches!(v18, None) {
v18 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "isa_note", "a unique field", rt::json::Token::Str));
},
15 => if matches!(v19, None) {
v19 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "dep_isa_scanned", "a unique field", rt::json::Token::Str));
},
16 => if matches!(v20, None) {
v20 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v22, "dep_isa_findings", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v21: u64 = *v1;
let v22: Str = match v4 {
Some(v22) => {
*v1 = v22;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v23| rt::json_derive_bad_in_field(v23, "path"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "path", "str", rt::json::Token::Missing)),
};
let v23: Str = match v5 {
Some(v23) => {
*v1 = v23;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "format"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "format", "str", rt::json::Token::Missing)),
};
let v24: Str = match v6 {
Some(v24) => {
*v1 = v24;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v25| rt::json_derive_bad_in_field(v25, "arch"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "arch", "str", rt::json::Token::Missing)),
};
let v25: u64 = match v7 {
Some(v25) => {
*v1 = v25;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "file_bytes"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "file_bytes", "u64", rt::json::Token::Missing)),
};
let v26: u64 = match v8 {
Some(v26) => {
*v1 = v26;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v27| rt::json_derive_bad_in_field(v27, "stripped_bytes"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "stripped_bytes", "u64", rt::json::Token::Missing)),
};
let v27: u64 = match v9 {
Some(v27) => {
*v1 = v27;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v28| rt::json_derive_bad_in_field(v28, "text_bytes"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "text_bytes", "u64", rt::json::Token::Missing)),
};
let v28: u64 = match v10 {
Some(v28) => {
*v1 = v28;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v29| rt::json_derive_bad_in_field(v29, "debug_bytes"))?
},
_ => 0,
};
let v29: bool = match v11 {
Some(v29) => {
*v1 = v29;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "is_stripped"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "is_stripped", "bool", rt::json::Token::Missing)),
};
let v30: Str = match v12 {
Some(v30) => {
*v1 = v30;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v31| rt::json_derive_bad_in_field(v31, "linkage"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "linkage", "str", rt::json::Token::Missing)),
};
let v31: Vec<Str> = match v13 {
Some(v31) => {
*v1 = v31;
<Vec<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v32| rt::json_derive_bad_in_field(v32, "needed_libs"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "needed_libs", "Vec", rt::json::Token::Missing)),
};
*v1 = v21;
let mut v32: BinaryMeta = BinaryMeta { path: v22, format: v23, arch: v24, file_bytes: v25, stripped_bytes: v26, text_bytes: v27, debug_bytes: v28, is_stripped: v29, linkage: v30, needed_libs: v31, isa_tool: None, zmm_insns: None, ymm_insns: None, disasm_lines: None, isa_note: None, dep_isa_scanned: None, dep_isa_findings: Vec::new() };
match v14 {
Some(v33) => {
*v1 = v33;
v32.isa_tool = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "isa_tool"))?;
},
_ => {},
}
match v15 {
Some(v33) => {
*v1 = v33;
v32.zmm_insns = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "zmm_insns"))?;
},
_ => {},
}
match v16 {
Some(v33) => {
*v1 = v33;
v32.ymm_insns = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "ymm_insns"))?;
},
_ => {},
}
match v17 {
Some(v33) => {
*v1 = v33;
v32.disasm_lines = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "disasm_lines"))?;
},
_ => {},
}
match v18 {
Some(v33) => {
*v1 = v33;
v32.isa_note = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "isa_note"))?;
},
_ => {},
}
match v19 {
Some(v33) => {
*v1 = v33;
v32.dep_isa_scanned = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "dep_isa_scanned"))?;
},
_ => {},
}
match v20 {
Some(v33) => {
*v1 = v33;
v32.dep_isa_findings = <Vec<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "dep_isa_findings"))?;
},
_ => {},
}
*v1 = v21;
Ok(v32)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{");
rt::json::put(v1, v2, "\"path\":");
rt::Json::to_json(&self.path, v1, v2);
rt::json::put(v1, v2, ",\"format\":");
rt::Json::to_json(&self.format, v1, v2);
rt::json::put(v1, v2, ",\"arch\":");
rt::Json::to_json(&self.arch, v1, v2);
rt::json::put(v1, v2, ",\"file_bytes\":");
rt::Json::to_json(&self.file_bytes, v1, v2);
rt::json::put(v1, v2, ",\"stripped_bytes\":");
rt::Json::to_json(&self.stripped_bytes, v1, v2);
rt::json::put(v1, v2, ",\"text_bytes\":");
rt::Json::to_json(&self.text_bytes, v1, v2);
rt::json::put(v1, v2, ",\"debug_bytes\":");
rt::Json::to_json(&self.debug_bytes, v1, v2);
rt::json::put(v1, v2, ",\"is_stripped\":");
rt::Json::to_json(&self.is_stripped, v1, v2);
rt::json::put(v1, v2, ",\"linkage\":");
rt::Json::to_json(&self.linkage, v1, v2);
rt::json::put(v1, v2, ",\"needed_libs\":");
rt::Json::to_json(&self.needed_libs, v1, v2);
if !matches!(self.isa_tool, None) {
rt::json::put(v1, v2, ",\"isa_tool\":");
rt::Json::to_json(&self.isa_tool, v1, v2);
}
if !matches!(self.zmm_insns, None) {
rt::json::put(v1, v2, ",\"zmm_insns\":");
rt::Json::to_json(&self.zmm_insns, v1, v2);
}
if !matches!(self.ymm_insns, None) {
rt::json::put(v1, v2, ",\"ymm_insns\":");
rt::Json::to_json(&self.ymm_insns, v1, v2);
}
if !matches!(self.disasm_lines, None) {
rt::json::put(v1, v2, ",\"disasm_lines\":");
rt::Json::to_json(&self.disasm_lines, v1, v2);
}
if !matches!(self.isa_note, None) {
rt::json::put(v1, v2, ",\"isa_note\":");
rt::Json::to_json(&self.isa_note, v1, v2);
}
if !matches!(self.dep_isa_scanned, None) {
rt::json::put(v1, v2, ",\"dep_isa_scanned\":");
rt::Json::to_json(&self.dep_isa_scanned, v1, v2);
}
rt::json::put(v1, v2, ",\"dep_isa_findings\":");
rt::Json::to_json(&self.dep_isa_findings, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:420 as
//     @derive(std.Eq, std.Show, std.Json, Copy)
//     pub struct TimeStats {
//         runs: u64,
//         median_s: f64,
//         /// Median absolute deviation (1.4826-free, so it is the raw MAD in seconds).
//         mad_s: f64,
//         ci95_low_s: f64,
//         ci95_high_s: f64,
//         mean_s: f64,
//         stddev_s: f64,
//         min_s: f64,
//         max_s: f64,
//         /// Interquartile range, `p75 - p25`.
//         iqr_s: f64,
//         p25_s: f64,
//         p75_s: f64,
//         /// Linear-interpolated 95th percentile (R type 7).
//         p95_s: f64,
//         /// Coefficient of variation, `stddev / mean * 100`.
//         cv_pct: f64,
//         outliers_low: u64,
//         outliers_high: u64,
//     }
impl rt::Json for TimeStats {
fn absent() -> Result<TimeStats, Bad> {
Ok(TimeStats { runs: <u64 as rt::Json>::absent()?, median_s: <f64 as rt::Json>::absent()?, mad_s: <f64 as rt::Json>::absent()?, ci95_low_s: <f64 as rt::Json>::absent()?, ci95_high_s: <f64 as rt::Json>::absent()?, mean_s: <f64 as rt::Json>::absent()?, stddev_s: <f64 as rt::Json>::absent()?, min_s: <f64 as rt::Json>::absent()?, max_s: <f64 as rt::Json>::absent()?, iqr_s: <f64 as rt::Json>::absent()?, p25_s: <f64 as rt::Json>::absent()?, p75_s: <f64 as rt::Json>::absent()?, p95_s: <f64 as rt::Json>::absent()?, cv_pct: <f64 as rt::Json>::absent()?, outliers_low: <u64 as rt::Json>::absent()?, outliers_high: <u64 as rt::Json>::absent()? })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<TimeStats, Bad> {
<TimeStats as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<TimeStats, Bad> {
let v3: u64 = *v1;
{
let v4: u64 = v0.len() as u64;
let v5: u64 = {
if *v1 < v4 && v0[*v1 as usize] > 32 {
*v1
} else {
rt::json::skip_ws(v0, *v1)
}
};
if v5 < v4 && v0[v5 as usize] == 123 && v2 < 128 {
*v1 = v5 + 1;
} else {
rt::json_derive_open_object(v0, v1, v2, "TimeStats")?;
}
}
let v4: u64 = v2 + 1;
let mut v5: u64 = 0;
let mut v6: f64 = 0.0f64;
let mut v7: f64 = 0.0f64;
let mut v8: f64 = 0.0f64;
let mut v9: f64 = 0.0f64;
let mut v10: f64 = 0.0f64;
let mut v11: f64 = 0.0f64;
let mut v12: f64 = 0.0f64;
let mut v13: f64 = 0.0f64;
let mut v14: f64 = 0.0f64;
let mut v15: f64 = 0.0f64;
let mut v16: f64 = 0.0f64;
let mut v17: f64 = 0.0f64;
let mut v18: f64 = 0.0f64;
let mut v19: u64 = 0;
let mut v20: u64 = 0;
let mut v21: u64 = 0;
let mut v22: u64 = 16;
{
let mut v23: Option<Bad> = None;
if let Err(v24) = 'try_5: {
let mut v24: bool = false;
{
{
let v25: u64 = rt::json::skip_ws(v0, *v1);
if v25 <= v0.len() as u64 && v0.len() as u64 - v25 >= 7 && load_u32_le(v0, v25) == 1853190690 && load_u32_le(v0, v25 + 3) == 975336302 {
{
*v1 = v25 + 7;
v22 = 0;
v5 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 1;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v26: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v26 <= v0.len() as u64 && v0.len() as u64 - v26 >= 11 && load_u64_le(v0, v26) ^ 6876540786325155106 | load_u64_le(v0, v26 + 3) ^ 4189037457118947684 == 0 {
{
*v1 = v26 + 11;
v22 = 1;
v6 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 2;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v27: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v27 <= v0.len() as u64 && v0.len() as u64 - v27 >= 8 && load_u64_le(v0, v27) == 4189037456951176482 {
{
*v1 = v27 + 8;
v22 = 2;
v7 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 4;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v28: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v28 <= v0.len() as u64 && v0.len() as u64 - v28 >= 13 && load_u64_le(v0, v28) ^ 8028896917895865122 | load_u64_le(v0, v28 + 5) ^ 4189037457270860895 == 0 {
{
*v1 = v28 + 13;
v22 = 3;
v8 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 8;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v29: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v29 <= v0.len() as u64 && v0.len() as u64 - v29 >= 14 && load_u64_le(v0, v29) ^ 7595425453761454882 | load_u64_le(v0, v29 + 6) ^ 4189037457018677608 == 0 {
{
*v1 = v29 + 14;
v22 = 4;
v9 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 16;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v30: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v30 <= v0.len() as u64 && v0.len() as u64 - v30 >= 9 && load_u64_le(v0, v30) ^ 2482432747296353570 | load_u64_le(v0, v30 + 1) ^ 4189037457118946669 == 0 {
{
*v1 = v30 + 9;
v22 = 5;
v10 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 32;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v31: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v31 <= v0.len() as u64 && v0.len() as u64 - v31 >= 11 && load_u64_le(v0, v31) ^ 6878796962711499554 | load_u64_le(v0, v31 + 3) ^ 4189037457253426276 == 0 {
{
*v1 = v31 + 11;
v22 = 6;
v11 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 64;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v32: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v32 <= v0.len() as u64 && v0.len() as u64 - v32 >= 8 && load_u64_le(v0, v32) == 4189037457119472930 {
{
*v1 = v32 + 8;
v22 = 7;
v12 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 128;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v33: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v33 <= v0.len() as u64 && v0.len() as u64 - v33 >= 8 && load_u64_le(v0, v33) == 4189037457286720802 {
{
*v1 = v33 + 8;
v22 = 8;
v13 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 256;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v34: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v34 <= v0.len() as u64 && v0.len() as u64 - v34 >= 8 && load_u64_le(v0, v34) == 4189037457187105058 {
{
*v1 = v34 + 8;
v22 = 9;
v14 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 512;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v35: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v35 <= v0.len() as u64 && v0.len() as u64 - v35 >= 8 && load_u64_le(v0, v35) == 4189037456159567906 {
{
*v1 = v35 + 8;
v22 = 10;
v15 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 1024;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v36: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v36 <= v0.len() as u64 && v0.len() as u64 - v36 >= 8 && load_u64_le(v0, v36) == 4189037456159895586 {
{
*v1 = v36 + 8;
v22 = 11;
v16 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 2048;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v37: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v37 <= v0.len() as u64 && v0.len() as u64 - v37 >= 8 && load_u64_le(v0, v37) == 4189037456160026658 {
{
*v1 = v37 + 8;
v22 = 12;
v17 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 4096;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v38: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v38 <= v0.len() as u64 && v0.len() as u64 - v38 >= 9 && load_u64_le(v0, v38) ^ 2482718628877067042 | load_u64_le(v0, v38 + 1) ^ 4189038573843871331 == 0 {
{
*v1 = v38 + 9;
v22 = 13;
v18 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 8192;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v39: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v39 <= v0.len() as u64 && v0.len() as u64 - v39 >= 15 && load_u64_le(v0, v39) ^ 8243110607502798626 | load_u64_le(v0, v39 + 7) ^ 4189041923851252594 == 0 {
{
*v1 = v39 + 15;
v22 = 14;
v19 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 16384;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v40: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v40 <= v0.len() as u64 && v0.len() as u64 - v40 >= 16 && load_u64_le(v0, v40) ^ 8243110607502798626 | load_u64_le(v0, v40 + 8) ^ 4189025396767350643 == 0 {
{
*v1 = v40 + 16;
v22 = 15;
v20 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
v21 = v21 | 32768;
}
let v41: u64 = rt::json::skip_ws(v0, *v1);
if v41 < v0.len() as u64 && v0[v41 as usize] == 125 {
*v1 = v41 + 1;
v24 = true;
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
v22 = 16;
}
if !v24 {
{
let mut v25: bool = v21 == 0;
let mut v26: u64 = 0;
loop {
let v27: u64 = match match rt::json_derive_next_field(v0, v1, v25, b"\x05\0\0$\0C\0\x07\0X\0\x01\0_\0f\0\0\0\0\0m\0\x18\0Q\0\0\0\0\0\0\0\x11\x001\0J\0\0\09\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0u\0\0\0\0\0\x03\x01\x04\0runs\x08\x01median_s\x05\x02mad_s\n\x03ci95_low_s\x0b\x04ci95_high_s\x06\x05mean_s\x08\x06stddev_s\x05\x07min_s\x05\x08max_s\x05\tiqr_s\x05\np25_s\x05\x0bp75_s\x05\x0cp95_s\x06\rcv_pct\x0c\x0eoutliers_low\r\x0foutliers_high", &mut v26) { Ok(v) => v, Err(e) => break 'try_5 Err(e) } {
None => break,
Some(v27) => {
v25 = false;
match v27 {
Some(v28) => v28,
None => {
match rt::json::skip_value_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_5 Err(e) };
continue;
},
}
},
};
let v28: u64 = 1u64 << v27;
if v21 & v28 != 0 {
v22 = v27;
break 'try_5 Err(rt::json_derive_bad_duplicate(v26));
}
v22 = v27;
match v27 {
0 | 14 | 15 => {
let v29: u64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
match v27 {
0 => { v5 = v29; },
14 => { v19 = v29; },
15 => { v20 = v29; },
_ => {},
}
},
1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 => {
let v29: f64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }
};
match v27 {
1 => { v6 = v29; },
2 => { v7 = v29; },
3 => { v8 = v29; },
4 => { v9 = v29; },
5 => { v10 = v29; },
6 => { v11 = v29; },
7 => { v12 = v29; },
8 => { v13 = v29; },
9 => { v14 = v29; },
10 => { v15 = v29; },
11 => { v16 = v29; },
12 => { v17 = v29; },
13 => { v18 = v29; },
_ => {},
}
},
_ => {},
}
v21 = v21 | v28;
v22 = 16;
}
}
if v21 & 65535 != 65535 {
v22 = (65535 ^ v21 & 65535).trailing_zeros() as u64;
break 'try_5 Err(rt::json_derive_bad_missing(v3, b"\0\x03\0u64\x03\x01f64\x03\x02f64\x03\x03f64\x03\x04f64\x03\x05f64\x03\x06f64\x03\x07f64\x03\x08f64\x03\tf64\x03\nf64\x03\x0bf64\x03\x0cf64\x03\rf64\x03\x0eu64\x03\x0fu64", v22));
}
}
Ok(())
} { v23 = Some(v24.clone()); }
match v23 {
Some(v24) => return Err(rt::json_derive_bad_in_slot(v24, b"\x05\0\0$\0C\0\x07\0X\0\x01\0_\0f\0\0\0\0\0m\0\x18\0Q\0\0\0\0\0\0\0\x11\x001\0J\0\0\09\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0u\0\0\0\0\0\x03\x01\x04\0runs\x08\x01median_s\x05\x02mad_s\n\x03ci95_low_s\x0b\x04ci95_high_s\x06\x05mean_s\x08\x06stddev_s\x05\x07min_s\x05\x08max_s\x05\tiqr_s\x05\np25_s\x05\x0bp75_s\x05\x0cp95_s\x06\rcv_pct\x0c\x0eoutliers_low\r\x0foutliers_high", v22)),
None => {},
}
}
Ok(TimeStats { runs: v5, median_s: v6, mad_s: v7, ci95_low_s: v8, ci95_high_s: v9, mean_s: v10, stddev_s: v11, min_s: v12, max_s: v13, iqr_s: v14, p25_s: v15, p75_s: v16, p95_s: v17, cv_pct: v18, outliers_low: v19, outliers_high: v20 })
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"runs\":");
rt::Json::to_json(&self.runs, v1, v2);
rt::json::put(v1, v2, ",\"median_s\":");
rt::Json::to_json(&self.median_s, v1, v2);
rt::json::put(v1, v2, ",\"mad_s\":");
rt::Json::to_json(&self.mad_s, v1, v2);
rt::json::put(v1, v2, ",\"ci95_low_s\":");
rt::Json::to_json(&self.ci95_low_s, v1, v2);
rt::json::put(v1, v2, ",\"ci95_high_s\":");
rt::Json::to_json(&self.ci95_high_s, v1, v2);
rt::json::put(v1, v2, ",\"mean_s\":");
rt::Json::to_json(&self.mean_s, v1, v2);
rt::json::put(v1, v2, ",\"stddev_s\":");
rt::Json::to_json(&self.stddev_s, v1, v2);
rt::json::put(v1, v2, ",\"min_s\":");
rt::Json::to_json(&self.min_s, v1, v2);
rt::json::put(v1, v2, ",\"max_s\":");
rt::Json::to_json(&self.max_s, v1, v2);
rt::json::put(v1, v2, ",\"iqr_s\":");
rt::Json::to_json(&self.iqr_s, v1, v2);
rt::json::put(v1, v2, ",\"p25_s\":");
rt::Json::to_json(&self.p25_s, v1, v2);
rt::json::put(v1, v2, ",\"p75_s\":");
rt::Json::to_json(&self.p75_s, v1, v2);
rt::json::put(v1, v2, ",\"p95_s\":");
rt::Json::to_json(&self.p95_s, v1, v2);
rt::json::put(v1, v2, ",\"cv_pct\":");
rt::Json::to_json(&self.cv_pct, v1, v2);
rt::json::put(v1, v2, ",\"outliers_low\":");
rt::Json::to_json(&self.outliers_low, v1, v2);
rt::json::put(v1, v2, ",\"outliers_high\":");
rt::Json::to_json(&self.outliers_high, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:447 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct ResourceStats {
//         peak_rss_median_bytes: u64,
//         peak_rss_kib: f64,
//         peak_rss_mib: f64,
//         peak_rss_min_bytes: u64,
//         peak_rss_max_bytes: u64,
//         /// Largest peak RSS seen in any run, in KiB (rusage's own unit on Linux).
//         max_rss_kb: f64,
//         user_median_ms: f64,
//         sys_median_ms: f64,
//         /// Counter medians are `None` unless every sample measured that counter (see [[Sample]]).
//         minor_faults_median: Option<u64>,
//         major_faults_median: Option<u64>,
//         voluntary_csw_median: Option<u64>,
//         involuntary_csw_median: Option<u64>,
//         /// Median total (minor + major on Unix, job/process total on Windows); omitted if any sample lacks it.
//         @std.Json(omit_empty: true) page_faults_median: Option<u64> = Option.None,
//         /// On Linux, when `wait4(2)` `ru_maxrss` stayed at or below `bbench`'s own peak RSS and
//         /// `ptrace` probing was unavailable, records that inherited upper-bound floor in bytes.
//         peak_rss_floor_bytes: Option<u64> = Option.None,
//         /// Number of independent RSS observations backing `peak_rss_*` (`1` when a single `ptrace` `VmHWM` probe was replicated).
//         rss_probe_samples: u64 = 0u64,
//         /// Measurement method backing `peak_rss_*` (`"wait4"`, `"ptrace_vmhwm"`, `"mixed"`, `"floored"`, `"job_object"`, `"ingested"`, or `"none"`).
//         rss_method: str = "none",
//     }
impl rt::Json for ResourceStats {
fn absent() -> Result<ResourceStats, Bad> {
Ok(ResourceStats { peak_rss_median_bytes: <u64 as rt::Json>::absent()?, peak_rss_kib: <f64 as rt::Json>::absent()?, peak_rss_mib: <f64 as rt::Json>::absent()?, peak_rss_min_bytes: <u64 as rt::Json>::absent()?, peak_rss_max_bytes: <u64 as rt::Json>::absent()?, max_rss_kb: <f64 as rt::Json>::absent()?, user_median_ms: <f64 as rt::Json>::absent()?, sys_median_ms: <f64 as rt::Json>::absent()?, minor_faults_median: <Option<u64> as rt::Json>::absent()?, major_faults_median: <Option<u64> as rt::Json>::absent()?, voluntary_csw_median: <Option<u64> as rt::Json>::absent()?, involuntary_csw_median: <Option<u64> as rt::Json>::absent()?, rss_probe_samples: 0, rss_method: Str::lit("none"), page_faults_median: None, peak_rss_floor_bytes: None })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<ResourceStats, Bad> {
<ResourceStats as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<ResourceStats, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
let mut v10: Option<u64> = None;
let mut v11: Option<u64> = None;
let mut v12: Option<u64> = None;
let mut v13: Option<u64> = None;
let mut v14: Option<u64> = None;
let mut v15: Option<u64> = None;
let mut v16: Option<u64> = None;
let mut v17: Option<u64> = None;
let mut v18: Option<u64> = None;
let mut v19: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "ResourceStats")?;
let mut v20: bool = true;
let mut v21: u64 = 0;
loop {
let v22: u64 = match rt::json_derive_scan_next_field(v0, v1, v20, b"\x05\x18\0&\0G\x01_\x01x\0\x1c\x02\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x07\x01\x1c\x011\x01\0\0\x01\0\0\0\0\0\\\0\0\0\0\x004\0H\0h\0s\x01\t\x02\0\0\0\0\x15\0peak_rss_median_bytes\x0c\x01peak_rss_kib\x0c\x02peak_rss_mib\x12\x03peak_rss_min_bytes\x12\x04peak_rss_max_bytes\n\x05max_rss_kb\x0e\x06user_median_ms\r\x07sys_median_ms\x13\x08minor_faults_median\x13\tmajor_faults_median\x14\nvoluntary_csw_median\x16\x0binvoluntary_csw_median\x12\x0cpage_faults_median\x14\rpeak_rss_floor_bytes\x11\x0erss_probe_samples\n\x0frss_method", &mut v21)? {
None => break,
Some(v22) => {
v20 = false;
match v22 {
Some(v23) => v23,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v22 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "peak_rss_median_bytes", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "peak_rss_kib", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "peak_rss_mib", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "peak_rss_min_bytes", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "peak_rss_max_bytes", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "max_rss_kb", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "user_median_ms", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "sys_median_ms", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "minor_faults_median", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "major_faults_median", "a unique field", rt::json::Token::Str));
},
10 => if matches!(v14, None) {
v14 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "voluntary_csw_median", "a unique field", rt::json::Token::Str));
},
11 => if matches!(v15, None) {
v15 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "involuntary_csw_median", "a unique field", rt::json::Token::Str));
},
12 => if matches!(v16, None) {
v16 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "page_faults_median", "a unique field", rt::json::Token::Str));
},
13 => if matches!(v17, None) {
v17 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "peak_rss_floor_bytes", "a unique field", rt::json::Token::Str));
},
14 => if matches!(v18, None) {
v18 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "rss_probe_samples", "a unique field", rt::json::Token::Str));
},
15 => if matches!(v19, None) {
v19 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "rss_method", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v20: u64 = *v1;
let v21: u64 = match v4 {
Some(v21) => {
*v1 = v21;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v22| rt::json_derive_bad_in_field(v22, "peak_rss_median_bytes"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "peak_rss_median_bytes", "u64", rt::json::Token::Missing)),
};
let v22: f64 = match v5 {
Some(v22) => {
*v1 = v22;
<f64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v23| rt::json_derive_bad_in_field(v23, "peak_rss_kib"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "peak_rss_kib", "f64", rt::json::Token::Missing)),
};
let v23: f64 = match v6 {
Some(v23) => {
*v1 = v23;
<f64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "peak_rss_mib"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "peak_rss_mib", "f64", rt::json::Token::Missing)),
};
let v24: u64 = match v7 {
Some(v24) => {
*v1 = v24;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v25| rt::json_derive_bad_in_field(v25, "peak_rss_min_bytes"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "peak_rss_min_bytes", "u64", rt::json::Token::Missing)),
};
let v25: u64 = match v8 {
Some(v25) => {
*v1 = v25;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "peak_rss_max_bytes"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "peak_rss_max_bytes", "u64", rt::json::Token::Missing)),
};
let v26: f64 = match v9 {
Some(v26) => {
*v1 = v26;
<f64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v27| rt::json_derive_bad_in_field(v27, "max_rss_kb"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "max_rss_kb", "f64", rt::json::Token::Missing)),
};
let v27: f64 = match v10 {
Some(v27) => {
*v1 = v27;
<f64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v28| rt::json_derive_bad_in_field(v28, "user_median_ms"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "user_median_ms", "f64", rt::json::Token::Missing)),
};
let v28: f64 = match v11 {
Some(v28) => {
*v1 = v28;
<f64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v29| rt::json_derive_bad_in_field(v29, "sys_median_ms"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "sys_median_ms", "f64", rt::json::Token::Missing)),
};
let v29: Option<u64> = match v12 {
Some(v29) => {
*v1 = v29;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "minor_faults_median"))?
},
_ => None,
};
let v30: Option<u64> = match v13 {
Some(v30) => {
*v1 = v30;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v31| rt::json_derive_bad_in_field(v31, "major_faults_median"))?
},
_ => None,
};
let v31: Option<u64> = match v14 {
Some(v31) => {
*v1 = v31;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v32| rt::json_derive_bad_in_field(v32, "voluntary_csw_median"))?
},
_ => None,
};
let v32: Option<u64> = match v15 {
Some(v32) => {
*v1 = v32;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v33| rt::json_derive_bad_in_field(v33, "involuntary_csw_median"))?
},
_ => None,
};
let v33: u64 = match v18 {
Some(v33) => {
*v1 = v33;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "rss_probe_samples"))?
},
_ => 0,
};
let v34: Str = match v19 {
Some(v34) => {
*v1 = v34;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "rss_method"))?
},
_ => Str::lit("none"),
};
*v1 = v20;
let mut v35: ResourceStats = ResourceStats { peak_rss_median_bytes: v21, peak_rss_kib: v22, peak_rss_mib: v23, peak_rss_min_bytes: v24, peak_rss_max_bytes: v25, max_rss_kb: v26, user_median_ms: v27, sys_median_ms: v28, minor_faults_median: v29, major_faults_median: v30, voluntary_csw_median: v31, involuntary_csw_median: v32, rss_probe_samples: v33, rss_method: v34, page_faults_median: None, peak_rss_floor_bytes: None };
match v16 {
Some(v36) => {
*v1 = v36;
v35.page_faults_median = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v37| rt::json_derive_bad_in_field(v37, "page_faults_median"))?;
},
_ => {},
}
match v17 {
Some(v36) => {
*v1 = v36;
v35.peak_rss_floor_bytes = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v37| rt::json_derive_bad_in_field(v37, "peak_rss_floor_bytes"))?;
},
_ => {},
}
*v1 = v20;
Ok(v35)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{");
rt::json::put(v1, v2, "\"peak_rss_median_bytes\":");
rt::Json::to_json(&self.peak_rss_median_bytes, v1, v2);
rt::json::put(v1, v2, ",\"peak_rss_kib\":");
rt::Json::to_json(&self.peak_rss_kib, v1, v2);
rt::json::put(v1, v2, ",\"peak_rss_mib\":");
rt::Json::to_json(&self.peak_rss_mib, v1, v2);
rt::json::put(v1, v2, ",\"peak_rss_min_bytes\":");
rt::Json::to_json(&self.peak_rss_min_bytes, v1, v2);
rt::json::put(v1, v2, ",\"peak_rss_max_bytes\":");
rt::Json::to_json(&self.peak_rss_max_bytes, v1, v2);
rt::json::put(v1, v2, ",\"max_rss_kb\":");
rt::Json::to_json(&self.max_rss_kb, v1, v2);
rt::json::put(v1, v2, ",\"user_median_ms\":");
rt::Json::to_json(&self.user_median_ms, v1, v2);
rt::json::put(v1, v2, ",\"sys_median_ms\":");
rt::Json::to_json(&self.sys_median_ms, v1, v2);
rt::json::put(v1, v2, ",\"minor_faults_median\":");
rt::Json::to_json(&self.minor_faults_median, v1, v2);
rt::json::put(v1, v2, ",\"major_faults_median\":");
rt::Json::to_json(&self.major_faults_median, v1, v2);
rt::json::put(v1, v2, ",\"voluntary_csw_median\":");
rt::Json::to_json(&self.voluntary_csw_median, v1, v2);
rt::json::put(v1, v2, ",\"involuntary_csw_median\":");
rt::Json::to_json(&self.involuntary_csw_median, v1, v2);
if !matches!(self.page_faults_median, None) {
rt::json::put(v1, v2, ",\"page_faults_median\":");
rt::Json::to_json(&self.page_faults_median, v1, v2);
}
rt::json::put(v1, v2, ",\"peak_rss_floor_bytes\":");
rt::Json::to_json(&self.peak_rss_floor_bytes, v1, v2);
rt::json::put(v1, v2, ",\"rss_probe_samples\":");
rt::Json::to_json(&self.rss_probe_samples, v1, v2);
rt::json::put(v1, v2, ",\"rss_method\":");
rt::Json::to_json(&self.rss_method, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:475 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct CommandReport {
//         index: u64,
//         name: str,
//         command: str,
//         is_baseline: bool,
//         disqualified: bool,
//         parity: ParityRecord,
//         binary: Option<BinaryMeta>,
//         stats: TimeStats,
//         resources: ResourceStats,
//         /// Median user-space hardware PMU counters when `--hw` is enabled and available on the host.
//         hw: Option<HwStats> = Option.None,
//         /// The shared `std.perf.stats` verdict against the baseline, `None` for the baseline row itself
//         /// and for candidates disqualified by the parity gate.
//         speedup: Option<std.perf.stats.PerfVerdict>,
//         /// Two-sided Welch's t-test of this candidate's wall times against the baseline's, `None` for
//         /// the baseline row and for disqualified candidates.
//         welch: Option<WelchTest>,
//         warnings: Vec<str>,
//         samples: Vec<Sample>,
//         /// Raw input bytes processed per run when `--bytes` (or JSONL `bytes`) is provided.
//         @std.Json(omit_empty: true) bytes: Option<u64> = Option.None,
//         /// Binary throughput (`bytes / 1_048_576 / median_s`) when `bytes` and `median_s > 0`.
//         @std.Json(omit_empty: true) mib_per_sec: Option<f64> = Option.None,
//         /// SI throughput (`bytes / 1_000_000 / median_s`) when `bytes` and `median_s > 0`.
//         @std.Json(omit_empty: true) mb_per_sec: Option<f64> = Option.None,
//         /// Encoded output size in bytes when `--coded-bytes` (or JSONL `coded_bytes`) is provided.
//         @std.Json(omit_empty: true) coded_bytes: Option<u64> = Option.None,
//         /// Compression ratio (`coded_bytes / bytes`) when both `coded_bytes` and `bytes` are set.
//         @std.Json(omit_empty: true) ratio: Option<f64> = Option.None,
//         /// Coded-size percent delta vs baseline (`None` for baseline or when unavailable).
//         @std.Json(omit_empty: true) size_delta_pct: Option<f64> = Option.None,
//         /// The same samples in seconds, matching the JSON report's unit.
//         samples_s: Vec<f64>,
//     }
impl rt::Json for CommandReport {
fn absent() -> Result<CommandReport, Bad> {
Ok(CommandReport { index: <u64 as rt::Json>::absent()?, name: <Str as rt::Json>::absent()?, command: <Str as rt::Json>::absent()?, is_baseline: <bool as rt::Json>::absent()?, disqualified: <bool as rt::Json>::absent()?, parity: <ParityRecord as rt::Json>::absent()?, binary: <Option<BinaryMeta> as rt::Json>::absent()?, stats: <TimeStats as rt::Json>::absent()?, resources: <ResourceStats as rt::Json>::absent()?, speedup: <Option<PerfVerdict> as rt::Json>::absent()?, welch: <Option<WelchTest> as rt::Json>::absent()?, warnings: <Vec<Str> as rt::Json>::absent()?, samples: <Vec<Sample> as rt::Json>::absent()?, samples_s: <Vec<f64> as rt::Json>::absent()?, hw: None, bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<CommandReport, Bad> {
<CommandReport as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<CommandReport, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
let mut v10: Option<u64> = None;
let mut v11: Option<u64> = None;
let mut v12: Option<u64> = None;
let mut v13: Option<u64> = None;
let mut v14: Option<u64> = None;
let mut v15: Option<u64> = None;
let mut v16: Option<u64> = None;
let mut v17: Option<u64> = None;
let mut v18: Option<u64> = None;
let mut v19: Option<u64> = None;
let mut v20: Option<u64> = None;
let mut v21: Option<u64> = None;
let mut v22: Option<u64> = None;
let mut v23: Option<u64> = None;
let mut v24: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "CommandReport")?;
let mut v25: bool = true;
let mut v26: u64 = 0;
loop {
let v27: u64 = match rt::json_derive_scan_next_field(v0, v1, v25, b"\x06(\x01\0\0$\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0a\0:\0B\0/\x01\x08\0\x01\0{\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0?\x01\0\0X\0\x02\x01h\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0I\0\0\0\0\0\0\0\0\0\0\0\x1b\x01\x0e\0\0\0\0\0\0\0\0\0r\x002\0\0\0\0\0\0\0\0\0\x0f\x01\0\0\0\0T\0\0\0\x17\0\x05\0index\x04\x01name\x07\x02command\x0b\x03is_baseline\x0c\x04disqualified\x06\x05parity\x06\x06binary\x05\x07stats\t\x08resources\x02\thw\x07\nspeedup\x05\x0bwelch\x08\x0cwarnings\x07\rsamples\x05\x0ebytes\x0b\x0fmib_per_sec\n\x10mb_per_sec\x0b\x11coded_bytes\x05\x12ratio\x0e\x13size_delta_pct\t\x14samples_s", &mut v26)? {
None => break,
Some(v27) => {
v25 = false;
match v27 {
Some(v28) => v28,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v27 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "index", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "name", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "command", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "is_baseline", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "disqualified", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "parity", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "binary", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "stats", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "resources", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "hw", "a unique field", rt::json::Token::Str));
},
10 => if matches!(v14, None) {
v14 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "speedup", "a unique field", rt::json::Token::Str));
},
11 => if matches!(v15, None) {
v15 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "welch", "a unique field", rt::json::Token::Str));
},
12 => if matches!(v16, None) {
v16 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "warnings", "a unique field", rt::json::Token::Str));
},
13 => if matches!(v17, None) {
v17 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "samples", "a unique field", rt::json::Token::Str));
},
14 => if matches!(v18, None) {
v18 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "bytes", "a unique field", rt::json::Token::Str));
},
15 => if matches!(v19, None) {
v19 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "mib_per_sec", "a unique field", rt::json::Token::Str));
},
16 => if matches!(v20, None) {
v20 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "mb_per_sec", "a unique field", rt::json::Token::Str));
},
17 => if matches!(v21, None) {
v21 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "coded_bytes", "a unique field", rt::json::Token::Str));
},
18 => if matches!(v22, None) {
v22 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "ratio", "a unique field", rt::json::Token::Str));
},
19 => if matches!(v23, None) {
v23 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "size_delta_pct", "a unique field", rt::json::Token::Str));
},
20 => if matches!(v24, None) {
v24 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v26, "samples_s", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v25: u64 = *v1;
let v26: u64 = match v4 {
Some(v26) => {
*v1 = v26;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v27| rt::json_derive_bad_in_field(v27, "index"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "index", "u64", rt::json::Token::Missing)),
};
let v27: Str = match v5 {
Some(v27) => {
*v1 = v27;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v28| rt::json_derive_bad_in_field(v28, "name"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "name", "str", rt::json::Token::Missing)),
};
let v28: Str = match v6 {
Some(v28) => {
*v1 = v28;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v29| rt::json_derive_bad_in_field(v29, "command"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "command", "str", rt::json::Token::Missing)),
};
let v29: bool = match v7 {
Some(v29) => {
*v1 = v29;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "is_baseline"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "is_baseline", "bool", rt::json::Token::Missing)),
};
let v30: bool = match v8 {
Some(v30) => {
*v1 = v30;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v31| rt::json_derive_bad_in_field(v31, "disqualified"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "disqualified", "bool", rt::json::Token::Missing)),
};
let v31: ParityRecord = match v9 {
Some(v31) => {
*v1 = v31;
<ParityRecord as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v32| rt::json_derive_bad_in_field(v32, "parity"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "parity", "ParityRecord", rt::json::Token::Missing)),
};
let v32: Option<BinaryMeta> = match v10 {
Some(v32) => {
*v1 = v32;
<Option<BinaryMeta> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v33| rt::json_derive_bad_in_field(v33, "binary"))?
},
_ => None,
};
let v33: TimeStats = match v11 {
Some(v33) => {
*v1 = v33;
<TimeStats as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "stats"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "stats", "TimeStats", rt::json::Token::Missing)),
};
let v34: ResourceStats = match v12 {
Some(v34) => {
*v1 = v34;
<ResourceStats as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "resources"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "resources", "ResourceStats", rt::json::Token::Missing)),
};
let v35: Option<PerfVerdict> = match v14 {
Some(v35) => {
*v1 = v35;
<Option<PerfVerdict> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v36| rt::json_derive_bad_in_field(v36, "speedup"))?
},
_ => None,
};
let v36: Option<WelchTest> = match v15 {
Some(v36) => {
*v1 = v36;
<Option<WelchTest> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v37| rt::json_derive_bad_in_field(v37, "welch"))?
},
_ => None,
};
let v37: Vec<Str> = match v16 {
Some(v37) => {
*v1 = v37;
<Vec<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v38| rt::json_derive_bad_in_field(v38, "warnings"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "warnings", "Vec", rt::json::Token::Missing)),
};
let v38: Vec<Sample> = match v17 {
Some(v38) => {
*v1 = v38;
<Vec<Sample> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v39| rt::json_derive_bad_in_field(v39, "samples"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "samples", "Vec", rt::json::Token::Missing)),
};
let v39: Vec<f64> = match v24 {
Some(v39) => {
*v1 = v39;
<Vec<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v40| rt::json_derive_bad_in_field(v40, "samples_s"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "samples_s", "Vec", rt::json::Token::Missing)),
};
*v1 = v25;
let mut v40: CommandReport = CommandReport { index: v26, name: v27, command: v28, is_baseline: v29, disqualified: v30, parity: v31, binary: v32, stats: v33, resources: v34, speedup: v35, welch: v36, warnings: v37, samples: v38, samples_s: v39, hw: None, bytes: None, mib_per_sec: None, mb_per_sec: None, coded_bytes: None, ratio: None, size_delta_pct: None };
match v13 {
Some(v41) => {
*v1 = v41;
v40.hw = <Option<HwStats> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v42| rt::json_derive_bad_in_field(v42, "hw"))?;
},
_ => {},
}
match v18 {
Some(v41) => {
*v1 = v41;
v40.bytes = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v42| rt::json_derive_bad_in_field(v42, "bytes"))?;
},
_ => {},
}
match v19 {
Some(v41) => {
*v1 = v41;
v40.mib_per_sec = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v42| rt::json_derive_bad_in_field(v42, "mib_per_sec"))?;
},
_ => {},
}
match v20 {
Some(v41) => {
*v1 = v41;
v40.mb_per_sec = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v42| rt::json_derive_bad_in_field(v42, "mb_per_sec"))?;
},
_ => {},
}
match v21 {
Some(v41) => {
*v1 = v41;
v40.coded_bytes = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v42| rt::json_derive_bad_in_field(v42, "coded_bytes"))?;
},
_ => {},
}
match v22 {
Some(v41) => {
*v1 = v41;
v40.ratio = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v42| rt::json_derive_bad_in_field(v42, "ratio"))?;
},
_ => {},
}
match v23 {
Some(v41) => {
*v1 = v41;
v40.size_delta_pct = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v42| rt::json_derive_bad_in_field(v42, "size_delta_pct"))?;
},
_ => {},
}
*v1 = v25;
Ok(v40)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{");
rt::json::put(v1, v2, "\"index\":");
rt::Json::to_json(&self.index, v1, v2);
rt::json::put(v1, v2, ",\"name\":");
rt::Json::to_json(&self.name, v1, v2);
rt::json::put(v1, v2, ",\"command\":");
rt::Json::to_json(&self.command, v1, v2);
rt::json::put(v1, v2, ",\"is_baseline\":");
rt::Json::to_json(&self.is_baseline, v1, v2);
rt::json::put(v1, v2, ",\"disqualified\":");
rt::Json::to_json(&self.disqualified, v1, v2);
rt::json::put(v1, v2, ",\"parity\":");
rt::Json::to_json(&self.parity, v1, v2);
rt::json::put(v1, v2, ",\"binary\":");
rt::Json::to_json(&self.binary, v1, v2);
rt::json::put(v1, v2, ",\"stats\":");
rt::Json::to_json(&self.stats, v1, v2);
rt::json::put(v1, v2, ",\"resources\":");
rt::Json::to_json(&self.resources, v1, v2);
rt::json::put(v1, v2, ",\"hw\":");
rt::Json::to_json(&self.hw, v1, v2);
rt::json::put(v1, v2, ",\"speedup\":");
rt::Json::to_json(&self.speedup, v1, v2);
rt::json::put(v1, v2, ",\"welch\":");
rt::Json::to_json(&self.welch, v1, v2);
rt::json::put(v1, v2, ",\"warnings\":");
rt::Json::to_json(&self.warnings, v1, v2);
rt::json::put(v1, v2, ",\"samples\":");
rt::Json::to_json(&self.samples, v1, v2);
if !matches!(self.bytes, None) {
rt::json::put(v1, v2, ",\"bytes\":");
rt::Json::to_json(&self.bytes, v1, v2);
}
if !matches!(self.mib_per_sec, None) {
rt::json::put(v1, v2, ",\"mib_per_sec\":");
rt::Json::to_json(&self.mib_per_sec, v1, v2);
}
if !matches!(self.mb_per_sec, None) {
rt::json::put(v1, v2, ",\"mb_per_sec\":");
rt::Json::to_json(&self.mb_per_sec, v1, v2);
}
if !matches!(self.coded_bytes, None) {
rt::json::put(v1, v2, ",\"coded_bytes\":");
rt::Json::to_json(&self.coded_bytes, v1, v2);
}
if !matches!(self.ratio, None) {
rt::json::put(v1, v2, ",\"ratio\":");
rt::Json::to_json(&self.ratio, v1, v2);
}
if !matches!(self.size_delta_pct, None) {
rt::json::put(v1, v2, ",\"size_delta_pct\":");
rt::Json::to_json(&self.size_delta_pct, v1, v2);
}
rt::json::put(v1, v2, ",\"samples_s\":");
rt::Json::to_json(&self.samples_s, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:513 as
//     @derive(std.Eq, std.Show, std.Json, Copy)
//     pub struct WelchTest {
//         /// `(mean_a - mean_b) / sqrt(var_a/n_a + var_b/n_b)`.
//         t_stat: f64,
//         /// Welch–Satterthwaite degrees of freedom.
//         df: f64,
//         /// Exact two-sided Student-t tail probability.
//         p_value: f64,
//         /// `p_value < 0.05`.
//         significant: bool,
//         n_a: u64,
//         n_b: u64,
//     }
impl rt::Json for WelchTest {
fn absent() -> Result<WelchTest, Bad> {
Ok(WelchTest { t_stat: <f64 as rt::Json>::absent()?, df: <f64 as rt::Json>::absent()?, p_value: <f64 as rt::Json>::absent()?, significant: <bool as rt::Json>::absent()?, n_a: <u64 as rt::Json>::absent()?, n_b: <u64 as rt::Json>::absent()? })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<WelchTest, Bad> {
<WelchTest as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<WelchTest, Bad> {
let v3: u64 = *v1;
{
let v4: u64 = v0.len() as u64;
let v5: u64 = {
if *v1 < v4 && v0[*v1 as usize] > 32 {
*v1
} else {
rt::json::skip_ws(v0, *v1)
}
};
if v5 < v4 && v0[v5 as usize] == 123 && v2 < 128 {
*v1 = v5 + 1;
} else {
rt::json_derive_open_object(v0, v1, v2, "WelchTest")?;
}
}
let v4: u64 = v2 + 1;
let mut v5: f64 = 0.0f64;
let mut v6: f64 = 0.0f64;
let mut v7: f64 = 0.0f64;
let mut v8: u64 = 0;
let mut v9: u64 = 0;
let mut v10: u64 = 0;
let mut v11: u64 = 0;
let mut v12: u64 = 6;
'try_9: {
let mut v13: bool = false;
{
{
let v14: u64 = rt::json::skip_ws(v0, *v1);
if v14 <= v0.len() as u64 && v0.len() as u64 - v14 >= 9 && load_u64_le(v0, v14) ^ 2482716447367722018 | load_u64_le(v0, v14 + 1) ^ 4189038565322350452 == 0 {
{
*v1 = v14 + 9;
v12 = 0;
v5 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
v11 = v11 | 1;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v15: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v15 <= v0.len() as u64 && v0.len() as u64 - v15 >= 5 && load_u32_le(v0, v15) == 577135650 && load_u32_le(v0, v15 + 1) == 975332964 {
{
*v1 = v15 + 5;
v12 = 1;
v6 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
v11 = v11 | 2;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v16: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v16 <= v0.len() as u64 && v0.len() as u64 - v16 >= 10 && load_u64_le(v0, v16) ^ 7310868735959461922 | load_u64_le(v0, v16 + 2) ^ 4189022158411888223 == 0 {
{
*v1 = v16 + 10;
v12 = 2;
v7 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
v11 = v11 | 4;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v17: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v17 <= v0.len() as u64 && v0.len() as u64 - v17 >= 14 && load_u64_le(v0, v17) ^ 7594873744509203234 | load_u64_le(v0, v17 + 6) ^ 4189038620837112166 == 0 {
{
*v1 = v17 + 14;
v12 = 3;
if {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <bool as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
} {
v10 = v10 | 8;
}
v11 = v11 | 8;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v18: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v18 <= v0.len() as u64 && v0.len() as u64 - v18 >= 6 && load_u32_le(v0, v18) == 1633644066 && load_u32_le(v0, v18 + 2) == 975331679 {
{
*v1 = v18 + 6;
v12 = 4;
v8 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
v11 = v11 | 16;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v19: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v19 <= v0.len() as u64 && v0.len() as u64 - v19 >= 6 && load_u32_le(v0, v19) == 1650421282 && load_u32_le(v0, v19 + 2) == 975331935 {
{
*v1 = v19 + 6;
v12 = 5;
v9 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
v11 = v11 | 32;
}
let v20: u64 = rt::json::skip_ws(v0, *v1);
if v20 < v0.len() as u64 && v0[v20 as usize] == 125 {
*v1 = v20 + 1;
v13 = true;
}
}
}
}
}
}
}
}
}
}
}
}
}
v12 = 6;
}
if !v13 {
{
let mut v14: bool = v11 == 0;
let mut v15: u64 = 0;
loop {
let v16: u64 = match match rt::json_derive_next_field(v0, v1, v14, b"\x04\0\0\0\0\0\0\0\0\0\0\t\0\x01\0\r\0\x16\0#\0(\0\0\0\0\0\0\0\0\0\0\0\x06\0t_stat\x02\x01df\x07\x02p_value\x0b\x03significant\x03\x04n_a\x03\x05n_b", &mut v15) { Ok(v) => v, Err(e) => break 'try_9 Err(e) } {
None => break,
Some(v16) => {
v14 = false;
match v16 {
Some(v17) => v17,
None => {
match rt::json::skip_value_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_9 Err(e) };
continue;
},
}
},
};
let v17: u64 = 1u64 << v16;
if v11 & v17 != 0 {
v12 = v16;
break 'try_9 Err(rt::json_derive_bad_duplicate(v15));
}
v12 = v16;
match v16 {
0 | 1 | 2 => {
let v18: f64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
match v16 {
0 => { v5 = v18; },
1 => { v6 = v18; },
2 => { v7 = v18; },
_ => {},
}
},
3 => if {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <bool as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
} {
v10 = v10 | 8;
},
4 | 5 => {
let v18: u64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_9 Err(e) }
};
match v16 {
4 => { v8 = v18; },
5 => { v9 = v18; },
_ => {},
}
},
_ => {},
}
v11 = v11 | v17;
v12 = 6;
}
}
if v11 & 63 != 63 {
v12 = (63 ^ v11 & 63).trailing_zeros() as u64;
break 'try_9 Err(rt::json_derive_bad_missing(v3, b"\0\x03\0f64\x03\x01f64\x03\x02f64\x04\x03bool\x03\x04u64\x03\x05u64", v12));
}
}
Ok(())
}.map_err(|v13| rt::json_derive_bad_in_slot(v13, b"\x04\0\0\0\0\0\0\0\0\0\0\t\0\x01\0\r\0\x16\0#\0(\0\0\0\0\0\0\0\0\0\0\0\x06\0t_stat\x02\x01df\x07\x02p_value\x0b\x03significant\x03\x04n_a\x03\x05n_b", v12))?;
let v13: bool = v10 & 8 != 0;
Ok(WelchTest { t_stat: v5, df: v6, p_value: v7, significant: v13, n_a: v8, n_b: v9 })
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"t_stat\":");
rt::Json::to_json(&self.t_stat, v1, v2);
rt::json::put(v1, v2, ",\"df\":");
rt::Json::to_json(&self.df, v1, v2);
rt::json::put(v1, v2, ",\"p_value\":");
rt::Json::to_json(&self.p_value, v1, v2);
rt::json::put(v1, v2, ",\"significant\":");
rt::Json::to_json(&self.significant, v1, v2);
rt::json::put(v1, v2, ",\"n_a\":");
rt::Json::to_json(&self.n_a, v1, v2);
rt::json::put(v1, v2, ",\"n_b\":");
rt::Json::to_json(&self.n_b, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:528 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct HostInfo {
//         os: str,
//         kernel: str,
//         arch: str,
//         cpu: str,
//         cores: u64,
//         /// Host 1-minute load average observed before the run (`None` when unavailable).
//         load_1m: Option<f64> = Option.None,
//         /// Host 1-minute load average sampled before warmup/timed runs.
//         @std.Json(omit_empty: true) loadavg_before_1m: Option<f64> = Option.None,
//         /// Peak host 1-minute load average observed across before, per-round, and after samples.
//         @std.Json(omit_empty: true) loadavg_peak_1m: Option<f64> = Option.None,
//         /// Host 1-minute load average sampled at the end of the run.
//         @std.Json(omit_empty: true) loadavg_after_1m: Option<f64> = Option.None,
//         /// CPU steal-time percentage delta over the suite (Linux `/proc/stat` `cpu` column 8).
//         @std.Json(omit_empty: true) steal_pct: Option<f64> = Option.None,
//         /// Active Linux CPU frequency governor (`cpu0/cpufreq/scaling_governor`).
//         @std.Json(omit_empty: true) cpu_governor: Option<str> = Option.None,
//         /// Whether Linux SMT is active (`/sys/devices/system/cpu/smt/active`).
//         @std.Json(omit_empty: true) smt_active: Option<bool> = Option.None,
//         /// Active Linux transparent hugepage setting (`transparent_hugepage/enabled`).
//         @std.Json(omit_empty: true) thp: Option<str> = Option.None,
//         /// Policy version governing `publication_tier` and host telemetry fields.
//         runner_policy_version: str = RUNNER_POLICY_VERSION,
//     }
impl rt::Json for HostInfo {
fn absent() -> Result<HostInfo, Bad> {
Ok(HostInfo { os: <Str as rt::Json>::absent()?, kernel: <Str as rt::Json>::absent()?, arch: <Str as rt::Json>::absent()?, cpu: <Str as rt::Json>::absent()?, cores: <u64 as rt::Json>::absent()?, load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<HostInfo, Bad> {
<HostInfo as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<HostInfo, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
let mut v10: Option<u64> = None;
let mut v11: Option<u64> = None;
let mut v12: Option<u64> = None;
let mut v13: Option<u64> = None;
let mut v14: Option<u64> = None;
let mut v15: Option<u64> = None;
let mut v16: Option<u64> = None;
let mut v17: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "HostInfo")?;
let mut v18: bool = true;
let mut v19: u64 = 0;
loop {
let v20: u64 = match rt::json_derive_scan_next_field(v0, v1, v18, b"\x05\0\0\0\0\0\0\0\0\0\0\0\0\x08\x01\0\0\0\0\0\0L\0\0\0\0\0w\0\0\0\0\0\0\0\0\0\0\0\x01\0\x05\0\r\0\x18\0\0\0(\0i\0\x1f\0\0\0^\0\x03\x01\x13\0;\0\x02\0os\x06\x01kernel\x04\x02arch\x03\x03cpu\x05\x04cores\x07\x05load_1m\x11\x06loadavg_before_1m\x0f\x07loadavg_peak_1m\x10\x08loadavg_after_1m\t\tsteal_pct\x0c\ncpu_governor\n\x0bsmt_active\x03\x0cthp\x15\rrunner_policy_version", &mut v19)? {
None => break,
Some(v20) => {
v18 = false;
match v20 {
Some(v21) => v21,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v20 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "os", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "kernel", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "arch", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "cpu", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "cores", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "load_1m", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "loadavg_before_1m", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "loadavg_peak_1m", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "loadavg_after_1m", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "steal_pct", "a unique field", rt::json::Token::Str));
},
10 => if matches!(v14, None) {
v14 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "cpu_governor", "a unique field", rt::json::Token::Str));
},
11 => if matches!(v15, None) {
v15 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "smt_active", "a unique field", rt::json::Token::Str));
},
12 => if matches!(v16, None) {
v16 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "thp", "a unique field", rt::json::Token::Str));
},
13 => if matches!(v17, None) {
v17 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "runner_policy_version", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v18: u64 = *v1;
let v19: Str = match v4 {
Some(v19) => {
*v1 = v19;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v20| rt::json_derive_bad_in_field(v20, "os"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "os", "str", rt::json::Token::Missing)),
};
let v20: Str = match v5 {
Some(v20) => {
*v1 = v20;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v21| rt::json_derive_bad_in_field(v21, "kernel"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "kernel", "str", rt::json::Token::Missing)),
};
let v21: Str = match v6 {
Some(v21) => {
*v1 = v21;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v22| rt::json_derive_bad_in_field(v22, "arch"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "arch", "str", rt::json::Token::Missing)),
};
let v22: Str = match v7 {
Some(v22) => {
*v1 = v22;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v23| rt::json_derive_bad_in_field(v23, "cpu"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "cpu", "str", rt::json::Token::Missing)),
};
let v23: u64 = match v8 {
Some(v23) => {
*v1 = v23;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "cores"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "cores", "u64", rt::json::Token::Missing)),
};
*v1 = v18;
let mut v24: HostInfo = HostInfo { os: v19, kernel: v20, arch: v21, cpu: v22, cores: v23, load_1m: None, loadavg_before_1m: None, loadavg_peak_1m: None, loadavg_after_1m: None, steal_pct: None, cpu_governor: None, smt_active: None, thp: None, runner_policy_version: Str::from(RUNNER_POLICY_VERSION) };
match v9 {
Some(v25) => {
*v1 = v25;
v24.load_1m = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "load_1m"))?;
},
_ => {},
}
match v10 {
Some(v25) => {
*v1 = v25;
v24.loadavg_before_1m = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "loadavg_before_1m"))?;
},
_ => {},
}
match v11 {
Some(v25) => {
*v1 = v25;
v24.loadavg_peak_1m = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "loadavg_peak_1m"))?;
},
_ => {},
}
match v12 {
Some(v25) => {
*v1 = v25;
v24.loadavg_after_1m = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "loadavg_after_1m"))?;
},
_ => {},
}
match v13 {
Some(v25) => {
*v1 = v25;
v24.steal_pct = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "steal_pct"))?;
},
_ => {},
}
match v14 {
Some(v25) => {
*v1 = v25;
v24.cpu_governor = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "cpu_governor"))?;
},
_ => {},
}
match v15 {
Some(v25) => {
*v1 = v25;
v24.smt_active = <Option<bool> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "smt_active"))?;
},
_ => {},
}
match v16 {
Some(v25) => {
*v1 = v25;
v24.thp = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "thp"))?;
},
_ => {},
}
match v17 {
Some(v25) => {
*v1 = v25;
v24.runner_policy_version = <Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "runner_policy_version"))?;
},
_ => {},
}
*v1 = v18;
Ok(v24)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{");
rt::json::put(v1, v2, "\"os\":");
rt::Json::to_json(&self.os, v1, v2);
rt::json::put(v1, v2, ",\"kernel\":");
rt::Json::to_json(&self.kernel, v1, v2);
rt::json::put(v1, v2, ",\"arch\":");
rt::Json::to_json(&self.arch, v1, v2);
rt::json::put(v1, v2, ",\"cpu\":");
rt::Json::to_json(&self.cpu, v1, v2);
rt::json::put(v1, v2, ",\"cores\":");
rt::Json::to_json(&self.cores, v1, v2);
rt::json::put(v1, v2, ",\"load_1m\":");
rt::Json::to_json(&self.load_1m, v1, v2);
if !matches!(self.loadavg_before_1m, None) {
rt::json::put(v1, v2, ",\"loadavg_before_1m\":");
rt::Json::to_json(&self.loadavg_before_1m, v1, v2);
}
if !matches!(self.loadavg_peak_1m, None) {
rt::json::put(v1, v2, ",\"loadavg_peak_1m\":");
rt::Json::to_json(&self.loadavg_peak_1m, v1, v2);
}
if !matches!(self.loadavg_after_1m, None) {
rt::json::put(v1, v2, ",\"loadavg_after_1m\":");
rt::Json::to_json(&self.loadavg_after_1m, v1, v2);
}
if !matches!(self.steal_pct, None) {
rt::json::put(v1, v2, ",\"steal_pct\":");
rt::Json::to_json(&self.steal_pct, v1, v2);
}
if !matches!(self.cpu_governor, None) {
rt::json::put(v1, v2, ",\"cpu_governor\":");
rt::Json::to_json(&self.cpu_governor, v1, v2);
}
if !matches!(self.smt_active, None) {
rt::json::put(v1, v2, ",\"smt_active\":");
rt::Json::to_json(&self.smt_active, v1, v2);
}
if !matches!(self.thp, None) {
rt::json::put(v1, v2, ",\"thp\":");
rt::Json::to_json(&self.thp, v1, v2);
}
rt::json::put(v1, v2, ",\"runner_policy_version\":");
rt::Json::to_json(&self.runner_policy_version, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:556 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct ConfigSummary {
//         warmup: u64,
//         runs: u64,
//         order: str,
//         seed: Option<u64>,
//         shell: str,
//         verify: bool,
//         verify_sort: bool,
//         ignore_failure: bool,
//         cwd: Option<str>,
//         stdin_file: Option<str>,
//         hw: bool = false,
//         max_load: Option<f64> = Option.None,
//         locked: bool = false,
//         /// Linux CPU core index pinned via `--pin`.
//         @std.Json(omit_empty: true) pinned_cpu: Option<u64> = Option.None,
//         /// Hash algorithm used for parity verification (`"blake3"` or `"sha256"`).
//         @std.Json(omit_empty: true) parity_hash: Option<str> = Option.None,
//         /// Active ISA scan mode (`"check"` or `"forbid-avx512"`).
//         @std.Json(omit_empty: true) isa_mode: Option<str> = Option.None,
//         /// Whether `DT_NEEDED` shared-library scanning was enabled during ISA inspection.
//         @std.Json(omit_empty: true) isa_deps: Option<bool> = Option.None,
//         /// Fairness tier (`"strict-1to1"`, `"idiomatic-safe"`, or `"unchecked"`).
//         @std.Json(omit_empty: true) tier: Option<str> = Option.None,
//         /// Target CPU ISA label recorded via `--cpu-target`.
//         @std.Json(omit_empty: true) cpu_target: Option<str> = Option.None,
//         /// Raw input bytes per run configured via `--bytes`.
//         @std.Json(omit_empty: true) bytes: Option<u64> = Option.None,
//         /// True when `--strict-hw-mux` was enabled.
//         @std.Json(omit_empty: true) strict_hw_mux: Option<bool> = Option.None,
//         /// True when samples were loaded via `--ingest-jsonl`.
//         @std.Json(omit_empty: true) ingested_jsonl: Option<bool> = Option.None,
//     }
impl rt::Json for ConfigSummary {
fn absent() -> Result<ConfigSummary, Bad> {
Ok(ConfigSummary { warmup: <u64 as rt::Json>::absent()?, runs: <u64 as rt::Json>::absent()?, order: <Str as rt::Json>::absent()?, seed: <Option<u64> as rt::Json>::absent()?, shell: <Str as rt::Json>::absent()?, verify: <bool as rt::Json>::absent()?, verify_sort: <bool as rt::Json>::absent()?, ignore_failure: <bool as rt::Json>::absent()?, cwd: <Option<Str> as rt::Json>::absent()?, stdin_file: <Option<Str> as rt::Json>::absent()?, hw: false, locked: false, max_load: None, pinned_cpu: None, parity_hash: None, isa_mode: None, isa_deps: None, tier: None, cpu_target: None, bytes: None, strict_hw_mux: None, ingested_jsonl: None })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<ConfigSummary, Bad> {
<ConfigSummary as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<ConfigSummary, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
let mut v10: Option<u64> = None;
let mut v11: Option<u64> = None;
let mut v12: Option<u64> = None;
let mut v13: Option<u64> = None;
let mut v14: Option<u64> = None;
let mut v15: Option<u64> = None;
let mut v16: Option<u64> = None;
let mut v17: Option<u64> = None;
let mut v18: Option<u64> = None;
let mut v19: Option<u64> = None;
let mut v20: Option<u64> = None;
let mut v21: Option<u64> = None;
let mut v22: Option<u64> = None;
let mut v23: Option<u64> = None;
let mut v24: Option<u64> = None;
let mut v25: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "ConfigSummary")?;
let mut v26: bool = true;
let mut v27: u64 = 0;
loop {
let v28: u64 = match rt::json_derive_scan_next_field(v0, v1, v26, b"\x06\0\08\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0#\0.\x01o\0\x12\x01\0\0\0\0M\0+\0\x0f\0\0\0\x1c\x01D\x01{\x005\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0H\0\0\0\0\0\t\0g\0]\0\0\0\0\0\x16\0\0\0\0\0\0\0\0\0\0\0\x01\0\x1c\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x08\x01\0\0\0\0\0\0Y\0\0\0\"\x01\x06\0warmup\x04\x01runs\x05\x02order\x04\x03seed\x05\x04shell\x06\x05verify\x0b\x06verify_sort\x0e\x07ignore_failure\x03\x08cwd\n\tstdin_file\x02\nhw\x08\x0bmax_load\x06\x0clocked\n\rpinned_cpu\x0b\x0eparity_hash\x08\x0fisa_mode\x08\x10isa_deps\x04\x11tier\n\x12cpu_target\x05\x13bytes\r\x14strict_hw_mux\x0e\x15ingested_jsonl", &mut v27)? {
None => break,
Some(v28) => {
v26 = false;
match v28 {
Some(v29) => v29,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v28 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "warmup", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "runs", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "order", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "seed", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "shell", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "verify", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "verify_sort", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "ignore_failure", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "cwd", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "stdin_file", "a unique field", rt::json::Token::Str));
},
10 => if matches!(v14, None) {
v14 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "hw", "a unique field", rt::json::Token::Str));
},
11 => if matches!(v15, None) {
v15 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "max_load", "a unique field", rt::json::Token::Str));
},
12 => if matches!(v16, None) {
v16 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "locked", "a unique field", rt::json::Token::Str));
},
13 => if matches!(v17, None) {
v17 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "pinned_cpu", "a unique field", rt::json::Token::Str));
},
14 => if matches!(v18, None) {
v18 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "parity_hash", "a unique field", rt::json::Token::Str));
},
15 => if matches!(v19, None) {
v19 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "isa_mode", "a unique field", rt::json::Token::Str));
},
16 => if matches!(v20, None) {
v20 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "isa_deps", "a unique field", rt::json::Token::Str));
},
17 => if matches!(v21, None) {
v21 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "tier", "a unique field", rt::json::Token::Str));
},
18 => if matches!(v22, None) {
v22 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "cpu_target", "a unique field", rt::json::Token::Str));
},
19 => if matches!(v23, None) {
v23 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "bytes", "a unique field", rt::json::Token::Str));
},
20 => if matches!(v24, None) {
v24 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "strict_hw_mux", "a unique field", rt::json::Token::Str));
},
21 => if matches!(v25, None) {
v25 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v27, "ingested_jsonl", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v26: u64 = *v1;
let v27: u64 = match v4 {
Some(v27) => {
*v1 = v27;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v28| rt::json_derive_bad_in_field(v28, "warmup"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "warmup", "u64", rt::json::Token::Missing)),
};
let v28: u64 = match v5 {
Some(v28) => {
*v1 = v28;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v29| rt::json_derive_bad_in_field(v29, "runs"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "runs", "u64", rt::json::Token::Missing)),
};
let v29: Str = match v6 {
Some(v29) => {
*v1 = v29;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "order"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "order", "str", rt::json::Token::Missing)),
};
let v30: Option<u64> = match v7 {
Some(v30) => {
*v1 = v30;
<Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v31| rt::json_derive_bad_in_field(v31, "seed"))?
},
_ => None,
};
let v31: Str = match v8 {
Some(v31) => {
*v1 = v31;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v32| rt::json_derive_bad_in_field(v32, "shell"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "shell", "str", rt::json::Token::Missing)),
};
let v32: bool = match v9 {
Some(v32) => {
*v1 = v32;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v33| rt::json_derive_bad_in_field(v33, "verify"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "verify", "bool", rt::json::Token::Missing)),
};
let v33: bool = match v10 {
Some(v33) => {
*v1 = v33;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v34| rt::json_derive_bad_in_field(v34, "verify_sort"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "verify_sort", "bool", rt::json::Token::Missing)),
};
let v34: bool = match v11 {
Some(v34) => {
*v1 = v34;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v35| rt::json_derive_bad_in_field(v35, "ignore_failure"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "ignore_failure", "bool", rt::json::Token::Missing)),
};
let v35: Option<Str> = match v12 {
Some(v35) => {
*v1 = v35;
<Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v36| rt::json_derive_bad_in_field(v36, "cwd"))?
},
_ => None,
};
let v36: Option<Str> = match v13 {
Some(v36) => {
*v1 = v36;
<Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v37| rt::json_derive_bad_in_field(v37, "stdin_file"))?
},
_ => None,
};
let v37: bool = match v14 {
Some(v37) => {
*v1 = v37;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v38| rt::json_derive_bad_in_field(v38, "hw"))?
},
_ => false,
};
let v38: bool = match v16 {
Some(v38) => {
*v1 = v38;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v39| rt::json_derive_bad_in_field(v39, "locked"))?
},
_ => false,
};
*v1 = v26;
let mut v39: ConfigSummary = ConfigSummary { warmup: v27, runs: v28, order: v29, seed: v30, shell: v31, verify: v32, verify_sort: v33, ignore_failure: v34, cwd: v35, stdin_file: v36, hw: v37, locked: v38, max_load: None, pinned_cpu: None, parity_hash: None, isa_mode: None, isa_deps: None, tier: None, cpu_target: None, bytes: None, strict_hw_mux: None, ingested_jsonl: None };
match v15 {
Some(v40) => {
*v1 = v40;
v39.max_load = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "max_load"))?;
},
_ => {},
}
match v17 {
Some(v40) => {
*v1 = v40;
v39.pinned_cpu = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "pinned_cpu"))?;
},
_ => {},
}
match v18 {
Some(v40) => {
*v1 = v40;
v39.parity_hash = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "parity_hash"))?;
},
_ => {},
}
match v19 {
Some(v40) => {
*v1 = v40;
v39.isa_mode = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "isa_mode"))?;
},
_ => {},
}
match v20 {
Some(v40) => {
*v1 = v40;
v39.isa_deps = <Option<bool> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "isa_deps"))?;
},
_ => {},
}
match v21 {
Some(v40) => {
*v1 = v40;
v39.tier = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "tier"))?;
},
_ => {},
}
match v22 {
Some(v40) => {
*v1 = v40;
v39.cpu_target = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "cpu_target"))?;
},
_ => {},
}
match v23 {
Some(v40) => {
*v1 = v40;
v39.bytes = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "bytes"))?;
},
_ => {},
}
match v24 {
Some(v40) => {
*v1 = v40;
v39.strict_hw_mux = <Option<bool> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "strict_hw_mux"))?;
},
_ => {},
}
match v25 {
Some(v40) => {
*v1 = v40;
v39.ingested_jsonl = <Option<bool> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v41| rt::json_derive_bad_in_field(v41, "ingested_jsonl"))?;
},
_ => {},
}
*v1 = v26;
Ok(v39)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{");
rt::json::put(v1, v2, "\"warmup\":");
rt::Json::to_json(&self.warmup, v1, v2);
rt::json::put(v1, v2, ",\"runs\":");
rt::Json::to_json(&self.runs, v1, v2);
rt::json::put(v1, v2, ",\"order\":");
rt::Json::to_json(&self.order, v1, v2);
rt::json::put(v1, v2, ",\"seed\":");
rt::Json::to_json(&self.seed, v1, v2);
rt::json::put(v1, v2, ",\"shell\":");
rt::Json::to_json(&self.shell, v1, v2);
rt::json::put(v1, v2, ",\"verify\":");
rt::Json::to_json(&self.verify, v1, v2);
rt::json::put(v1, v2, ",\"verify_sort\":");
rt::Json::to_json(&self.verify_sort, v1, v2);
rt::json::put(v1, v2, ",\"ignore_failure\":");
rt::Json::to_json(&self.ignore_failure, v1, v2);
rt::json::put(v1, v2, ",\"cwd\":");
rt::Json::to_json(&self.cwd, v1, v2);
rt::json::put(v1, v2, ",\"stdin_file\":");
rt::Json::to_json(&self.stdin_file, v1, v2);
rt::json::put(v1, v2, ",\"hw\":");
rt::Json::to_json(&self.hw, v1, v2);
rt::json::put(v1, v2, ",\"max_load\":");
rt::Json::to_json(&self.max_load, v1, v2);
rt::json::put(v1, v2, ",\"locked\":");
rt::Json::to_json(&self.locked, v1, v2);
if !matches!(self.pinned_cpu, None) {
rt::json::put(v1, v2, ",\"pinned_cpu\":");
rt::Json::to_json(&self.pinned_cpu, v1, v2);
}
if !matches!(self.parity_hash, None) {
rt::json::put(v1, v2, ",\"parity_hash\":");
rt::Json::to_json(&self.parity_hash, v1, v2);
}
if !matches!(self.isa_mode, None) {
rt::json::put(v1, v2, ",\"isa_mode\":");
rt::Json::to_json(&self.isa_mode, v1, v2);
}
if !matches!(self.isa_deps, None) {
rt::json::put(v1, v2, ",\"isa_deps\":");
rt::Json::to_json(&self.isa_deps, v1, v2);
}
if !matches!(self.tier, None) {
rt::json::put(v1, v2, ",\"tier\":");
rt::Json::to_json(&self.tier, v1, v2);
}
if !matches!(self.cpu_target, None) {
rt::json::put(v1, v2, ",\"cpu_target\":");
rt::Json::to_json(&self.cpu_target, v1, v2);
}
if !matches!(self.bytes, None) {
rt::json::put(v1, v2, ",\"bytes\":");
rt::Json::to_json(&self.bytes, v1, v2);
}
if !matches!(self.strict_hw_mux, None) {
rt::json::put(v1, v2, ",\"strict_hw_mux\":");
rt::Json::to_json(&self.strict_hw_mux, v1, v2);
}
if !matches!(self.ingested_jsonl, None) {
rt::json::put(v1, v2, ",\"ingested_jsonl\":");
rt::Json::to_json(&self.ingested_jsonl, v1, v2);
}
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:767 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct ComparisonRow {
//         index: u64,
//         name: str,
//         /// `"compared"`, `"missing baseline"`, `"disqualified"`, `"no samples"`, or `"no baseline samples"`.
//         status: ComparisonStatus,
//         baseline_median_s: f64,
//         current_median_s: f64,
//         /// `median(baseline) / median(candidate)`, so `> 1.0` means this run is faster.
//         ratio: f64,
//         ci_lo: f64,
//         ci_hi: f64,
//         /// Two-sided Welch p-value over the two runs' wall-time samples.
//         p_value: f64,
//         /// `p_value < 0.05`.
//         significant: bool,
//         /// Percent slower than the baseline (negative when faster).
//         delta_pct: f64,
//         /// `"slower"`, `"faster"`, `"mixed"`, or `"none"`: the Welch mean sign and the median
//         /// delta agree on the first two, disagree on `"mixed"`, and are insignificant on `"none"`.
//         direction: ComparisonDirection,
//         /// Significant slowdown against the baseline (`direction is .Slower`).
//         regression: bool,
//         /// `1.84x faster (p < 0.001)` / `mixed / inconclusive (p < 0.01)` / `no significant diff`.
//         verdict: str,
//     }
impl rt::Json for ComparisonRow {
fn absent() -> Result<ComparisonRow, Bad> {
Ok(ComparisonRow { index: <u64 as rt::Json>::absent()?, name: <Str as rt::Json>::absent()?, status: <ComparisonStatus as rt::Json>::absent()?, baseline_median_s: <f64 as rt::Json>::absent()?, current_median_s: <f64 as rt::Json>::absent()?, ratio: <f64 as rt::Json>::absent()?, ci_lo: <f64 as rt::Json>::absent()?, ci_hi: <f64 as rt::Json>::absent()?, p_value: <f64 as rt::Json>::absent()?, significant: <bool as rt::Json>::absent()?, delta_pct: <f64 as rt::Json>::absent()?, direction: <ComparisonDirection as rt::Json>::absent()?, regression: <bool as rt::Json>::absent()?, verdict: <Str as rt::Json>::absent()? })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<ComparisonRow, Bad> {
<ComparisonRow as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<ComparisonRow, Bad> {
let v3: u64 = *v1;
{
let v4: u64 = v0.len() as u64;
let v5: u64 = {
if *v1 < v4 && v0[*v1 as usize] > 32 {
*v1
} else {
rt::json::skip_ws(v0, *v1)
}
};
if v5 < v4 && v0[v5 as usize] == 123 && v2 < 128 {
*v1 = v5 + 1;
} else {
rt::json_derive_open_object(v0, v1, v2, "ComparisonRow")?;
}
}
let v4: u64 = v2 + 1;
let mut v5: u64 = 0;
let mut v6: Str = Str::new();
let mut v7: Option<ComparisonStatus> = None;
let mut v8: f64 = 0.0f64;
let mut v9: f64 = 0.0f64;
let mut v10: f64 = 0.0f64;
let mut v11: f64 = 0.0f64;
let mut v12: f64 = 0.0f64;
let mut v13: f64 = 0.0f64;
let mut v14: f64 = 0.0f64;
let mut v15: Option<ComparisonDirection> = None;
let mut v16: Str = Str::new();
let mut v17: u64 = 0;
let mut v18: u64 = 0;
let mut v19: u64 = 14;
{
let mut v20: Option<Bad> = None;
if let Err(v21) = 'try_13: {
let mut v21: bool = false;
{
{
let v22: u64 = rt::json::skip_ws(v0, *v1);
if v22 <= v0.len() as u64 && v0.len() as u64 - v22 >= 8 && load_u64_le(v0, v22) == 4189042980279970082 {
{
*v1 = v22 + 8;
v19 = 0;
v5 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 1;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v23: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v23 <= v0.len() as u64 && v0.len() as u64 - v23 >= 7 && load_u32_le(v0, v23) == 1835101730 && load_u32_le(v0, v23 + 3) == 975332717 {
{
*v1 = v23 + 7;
v19 = 1;
v6 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match rt::json::get_str(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 2;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v24: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v24 <= v0.len() as u64 && v0.len() as u64 - v24 >= 9 && load_u64_le(v0, v24) ^ 2482456962322952994 | load_u64_le(v0, v24 + 1) ^ 4189037551708894323 == 0 {
{
*v1 = v24 + 9;
v19 = 2;
v7 = Some(match <ComparisonStatus as rt::Json>::from_json_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_13 Err(e) });
v18 = v18 | 4;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v25: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v25 <= v0.len() as u64 && v0.len() as u64 - v25 >= 20 && load_u64_le(v0, v25) == 7956009399709950498 && load_u64_le(v0, v25 + 8) == 7953754296832319333 && load_u64_le(v0, v25 + 12) == 4189037457118947684 {
{
*v1 = v25 + 20;
v19 = 3;
v8 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 8;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v26: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v26 <= v0.len() as u64 && v0.len() as u64 - v26 >= 19 && load_u64_le(v0, v26) == 8389754698058785570 && load_u64_le(v0, v26 + 8) == 6876540786325155167 && load_u64_le(v0, v26 + 11) == 4189037457118947684 {
{
*v1 = v26 + 19;
v19 = 4;
v9 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 16;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v27: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v27 <= v0.len() as u64 && v0.len() as u64 - v27 >= 8 && load_u64_le(v0, v27) == 4189033102122775074 {
{
*v1 = v27 + 8;
v19 = 5;
v10 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 32;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v28: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v28 <= v0.len() as u64 && v0.len() as u64 - v28 >= 8 && load_u64_le(v0, v28) == 4189033114655875874 {
{
*v1 = v28 + 8;
v19 = 6;
v11 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 64;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v29: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v29 <= v0.len() as u64 && v0.len() as u64 - v29 >= 8 && load_u64_le(v0, v29) == 4189026500406240034 {
{
*v1 = v29 + 8;
v19 = 7;
v12 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 128;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v30: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v30 <= v0.len() as u64 && v0.len() as u64 - v30 >= 10 && load_u64_le(v0, v30) ^ 7310868735959461922 | load_u64_le(v0, v30 + 2) ^ 4189022158411888223 == 0 {
{
*v1 = v30 + 10;
v19 = 8;
v13 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 256;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v31: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v31 <= v0.len() as u64 && v0.len() as u64 - v31 >= 14 && load_u64_le(v0, v31) ^ 7594873744509203234 | load_u64_le(v0, v31 + 6) ^ 4189038620837112166 == 0 {
{
*v1 = v31 + 14;
v19 = 9;
if {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <bool as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
} {
v17 = v17 | 512;
}
v18 = v18 | 512;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v32: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v32 <= v0.len() as u64 && v0.len() as u64 - v32 >= 12 && load_u64_le(v0, v32) ^ 8097297807698125858 | load_u64_le(v0, v32 + 4) ^ 4189038573843865972 == 0 {
{
*v1 = v32 + 12;
v19 = 10;
v14 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 1024;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v33: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v33 <= v0.len() as u64 && v0.len() as u64 - v33 >= 12 && load_u64_le(v0, v33) ^ 7598807758643225634 | load_u64_le(v0, v33 + 4) ^ 4189032028197643109 == 0 {
{
*v1 = v33 + 12;
v19 = 11;
v15 = Some(match <ComparisonDirection as rt::Json>::from_json_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_13 Err(e) });
v18 = v18 | 2048;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v34: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v34 <= v0.len() as u64 && v0.len() as u64 - v34 >= 13 && load_u64_le(v0, v34) ^ 8319104478718816802 | load_u64_le(v0, v34 + 5) ^ 4189032028197581669 == 0 {
{
*v1 = v34 + 13;
v19 = 12;
if {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <bool as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
} {
v17 = v17 | 4096;
}
v18 = v18 | 4096;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v35: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v35 <= v0.len() as u64 && v0.len() as u64 - v35 >= 10 && load_u64_le(v0, v35) ^ 8386662811230893602 | load_u64_le(v0, v35 + 2) ^ 4189038573726757477 == 0 {
{
*v1 = v35 + 10;
v19 = 13;
v16 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match rt::json::get_str(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
v18 = v18 | 8192;
}
let v36: u64 = rt::json::skip_ws(v0, *v1);
if v36 < v0.len() as u64 && v0[v36 as usize] == 125 {
*v1 = v36 + 1;
v21 = true;
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
v19 = 14;
}
if !v21 {
{
let mut v22: bool = v18 == 0;
let mut v23: u64 = 0;
loop {
let v24: u64 = match match rt::json_derive_next_field(v0, v1, v22, b"\x05;\0\0\0\0\0\0\0\0\0B\0Y\0)\0\x16\0\0\0\0\0\0\0|\0\0\0\x08\0\x01\0\0\0\0\0\0\0I\0f\0\x08\x01P\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0q\0\x0e\0\x05\0index\x04\x01name\x06\x02status\x11\x03baseline_median_s\x10\x04current_median_s\x05\x05ratio\x05\x06ci_lo\x05\x07ci_hi\x07\x08p_value\x0b\tsignificant\t\ndelta_pct\t\x0bdirection\n\x0cregression\x07\rverdict", &mut v23) { Ok(v) => v, Err(e) => break 'try_13 Err(e) } {
None => break,
Some(v24) => {
v22 = false;
match v24 {
Some(v25) => v25,
None => {
match rt::json::skip_value_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_13 Err(e) };
continue;
},
}
},
};
let v25: u64 = 1u64 << v24;
if v18 & v25 != 0 {
v19 = v24;
break 'try_13 Err(rt::json_derive_bad_duplicate(v23));
}
v19 = v24;
match v24 {
0 => { v5 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
}; },
1 | 13 => {
let v26: Str = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match rt::json::get_str(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
match v24 {
1 => { v6 = v26; },
13 => { v16 = v26; },
_ => {},
}
},
2 => { v7 = Some(match <ComparisonStatus as rt::Json>::from_json_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }); },
3 | 4 | 5 | 6 | 7 | 8 | 10 => {
let v26: f64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
match v24 {
3 => { v8 = v26; },
4 => { v9 = v26; },
5 => { v10 = v26; },
6 => { v11 = v26; },
7 => { v12 = v26; },
8 => { v13 = v26; },
10 => { v14 = v26; },
_ => {},
}
},
9 | 12 => {
let v26: bool = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <bool as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }
};
match v24 {
9 => if v26 {
v17 = v17 | 512;
},
12 => if v26 {
v17 = v17 | 4096;
},
_ => {},
}
},
11 => { v15 = Some(match <ComparisonDirection as rt::Json>::from_json_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_13 Err(e) }); },
_ => {},
}
v18 = v18 | v25;
v19 = 14;
}
}
if v18 & 16383 != 16383 {
v19 = (16383 ^ v18 & 16383).trailing_zeros() as u64;
break 'try_13 Err(rt::json_derive_bad_missing(v3, b"\0\x03\0u64\x03\x01str\x10\x02ComparisonStatus\x03\x03f64\x03\x04f64\x03\x05f64\x03\x06f64\x03\x07f64\x03\x08f64\x04\tbool\x03\nf64\x13\x0bComparisonDirection\x04\x0cbool\x03\rstr", v19));
}
}
Ok(())
} { v20 = Some(v21.clone()); }
match v20 {
Some(v21) => return Err(rt::json_derive_bad_in_slot(v21, b"\x05;\0\0\0\0\0\0\0\0\0B\0Y\0)\0\x16\0\0\0\0\0\0\0|\0\0\0\x08\0\x01\0\0\0\0\0\0\0I\0f\0\x08\x01P\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0q\0\x0e\0\x05\0index\x04\x01name\x06\x02status\x11\x03baseline_median_s\x10\x04current_median_s\x05\x05ratio\x05\x06ci_lo\x05\x07ci_hi\x07\x08p_value\x0b\tsignificant\t\ndelta_pct\t\x0bdirection\n\x0cregression\x07\rverdict", v19)),
None => {},
}
}
let v20: ComparisonStatus = match v7 {
Some(v20) => v20,
_ => return Err(rt::json_derive_bad(v3, "", rt::json::Token::Missing)),
};
let v21: bool = v17 & 512 != 0;
let v22: ComparisonDirection = match v15 {
Some(v22) => v22,
_ => return Err(rt::json_derive_bad(v3, "", rt::json::Token::Missing)),
};
let v23: bool = v17 & 4096 != 0;
Ok(ComparisonRow { index: v5, name: v6, status: v20, baseline_median_s: v8, current_median_s: v9, ratio: v10, ci_lo: v11, ci_hi: v12, p_value: v13, significant: v21, delta_pct: v14, direction: v22, regression: v23, verdict: v16 })
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"index\":");
rt::Json::to_json(&self.index, v1, v2);
rt::json::put(v1, v2, ",\"name\":");
rt::Json::to_json(&self.name, v1, v2);
rt::json::put(v1, v2, ",\"status\":");
rt::Json::to_json(&self.status, v1, v2);
rt::json::put(v1, v2, ",\"baseline_median_s\":");
rt::Json::to_json(&self.baseline_median_s, v1, v2);
rt::json::put(v1, v2, ",\"current_median_s\":");
rt::Json::to_json(&self.current_median_s, v1, v2);
rt::json::put(v1, v2, ",\"ratio\":");
rt::Json::to_json(&self.ratio, v1, v2);
rt::json::put(v1, v2, ",\"ci_lo\":");
rt::Json::to_json(&self.ci_lo, v1, v2);
rt::json::put(v1, v2, ",\"ci_hi\":");
rt::Json::to_json(&self.ci_hi, v1, v2);
rt::json::put(v1, v2, ",\"p_value\":");
rt::Json::to_json(&self.p_value, v1, v2);
rt::json::put(v1, v2, ",\"significant\":");
rt::Json::to_json(&self.significant, v1, v2);
rt::json::put(v1, v2, ",\"delta_pct\":");
rt::Json::to_json(&self.delta_pct, v1, v2);
rt::json::put(v1, v2, ",\"direction\":");
rt::Json::to_json(&self.direction, v1, v2);
rt::json::put(v1, v2, ",\"regression\":");
rt::Json::to_json(&self.regression, v1, v2);
rt::json::put(v1, v2, ",\"verdict\":");
rt::Json::to_json(&self.verdict, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:795 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct ComparisonReport {
//         baseline: str,
//         fail_on_regression_pct: Option<f64>,
//         regressions: u64,
//         /// Whether `--fail-on-regression` was given and at least one row crossed it.
//         failed: bool,
//         rows: Vec<ComparisonRow>,
//     }
impl rt::Json for ComparisonReport {
fn absent() -> Result<ComparisonReport, Bad> {
Ok(ComparisonReport { baseline: <Str as rt::Json>::absent()?, fail_on_regression_pct: <Option<f64> as rt::Json>::absent()?, regressions: <u64 as rt::Json>::absent()?, failed: <bool as rt::Json>::absent()?, rows: <Vec<ComparisonRow> as rt::Json>::absent()? })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<ComparisonReport, Bad> {
<ComparisonReport as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<ComparisonReport, Bad> {
let v3: u64 = *v1;
{
let v4: u64 = v0.len() as u64;
let v5: u64 = {
if *v1 < v4 && v0[*v1 as usize] > 32 {
*v1
} else {
rt::json::skip_ws(v0, *v1)
}
};
if v5 < v4 && v0[v5 as usize] == 123 && v2 < 128 {
*v1 = v5 + 1;
} else {
rt::json_derive_open_object(v0, v1, v2, "ComparisonReport")?;
}
}
let v4: u64 = v2 + 1;
let mut v5: Str = Str::new();
let mut v6: Option<f64> = None;
let mut v7: u64 = 0;
let mut v8: Vec<ComparisonRow> = Vec::new();
let mut v9: u64 = 0;
let mut v10: u64 = 0;
let mut v11: u64 = 5;
{
let mut v12: Option<Bad> = None;
if let Err(v13) = 'try_15: {
let mut v13: bool = false;
{
{
let v14: u64 = rt::json::skip_ws(v0, *v1);
if v14 <= v0.len() as u64 && v0.len() as u64 - v14 >= 11 && load_u64_le(v0, v14) ^ 7956009399709950498 | load_u64_le(v0, v14 + 3) ^ 4189022128297502067 == 0 {
{
*v1 = v14 + 11;
v11 = 0;
v5 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match rt::json::get_str(v0, v1) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
};
v10 = v10 | 1;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v15: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v15 <= v0.len() as u64 && v0.len() as u64 - v15 >= 25 && load_u64_le(v0, v15) == 7957683985816053282 && load_u64_le(v0, v15 + 8) == 8319104478718816863 && load_u64_le(v0, v15 + 16) == 2482718628876545897 && load_u64_le(v0, v15 + 17) == 4189038573843869295 {
*v1 = v15 + 25;
v11 = 1;
v6 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <Option<f64> as rt::Json>::from_json_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
};
v10 = v10 | 2;
}
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v15: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v15 <= v0.len() as u64 && v0.len() as u64 - v15 >= 14 && load_u64_le(v0, v15) ^ 8319104478718816802 | load_u64_le(v0, v15 + 6) ^ 4189037521560761203 == 0 {
{
*v1 = v15 + 14;
v11 = 2;
v7 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
};
v10 = v10 | 4;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v16: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v16 <= v0.len() as u64 && v0.len() as u64 - v16 >= 9 && load_u64_le(v0, v16) ^ 2478217211259479586 | load_u64_le(v0, v16 + 1) ^ 4189020990181302630 == 0 {
{
*v1 = v16 + 9;
v11 = 3;
if {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <bool as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
} {
v9 = v9 | 8;
}
v10 = v10 | 8;
}
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
let v17: u64 = rt::json::skip_ws(v0, *v1 + 1);
if v17 <= v0.len() as u64 && v0.len() as u64 - v17 >= 7 && load_u32_le(v0, v17) == 2003792418 && load_u32_le(v0, v17 + 3) == 975336311 {
{
*v1 = v17 + 7;
v11 = 4;
v8 = match <Vec<ComparisonRow> as rt::Json>::from_json_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
v10 = v10 | 16;
}
let v18: u64 = rt::json::skip_ws(v0, *v1);
if v18 < v0.len() as u64 && v0[v18 as usize] == 125 {
*v1 = v18 + 1;
v13 = true;
}
}
}
}
}
}
}
}
}
v11 = 5;
}
if !v13 {
{
let mut v14: bool = v10 == 0;
let mut v15: u64 = 0;
loop {
let v16: u64 = match match rt::json_derive_next_field(v0, v1, v14, b"\0\x08\0baseline\x16\x01fail_on_regression_pct\x0b\x02regressions\x06\x03failed\x04\x04rows", &mut v15) { Ok(v) => v, Err(e) => break 'try_15 Err(e) } {
None => break,
Some(v16) => {
v14 = false;
match v16 {
Some(v17) => v17,
None => {
match rt::json::skip_value_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_15 Err(e) };
continue;
},
}
},
};
let v17: u64 = 1u64 << v16;
if v10 & v17 != 0 {
v11 = v16;
break 'try_15 Err(rt::json_derive_bad_duplicate(v15));
}
v11 = v16;
match v16 {
0 => { v5 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match rt::json::get_str(v0, v1) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
}; },
1 => { v6 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <Option<f64> as rt::Json>::from_json_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
}; },
2 => { v7 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
}; },
3 => if {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <bool as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }
} {
v9 = v9 | 8;
},
4 => { v8 = match <Vec<ComparisonRow> as rt::Json>::from_json_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_15 Err(e) }; },
_ => {},
}
v10 = v10 | v17;
v11 = 5;
}
}
if v10 & 29 != 29 {
v11 = (29 ^ v10 & 29).trailing_zeros() as u64;
break 'try_15 Err(rt::json_derive_bad_missing(v3, b"\0\x03\0str\x03\x02u64\x04\x03bool\x03\x04Vec", v11));
}
}
Ok(())
} { v12 = Some(v13.clone()); }
match v12 {
Some(v13) => return Err(rt::json_derive_bad_in_slot(v13, b"\0\x08\0baseline\x16\x01fail_on_regression_pct\x0b\x02regressions\x06\x03failed\x04\x04rows", v11)),
None => {},
}
}
let v12: bool = v9 & 8 != 0;
Ok(ComparisonReport { baseline: v5, fail_on_regression_pct: v6, regressions: v7, failed: v12, rows: v8 })
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"baseline\":");
rt::Json::to_json(&self.baseline, v1, v2);
rt::json::put(v1, v2, ",\"fail_on_regression_pct\":");
rt::Json::to_json(&self.fail_on_regression_pct, v1, v2);
rt::json::put(v1, v2, ",\"regressions\":");
rt::Json::to_json(&self.regressions, v1, v2);
rt::json::put(v1, v2, ",\"failed\":");
rt::Json::to_json(&self.failed, v1, v2);
rt::json::put(v1, v2, ",\"rows\":");
rt::Json::to_json(&self.rows, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/types.blood:806 as
//     @derive(std.Eq, std.Show, std.Json)
//     pub struct SuiteReport {
//         schema: str,
//         version: str,
//         host: HostInfo,
//         config: ConfigSummary,
//         parity_checked: bool,
//         parity_ok: bool,
//         results: Vec<CommandReport>,
//         /// Present only when `--compare` named a baseline report.
//         comparison: Option<ComparisonReport>,
//         /// Fairness caveats attached via `--caveat` (always emitted so caveats travel with the receipt).
//         caveats: Vec<str> = [],
//         /// Minimum PMU counter residency percentage observed across live or ingested samples with `hw_time_enabled`/`hw_time_running`.
//         @std.Json(omit_empty: true) hw_mux_min_pct: Option<f64> = Option.None,
//         /// Worst PMU residency status observed across samples (`"unavailable"`, `"resident"`, or `"scaled"`).
//         hw_mux_status: HwMuxStatus = HwMuxStatus.Unavailable,
//         /// `"publishable"` when `max_load <= 0.5`, `--lock`, `runs >= 10`, and `--pin` all hold; else `"exploratory"`.
//         publication_tier: str = "exploratory",
//         /// Gates that caused `publication_tier` to be `"exploratory"` (empty when `"publishable"`).
//         tier_reasons: Vec<str> = [],
//         /// Suite-level diagnostic notes (e.g. elevated host load or unavailable `--hw` counters).
//         notes: Vec<str> = [],
//     }
impl rt::Json for SuiteReport {
fn absent() -> Result<SuiteReport, Bad> {
Ok(SuiteReport { schema: <Str as rt::Json>::absent()?, version: <Str as rt::Json>::absent()?, host: <HostInfo as rt::Json>::absent()?, config: <ConfigSummary as rt::Json>::absent()?, parity_checked: <bool as rt::Json>::absent()?, parity_ok: <bool as rt::Json>::absent()?, results: <Vec<CommandReport> as rt::Json>::absent()?, comparison: <Option<ComparisonReport> as rt::Json>::absent()?, publication_tier: Str::lit("exploratory"), caveats: Vec::new(), hw_mux_min_pct: None, hw_mux_status: HwMuxStatus::Unavailable, tier_reasons: Vec::new(), notes: Vec::new() })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<SuiteReport, Bad> {
<SuiteReport as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<SuiteReport, Bad> {
let v3: u64 = *v1;
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
let mut v10: Option<u64> = None;
let mut v11: Option<u64> = None;
let mut v12: Option<u64> = None;
let mut v13: Option<u64> = None;
let mut v14: Option<u64> = None;
let mut v15: Option<u64> = None;
let mut v16: Option<u64> = None;
let mut v17: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "SuiteReport")?;
let mut v18: bool = true;
let mut v19: u64 = 0;
loop {
let v20: u64 = match rt::json_derive_scan_next_field(v0, v1, v18, b"\x05\x01\0i\0\0\0\0\0\0\0\0\0\0\0P\0\0\0;\0\0\x000\0\0\0\t\0\0\0\0\0\0\0\0\0\0\0\x18\0D\0\0\0\0\0\n\x01\0\0\0\0\x12\0\0\0\x18\x01 \0Y\0x\0\x06\0schema\x07\x01version\x04\x02host\x06\x03config\x0e\x04parity_checked\t\x05parity_ok\x07\x06results\n\x07comparison\x07\x08caveats\x0e\thw_mux_min_pct\r\nhw_mux_status\x10\x0bpublication_tier\x0c\x0ctier_reasons\x05\rnotes", &mut v19)? {
None => break,
Some(v20) => {
v18 = false;
match v20 {
Some(v21) => v21,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v20 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "schema", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "version", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "host", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "config", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "parity_checked", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "parity_ok", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "results", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "comparison", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "caveats", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "hw_mux_min_pct", "a unique field", rt::json::Token::Str));
},
10 => if matches!(v14, None) {
v14 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "hw_mux_status", "a unique field", rt::json::Token::Str));
},
11 => if matches!(v15, None) {
v15 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "publication_tier", "a unique field", rt::json::Token::Str));
},
12 => if matches!(v16, None) {
v16 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "tier_reasons", "a unique field", rt::json::Token::Str));
},
13 => if matches!(v17, None) {
v17 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v19, "notes", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v18: u64 = *v1;
let v19: Str = match v4 {
Some(v19) => {
*v1 = v19;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v20| rt::json_derive_bad_in_field(v20, "schema"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "schema", "str", rt::json::Token::Missing)),
};
let v20: Str = match v5 {
Some(v20) => {
*v1 = v20;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v21| rt::json_derive_bad_in_field(v21, "version"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "version", "str", rt::json::Token::Missing)),
};
let v21: HostInfo = match v6 {
Some(v21) => {
*v1 = v21;
<HostInfo as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v22| rt::json_derive_bad_in_field(v22, "host"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "host", "HostInfo", rt::json::Token::Missing)),
};
let v22: ConfigSummary = match v7 {
Some(v22) => {
*v1 = v22;
<ConfigSummary as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v23| rt::json_derive_bad_in_field(v23, "config"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "config", "ConfigSummary", rt::json::Token::Missing)),
};
let v23: bool = match v8 {
Some(v23) => {
*v1 = v23;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "parity_checked"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "parity_checked", "bool", rt::json::Token::Missing)),
};
let v24: bool = match v9 {
Some(v24) => {
*v1 = v24;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v25| rt::json_derive_bad_in_field(v25, "parity_ok"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "parity_ok", "bool", rt::json::Token::Missing)),
};
let v25: Vec<CommandReport> = match v10 {
Some(v25) => {
*v1 = v25;
<Vec<CommandReport> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v26| rt::json_derive_bad_in_field(v26, "results"))?
},
_ => return Err(rt::json_derive_bad_field(v3, "results", "Vec", rt::json::Token::Missing)),
};
let v26: Option<ComparisonReport> = match v11 {
Some(v26) => {
*v1 = v26;
<Option<ComparisonReport> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v27| rt::json_derive_bad_in_field(v27, "comparison"))?
},
_ => None,
};
let v27: Str = match v15 {
Some(v27) => {
*v1 = v27;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v28| rt::json_derive_bad_in_field(v28, "publication_tier"))?
},
_ => Str::lit("exploratory"),
};
*v1 = v18;
let mut v28: SuiteReport = SuiteReport { schema: v19, version: v20, host: v21, config: v22, parity_checked: v23, parity_ok: v24, results: v25, comparison: v26, publication_tier: v27, caveats: Vec::new(), hw_mux_min_pct: None, hw_mux_status: HwMuxStatus::Unavailable, tier_reasons: Vec::new(), notes: Vec::new() };
match v12 {
Some(v29) => {
*v1 = v29;
v28.caveats = <Vec<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "caveats"))?;
},
_ => {},
}
match v13 {
Some(v29) => {
*v1 = v29;
v28.hw_mux_min_pct = <Option<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "hw_mux_min_pct"))?;
},
_ => {},
}
match v14 {
Some(v29) => {
*v1 = v29;
v28.hw_mux_status = <HwMuxStatus as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "hw_mux_status"))?;
},
_ => {},
}
match v16 {
Some(v29) => {
*v1 = v29;
v28.tier_reasons = <Vec<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "tier_reasons"))?;
},
_ => {},
}
match v17 {
Some(v29) => {
*v1 = v29;
v28.notes = <Vec<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v30| rt::json_derive_bad_in_field(v30, "notes"))?;
},
_ => {},
}
*v1 = v18;
Ok(v28)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{");
rt::json::put(v1, v2, "\"schema\":");
rt::Json::to_json(&self.schema, v1, v2);
rt::json::put(v1, v2, ",\"version\":");
rt::Json::to_json(&self.version, v1, v2);
rt::json::put(v1, v2, ",\"host\":");
rt::Json::to_json(&self.host, v1, v2);
rt::json::put(v1, v2, ",\"config\":");
rt::Json::to_json(&self.config, v1, v2);
rt::json::put(v1, v2, ",\"parity_checked\":");
rt::Json::to_json(&self.parity_checked, v1, v2);
rt::json::put(v1, v2, ",\"parity_ok\":");
rt::Json::to_json(&self.parity_ok, v1, v2);
rt::json::put(v1, v2, ",\"results\":");
rt::Json::to_json(&self.results, v1, v2);
rt::json::put(v1, v2, ",\"comparison\":");
rt::Json::to_json(&self.comparison, v1, v2);
rt::json::put(v1, v2, ",\"caveats\":");
rt::Json::to_json(&self.caveats, v1, v2);
if !matches!(self.hw_mux_min_pct, None) {
rt::json::put(v1, v2, ",\"hw_mux_min_pct\":");
rt::Json::to_json(&self.hw_mux_min_pct, v1, v2);
}
rt::json::put(v1, v2, ",\"hw_mux_status\":");
rt::Json::to_json(&self.hw_mux_status, v1, v2);
rt::json::put(v1, v2, ",\"publication_tier\":");
rt::Json::to_json(&self.publication_tier, v1, v2);
rt::json::put(v1, v2, ",\"tier_reasons\":");
rt::Json::to_json(&self.tier_reasons, v1, v2);
rt::json::put(v1, v2, ",\"notes\":");
rt::Json::to_json(&self.notes, v1, v2);
rt::json::put(v1, v2, "}");
}
}
