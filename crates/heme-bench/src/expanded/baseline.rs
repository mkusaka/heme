//! `apps/bbench/expanded/baseline.blood`.
use crate::*;

// Defined in apps/bbench/baseline.blood:11 as
//     @derive(std.Json, Copy)
//     pub struct BaselineStats {
//         median_s: f64 = 0.0,
//         mean_s: f64 = 0.0,
//         stddev_s: f64 = 0.0,
//         iqr_s: f64 = 0.0,
//         p95_s: f64 = 0.0,
//         cv_pct: f64 = 0.0,
//         runs: u64 = 0,
//     }
impl rt::Json for BaselineStats {
fn absent() -> Result<BaselineStats, Bad> {
Ok(BaselineStats { median_s: 0.0, mean_s: 0.0, stddev_s: 0.0, iqr_s: 0.0, p95_s: 0.0, cv_pct: 0.0, runs: 0 })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<BaselineStats, Bad> {
<BaselineStats as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<BaselineStats, Bad> {
let v3: u64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] > 32 {
*v1
} else {
rt::json::skip_ws(v0, *v1)
}
};
if v3 < v0.len() as u64 && v0[v3 as usize] == 123 && v2 < 128 {
*v1 = v3 + 1;
} else {
rt::json_derive_open_object(v0, v1, v2, "BaselineStats")?;
}
let v4: u64 = v2 + 1;
let mut v5: f64 = 0.0;
let mut v6: f64 = 0.0;
let mut v7: f64 = 0.0;
let mut v8: f64 = 0.0;
let mut v9: f64 = 0.0;
let mut v10: f64 = 0.0;
let mut v11: u64 = 0;
let mut v12: u64 = 0;
let mut v13: u64 = 7;
'try_1: {
let mut v14: bool = false;
{
{
let v15: u64 = rt::json::skip_ws(v0, *v1);
if v15 <= v0.len() as u64 && v0.len() as u64 - v15 >= 11 && load_u64_le(v0, v15) ^ 6876540786325155106 | load_u64_le(v0, v15 + 3) ^ 4189037457118947684 == 0 {
*v1 = v15 + 11;
v13 = 0;
v5 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
};
v12 = v12 | 1;
}
let v16: u64 = if v12 != 0 {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
rt::json::skip_ws(v0, *v1 + 1)
} else {
v0.len() as u64
}
} else {
v15
};
if v16 <= v0.len() as u64 && v0.len() as u64 - v16 >= 9 && load_u64_le(v0, v16) ^ 2482432747296353570 | load_u64_le(v0, v16 + 1) ^ 4189037457118946669 == 0 {
*v1 = v16 + 9;
v13 = 1;
v6 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
};
v12 = v12 | 2;
}
let v17: u64 = if v12 != 0 {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
rt::json::skip_ws(v0, *v1 + 1)
} else {
v0.len() as u64
}
} else {
v15
};
if v17 <= v0.len() as u64 && v0.len() as u64 - v17 >= 11 && load_u64_le(v0, v17) ^ 6878796962711499554 | load_u64_le(v0, v17 + 3) ^ 4189037457253426276 == 0 {
*v1 = v17 + 11;
v13 = 2;
v7 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
};
v12 = v12 | 4;
}
let v18: u64 = if v12 != 0 {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
rt::json::skip_ws(v0, *v1 + 1)
} else {
v0.len() as u64
}
} else {
v15
};
if v18 <= v0.len() as u64 && v0.len() as u64 - v18 >= 8 && load_u64_le(v0, v18) == 4189037457187105058 {
*v1 = v18 + 8;
v13 = 3;
v8 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
};
v12 = v12 | 8;
}
let v19: u64 = if v12 != 0 {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
rt::json::skip_ws(v0, *v1 + 1)
} else {
v0.len() as u64
}
} else {
v15
};
if v19 <= v0.len() as u64 && v0.len() as u64 - v19 >= 8 && load_u64_le(v0, v19) == 4189037456160026658 {
*v1 = v19 + 8;
v13 = 4;
v9 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
};
v12 = v12 | 16;
}
let v20: u64 = if v12 != 0 {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
rt::json::skip_ws(v0, *v1 + 1)
} else {
v0.len() as u64
}
} else {
v15
};
if v20 <= v0.len() as u64 && v0.len() as u64 - v20 >= 9 && load_u64_le(v0, v20) ^ 2482718628877067042 | load_u64_le(v0, v20 + 1) ^ 4189038573843871331 == 0 {
*v1 = v20 + 9;
v13 = 5;
v10 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
};
v12 = v12 | 32;
}
let v21: u64 = if v12 != 0 {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
rt::json::skip_ws(v0, *v1 + 1)
} else {
v0.len() as u64
}
} else {
v15
};
if v21 <= v0.len() as u64 && v0.len() as u64 - v21 >= 7 && load_u32_le(v0, v21) == 1853190690 && load_u32_le(v0, v21 + 3) == 975336302 {
*v1 = v21 + 7;
v13 = 6;
v11 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
};
v12 = v12 | 64;
}
let v22: u64 = rt::json::skip_ws(v0, *v1);
if v22 < v0.len() as u64 && v0[v22 as usize] == 125 {
*v1 = v22 + 1;
v14 = true;
}
}
v13 = 7;
}
if !v14 {
{
let mut v15: bool = v12 == 0;
let mut v16: u64 = 0;
loop {
let v17: u64 = match match rt::json_derive_next_field(v0, v1, v15, b"\x04\0\0\x0b\0$\0\x01\0\x13\x003\0\0\0\0\0\0\0\0\0+\0\0\0\x1d\0\0\0\0\0\0\0\x08\0median_s\x06\x01mean_s\x08\x02stddev_s\x05\x03iqr_s\x05\x04p95_s\x06\x05cv_pct\x04\x06runs", &mut v16) { Ok(v) => v, Err(e) => break 'try_1 Err(e) } {
None => break,
Some(v17) => {
v15 = false;
match v17 {
Some(v18) => v18,
None => {
match rt::json::skip_value_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
continue;
},
}
},
};
let v18: u64 = 1u64 << v17;
if v12 & v18 != 0 {
v13 = v17;
break 'try_1 Err(rt::json_derive_bad_duplicate(v16));
}
v13 = v17;
match v17 {
0 | 1 | 2 | 3 | 4 | 5 => {
let v19: f64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <f64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
};
match v17 {
0 => { v5 = v19; },
1 => { v6 = v19; },
2 => { v7 = v19; },
3 => { v8 = v19; },
4 => { v9 = v19; },
5 => { v10 = v19; },
_ => {},
}
},
6 => { v11 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
*v1 = *v1 + 1;
}
match <u64 as rt::Json>::from_json(v0, v1) { Ok(v) => v, Err(e) => break 'try_1 Err(e) }
}; },
_ => {},
}
v12 = v12 | v18;
v13 = 7;
}
}

}
Ok(())
}.map_err(|v14| rt::json_derive_bad_in_slot(v14, b"\x04\0\0\x0b\0$\0\x01\0\x13\x003\0\0\0\0\0\0\0\0\0+\0\0\0\x1d\0\0\0\0\0\0\0\x08\0median_s\x06\x01mean_s\x08\x02stddev_s\x05\x03iqr_s\x05\x04p95_s\x06\x05cv_pct\x04\x06runs", v13))?;
Ok(BaselineStats { median_s: v5, mean_s: v6, stddev_s: v7, iqr_s: v8, p95_s: v9, cv_pct: v10, runs: v11 })
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"median_s\":");
rt::Json::to_json(&self.median_s, v1, v2);
rt::json::put(v1, v2, ",\"mean_s\":");
rt::Json::to_json(&self.mean_s, v1, v2);
rt::json::put(v1, v2, ",\"stddev_s\":");
rt::Json::to_json(&self.stddev_s, v1, v2);
rt::json::put(v1, v2, ",\"iqr_s\":");
rt::Json::to_json(&self.iqr_s, v1, v2);
rt::json::put(v1, v2, ",\"p95_s\":");
rt::Json::to_json(&self.p95_s, v1, v2);
rt::json::put(v1, v2, ",\"cv_pct\":");
rt::Json::to_json(&self.cv_pct, v1, v2);
rt::json::put(v1, v2, ",\"runs\":");
rt::Json::to_json(&self.runs, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/baseline.blood:23 as
//     @derive(std.Json)
//     pub struct BaselineRow {
//         index: u64 = 0,
//         name: str = "",
//         is_baseline: bool = false,
//         disqualified: bool = false,
//         stats: BaselineStats = BaselineStats {},
//         samples_s: Vec<f64> = [],
//     }
impl rt::Json for BaselineRow {
fn absent() -> Result<BaselineRow, Bad> {
Ok(BaselineRow { index: 0, name: Str::new(), is_baseline: false, disqualified: false, stats: BaselineStats { median_s: 0.0, mean_s: 0.0, stddev_s: 0.0, iqr_s: 0.0, p95_s: 0.0, cv_pct: 0.0, runs: 0 }, samples_s: Vec::new() })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<BaselineRow, Bad> {
<BaselineRow as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<BaselineRow, Bad> {
let v3: u64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] > 32 {
*v1
} else {
rt::json::skip_ws(v0, *v1)
}
};
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
let mut v6: Option<u64> = None;
let mut v7: Option<u64> = None;
let mut v8: Option<u64> = None;
let mut v9: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "BaselineRow")?;
let mut v10: bool = true;
let mut v11: u64 = 0;
loop {
let v12: u64 = match rt::json_derive_scan_next_field(v0, v1, v10, b"\x04\x0e\0\0\0\x1b\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x000\0\0\0)\0\0\0\x08\0\x01\0\x05\0index\x04\x01name\x0b\x02is_baseline\x0c\x03disqualified\x05\x04stats\t\x05samples_s", &mut v11)? {
None => break,
Some(v12) => {
v10 = false;
match v12 {
Some(v13) => v13,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v12 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v11, "index", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v11, "name", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v11, "is_baseline", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v11, "disqualified", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v11, "stats", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v11, "samples_s", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v10: u64 = *v1;
let v11: u64 = match v4 {
Some(v11) => {
*v1 = v11;
<u64 as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v12| rt::json_derive_bad_in_field(v12, "index"))?
},
_ => 0,
};
let v12: Str = match v5 {
Some(v12) => {
*v1 = v12;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v13| rt::json_derive_bad_in_field(v13, "name"))?
},
_ => Str::new(),
};
let v13: bool = match v6 {
Some(v13) => {
*v1 = v13;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v14| rt::json_derive_bad_in_field(v14, "is_baseline"))?
},
_ => false,
};
let v14: bool = match v7 {
Some(v14) => {
*v1 = v14;
<bool as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v15| rt::json_derive_bad_in_field(v15, "disqualified"))?
},
_ => false,
};
*v1 = v10;
let mut v15: BaselineRow = BaselineRow { index: v11, name: v12, is_baseline: v13, disqualified: v14, stats: BaselineStats { median_s: 0.0, mean_s: 0.0, stddev_s: 0.0, iqr_s: 0.0, p95_s: 0.0, cv_pct: 0.0, runs: 0 }, samples_s: Vec::new() };
match v8 {
Some(v16) => {
*v1 = v16;
v15.stats = <BaselineStats as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v17| rt::json_derive_bad_in_field(v17, "stats"))?;
},
_ => {},
}
match v9 {
Some(v16) => {
*v1 = v16;
v15.samples_s = <Vec<f64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v17| rt::json_derive_bad_in_field(v17, "samples_s"))?;
},
_ => {},
}
*v1 = v10;
Ok(v15)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"index\":");
rt::Json::to_json(&self.index, v1, v2);
rt::json::put(v1, v2, ",\"name\":");
rt::Json::to_json(&self.name, v1, v2);
rt::json::put(v1, v2, ",\"is_baseline\":");
rt::Json::to_json(&self.is_baseline, v1, v2);
rt::json::put(v1, v2, ",\"disqualified\":");
rt::Json::to_json(&self.disqualified, v1, v2);
rt::json::put(v1, v2, ",\"stats\":");
rt::Json::to_json(&self.stats, v1, v2);
rt::json::put(v1, v2, ",\"samples_s\":");
rt::Json::to_json(&self.samples_s, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/baseline.blood:34 as
//     @derive(std.Json)
//     pub struct BaselineDoc {
//         schema: str = "",
//         results: Vec<BaselineRow> = [],
//     }
impl rt::Json for BaselineDoc {
fn absent() -> Result<BaselineDoc, Bad> {
Ok(BaselineDoc { schema: Str::new(), results: Vec::new() })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<BaselineDoc, Bad> {
<BaselineDoc as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<BaselineDoc, Bad> {
let v3: u64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] > 32 {
*v1
} else {
rt::json::skip_ws(v0, *v1)
}
};
let mut v4: Option<u64> = None;
let mut v5: Option<u64> = None;
{
rt::json_derive_open_object(v0, v1, v2, "BaselineDoc")?;
let mut v6: bool = true;
let mut v7: u64 = 0;
loop {
let v8: u64 = match rt::json_derive_scan_next_field(v0, v1, v6, b"\0\x06\0schema\x07\x01results", &mut v7)? {
None => break,
Some(v8) => {
v6 = false;
match v8 {
Some(v9) => v9,
None => {
rt::json::skip_value_at(v0, v1, v2 + 1)?;
continue;
},
}
},
};
match v8 {
0 => if matches!(v4, None) {
v4 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v7, "schema", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v7, "results", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v6: u64 = *v1;
let v7: Str = match v4 {
Some(v7) => {
*v1 = v7;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v8| rt::json_derive_bad_in_field(v8, "schema"))?
},
_ => Str::new(),
};
*v1 = v6;
let mut v8: BaselineDoc = BaselineDoc { schema: v7, results: Vec::new() };
match v5 {
Some(v9) => {
*v1 = v9;
v8.results = <Vec<BaselineRow> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v10| rt::json_derive_bad_in_field(v10, "results"))?;
},
_ => {},
}
*v1 = v6;
Ok(v8)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"schema\":");
rt::Json::to_json(&self.schema, v1, v2);
rt::json::put(v1, v2, ",\"results\":");
rt::Json::to_json(&self.results, v1, v2);
rt::json::put(v1, v2, "}");
}
}

// Defined in apps/bbench/baseline.blood:317 as
//     @derive(std.Json)
//     pub struct IngestLine {
//         name: str = "",
//         wall_ns: Option<u64> = Option.None,
//         round: Option<u64> = Option.None,
//         seq: Option<u64> = Option.None,
//         predecessor: Option<u64> = Option.None,
//         exit_code: Option<i32> = Option.None,
//         stdout_bytes: Option<u64> = Option.None,
//         digest: Option<str> = Option.None,
//         peak_rss_bytes: Option<u64> = Option.None,
//         instructions: Option<u64> = Option.None,
//         cycles: Option<u64> = Option.None,
//         branch_misses: Option<u64> = Option.None,
//         hw_time_enabled: Option<u64> = Option.None,
//         hw_time_running: Option<u64> = Option.None,
//         bytes: Option<u64> = Option.None,
//         coded_bytes: Option<u64> = Option.None,
//     }
impl rt::Json for IngestLine {
fn absent() -> Result<IngestLine, Bad> {
Ok(IngestLine { name: Str::new(), wall_ns: None, round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, instructions: None, cycles: None, branch_misses: None, hw_time_enabled: None, hw_time_running: None, bytes: None, coded_bytes: None })
}
fn from_json(v0: &[u8], v1: &mut u64) -> Result<IngestLine, Bad> {
<IngestLine as rt::Json>::from_json_at(v0, v1, 0)
}
fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<IngestLine, Bad> {
let v3: u64 = {
if *v1 < v0.len() as u64 && v0[*v1 as usize] > 32 {
*v1
} else {
rt::json::skip_ws(v0, *v1)
}
};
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
rt::json_derive_open_object(v0, v1, v2, "IngestLine")?;
let mut v20: bool = true;
let mut v21: u64 = 0;
loop {
let v22: u64 = match rt::json_derive_scan_next_field(v0, v1, v20, b"\x05\0\0\x17\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0p\0\x07\0\0\0\0\0h\0\x01\0)\0Z\0J\0!\x01(\x01\x7f\0\0\0\0\0\0\0\x1c\0\0\0\0\0\0\x004\0\x10\x01\x10\0B\0\x04\0name\x07\x01wall_ns\x05\x02round\x03\x03seq\x0b\x04predecessor\t\x05exit_code\x0c\x06stdout_bytes\x06\x07digest\x0e\x08peak_rss_bytes\x0c\tinstructions\x06\ncycles\r\x0bbranch_misses\x0f\x0chw_time_enabled\x0f\rhw_time_running\x05\x0ebytes\x0b\x0fcoded_bytes", &mut v21)? {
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
return Err(rt::json_derive_bad_field(v21, "name", "a unique field", rt::json::Token::Str));
},
1 => if matches!(v5, None) {
v5 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "wall_ns", "a unique field", rt::json::Token::Str));
},
2 => if matches!(v6, None) {
v6 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "round", "a unique field", rt::json::Token::Str));
},
3 => if matches!(v7, None) {
v7 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "seq", "a unique field", rt::json::Token::Str));
},
4 => if matches!(v8, None) {
v8 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "predecessor", "a unique field", rt::json::Token::Str));
},
5 => if matches!(v9, None) {
v9 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "exit_code", "a unique field", rt::json::Token::Str));
},
6 => if matches!(v10, None) {
v10 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "stdout_bytes", "a unique field", rt::json::Token::Str));
},
7 => if matches!(v11, None) {
v11 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "digest", "a unique field", rt::json::Token::Str));
},
8 => if matches!(v12, None) {
v12 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "peak_rss_bytes", "a unique field", rt::json::Token::Str));
},
9 => if matches!(v13, None) {
v13 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "instructions", "a unique field", rt::json::Token::Str));
},
10 => if matches!(v14, None) {
v14 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "cycles", "a unique field", rt::json::Token::Str));
},
11 => if matches!(v15, None) {
v15 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "branch_misses", "a unique field", rt::json::Token::Str));
},
12 => if matches!(v16, None) {
v16 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "hw_time_enabled", "a unique field", rt::json::Token::Str));
},
13 => if matches!(v17, None) {
v17 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "hw_time_running", "a unique field", rt::json::Token::Str));
},
14 => if matches!(v18, None) {
v18 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "bytes", "a unique field", rt::json::Token::Str));
},
15 => if matches!(v19, None) {
v19 = Some(*v1);
} else {
return Err(rt::json_derive_bad_field(v21, "coded_bytes", "a unique field", rt::json::Token::Str));
},
_ => {},
}
rt::json::skip_value_at(v0, v1, v2 + 1)?;
}
}
let v20: u64 = *v1;
let v21: Str = match v4 {
Some(v21) => {
*v1 = v21;
<Str as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v22| rt::json_derive_bad_in_field(v22, "name"))?
},
_ => Str::new(),
};
*v1 = v20;
let mut v22: IngestLine = IngestLine { name: v21, wall_ns: None, round: None, seq: None, predecessor: None, exit_code: None, stdout_bytes: None, digest: None, peak_rss_bytes: None, instructions: None, cycles: None, branch_misses: None, hw_time_enabled: None, hw_time_running: None, bytes: None, coded_bytes: None };
match v5 {
Some(v23) => {
*v1 = v23;
v22.wall_ns = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "wall_ns"))?;
},
_ => {},
}
match v6 {
Some(v23) => {
*v1 = v23;
v22.round = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "round"))?;
},
_ => {},
}
match v7 {
Some(v23) => {
*v1 = v23;
v22.seq = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "seq"))?;
},
_ => {},
}
match v8 {
Some(v23) => {
*v1 = v23;
v22.predecessor = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "predecessor"))?;
},
_ => {},
}
match v9 {
Some(v23) => {
*v1 = v23;
v22.exit_code = <Option<i32> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "exit_code"))?;
},
_ => {},
}
match v10 {
Some(v23) => {
*v1 = v23;
v22.stdout_bytes = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "stdout_bytes"))?;
},
_ => {},
}
match v11 {
Some(v23) => {
*v1 = v23;
v22.digest = <Option<Str> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "digest"))?;
},
_ => {},
}
match v12 {
Some(v23) => {
*v1 = v23;
v22.peak_rss_bytes = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "peak_rss_bytes"))?;
},
_ => {},
}
match v13 {
Some(v23) => {
*v1 = v23;
v22.instructions = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "instructions"))?;
},
_ => {},
}
match v14 {
Some(v23) => {
*v1 = v23;
v22.cycles = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "cycles"))?;
},
_ => {},
}
match v15 {
Some(v23) => {
*v1 = v23;
v22.branch_misses = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "branch_misses"))?;
},
_ => {},
}
match v16 {
Some(v23) => {
*v1 = v23;
v22.hw_time_enabled = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "hw_time_enabled"))?;
},
_ => {},
}
match v17 {
Some(v23) => {
*v1 = v23;
v22.hw_time_running = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "hw_time_running"))?;
},
_ => {},
}
match v18 {
Some(v23) => {
*v1 = v23;
v22.bytes = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "bytes"))?;
},
_ => {},
}
match v19 {
Some(v23) => {
*v1 = v23;
v22.coded_bytes = <Option<u64> as rt::Json>::from_json_at(v0, v1, v2 + 1).map_err(|v24| rt::json_derive_bad_in_field(v24, "coded_bytes"))?;
},
_ => {},
}
*v1 = v20;
Ok(v22)
}
fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
rt::json::put(v1, v2, "{\"name\":");
rt::Json::to_json(&self.name, v1, v2);
rt::json::put(v1, v2, ",\"wall_ns\":");
rt::Json::to_json(&self.wall_ns, v1, v2);
rt::json::put(v1, v2, ",\"round\":");
rt::Json::to_json(&self.round, v1, v2);
rt::json::put(v1, v2, ",\"seq\":");
rt::Json::to_json(&self.seq, v1, v2);
rt::json::put(v1, v2, ",\"predecessor\":");
rt::Json::to_json(&self.predecessor, v1, v2);
rt::json::put(v1, v2, ",\"exit_code\":");
rt::Json::to_json(&self.exit_code, v1, v2);
rt::json::put(v1, v2, ",\"stdout_bytes\":");
rt::Json::to_json(&self.stdout_bytes, v1, v2);
rt::json::put(v1, v2, ",\"digest\":");
rt::Json::to_json(&self.digest, v1, v2);
rt::json::put(v1, v2, ",\"peak_rss_bytes\":");
rt::Json::to_json(&self.peak_rss_bytes, v1, v2);
rt::json::put(v1, v2, ",\"instructions\":");
rt::Json::to_json(&self.instructions, v1, v2);
rt::json::put(v1, v2, ",\"cycles\":");
rt::Json::to_json(&self.cycles, v1, v2);
rt::json::put(v1, v2, ",\"branch_misses\":");
rt::Json::to_json(&self.branch_misses, v1, v2);
rt::json::put(v1, v2, ",\"hw_time_enabled\":");
rt::Json::to_json(&self.hw_time_enabled, v1, v2);
rt::json::put(v1, v2, ",\"hw_time_running\":");
rt::Json::to_json(&self.hw_time_running, v1, v2);
rt::json::put(v1, v2, ",\"bytes\":");
rt::Json::to_json(&self.bytes, v1, v2);
rt::json::put(v1, v2, ",\"coded_bytes\":");
rt::Json::to_json(&self.coded_bytes, v1, v2);
rt::json::put(v1, v2, "}");
}
}
