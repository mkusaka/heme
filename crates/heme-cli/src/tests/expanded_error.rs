//! `std/cli/expanded/error_tests.blood`.
#[allow(unused_imports)]
use crate::tests_error::*;
use crate::*;

// Defined in std/cli/error_tests.blood:374 as
//     @derive(std.Json)
//     pub struct Line {
//         kind: Option<str>,
//         cmd: Option<str>,
//         flag: Option<str>,
//         display: Option<str>,
//         suggestion: Option<str>,
//         value: Option<str>,
//         need: Option<u64>,
//         got: Option<u64>,
//     }
impl rt::Json for Line {
    fn absent() -> Result<Line, Bad> {
        Ok(Line {
            kind: <Option<Str> as rt::Json>::absent()?,
            cmd: <Option<Str> as rt::Json>::absent()?,
            flag: <Option<Str> as rt::Json>::absent()?,
            display: <Option<Str> as rt::Json>::absent()?,
            suggestion: <Option<Str> as rt::Json>::absent()?,
            value: <Option<Str> as rt::Json>::absent()?,
            need: <Option<u64> as rt::Json>::absent()?,
            got: <Option<u64> as rt::Json>::absent()?,
        })
    }
    fn from_json(v0: &[u8], v1: &mut u64) -> Result<Line, Bad> {
        <Line as rt::Json>::from_json_at(v0, v1, 0)
    }
    fn from_json_at(v0: &[u8], v1: &mut u64, v2: u64) -> Result<Line, Bad> {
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
                rt::json_derive_open_object(v0, v1, v2, "Line")?;
            }
        }
        let v4: u64 = v2 + 1;
        let mut v5: Option<Str> = None;
        let mut v6: Option<Str> = None;
        let mut v7: Option<Str> = None;
        let mut v8: Option<Str> = None;
        let mut v9: Option<Str> = None;
        let mut v10: Option<Str> = None;
        let mut v11: Option<u64> = None;
        let mut v12: Option<u64> = None;
        let mut v13: u64 = 0;
        let mut v14: u64 = 8;
        {
            let mut v15: Option<Bad> = None;
            if let Err(v16) = 'try_1: {
                let mut v16: bool = false;
                {
                    {
                        let v17: u64 = rt::json::skip_ws(v0, *v1);
                        if v17 <= v0.len() as u64
                            && v0.len() as u64 - v17 >= 7
                            && load_u32_le(v0, v17) == 1852402466
                            && load_u32_le(v0, v17 + 3) == 975332462
                        {
                            *v1 = v17 + 7;
                            v14 = 0;
                            v5 = {
                                if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                    *v1 = *v1 + 1;
                                }
                                match <Option<Str> as rt::Json>::from_json_at(v0, v1, v4) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }
                            };
                            v13 = v13 | 1;
                        }
                        let v18: u64 = if v13 != 0 {
                            if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
                                rt::json::skip_ws(v0, *v1 + 1)
                            } else {
                                v0.len() as u64
                            }
                        } else {
                            v17
                        };
                        if v18 <= v0.len() as u64
                            && v0.len() as u64 - v18 >= 6
                            && load_u32_le(v0, v18) == 1684890402
                            && load_u32_le(v0, v18 + 2) == 975332461
                        {
                            *v1 = v18 + 6;
                            v14 = 1;
                            v6 = {
                                if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                    *v1 = *v1 + 1;
                                }
                                match <Option<Str> as rt::Json>::from_json_at(v0, v1, v4) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }
                            };
                            v13 = v13 | 2;
                        }
                        let v19: u64 = if v13 != 0 {
                            if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
                                rt::json::skip_ws(v0, *v1 + 1)
                            } else {
                                v0.len() as u64
                            }
                        } else {
                            v17
                        };
                        if v19 <= v0.len() as u64
                            && v0.len() as u64 - v19 >= 7
                            && load_u32_le(v0, v19) == 1634493986
                            && load_u32_le(v0, v19 + 3) == 975333217
                        {
                            *v1 = v19 + 7;
                            v14 = 2;
                            v7 = {
                                if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                    *v1 = *v1 + 1;
                                }
                                match <Option<Str> as rt::Json>::from_json_at(v0, v1, v4) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }
                            };
                            v13 = v13 | 4;
                        }
                        let v20: u64 = if v13 != 0 {
                            if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
                                rt::json::skip_ws(v0, *v1 + 1)
                            } else {
                                v0.len() as u64
                            }
                        } else {
                            v17
                        };
                        if v20 <= v0.len() as u64
                            && v0.len() as u64 - v20 >= 10
                            && load_u64_le(v0, v20) ^ 8746391181558637602
                                | load_u64_le(v0, v20 + 2) ^ 4189044062746080105
                                == 0
                        {
                            *v1 = v20 + 10;
                            v14 = 3;
                            v8 = {
                                if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                    *v1 = *v1 + 1;
                                }
                                match <Option<Str> as rt::Json>::from_json_at(v0, v1, v4) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }
                            };
                            v13 = v13 | 8;
                        }
                        let v21: u64 = if v13 != 0 {
                            if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
                                rt::json::skip_ws(v0, *v1 + 1)
                            } else {
                                v0.len() as u64
                            }
                        } else {
                            v17
                        };
                        if v21 <= v0.len() as u64
                            && v0.len() as u64 - v21 >= 13
                            && load_u64_le(v0, v21) ^ 8391162025513153314
                                | load_u64_le(v0, v21 + 5) ^ 4189032028197647205
                                == 0
                        {
                            *v1 = v21 + 13;
                            v14 = 4;
                            v9 = {
                                if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                    *v1 = *v1 + 1;
                                }
                                match <Option<Str> as rt::Json>::from_json_at(v0, v1, v4) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }
                            };
                            v13 = v13 | 16;
                        }
                        let v22: u64 = if v13 != 0 {
                            if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
                                rt::json::skip_ws(v0, *v1 + 1)
                            } else {
                                v0.len() as u64
                            }
                        } else {
                            v17
                        };
                        if v22 <= v0.len() as u64
                            && v0.len() as u64 - v22 >= 8
                            && load_u64_le(v0, v22) == 4189022158411888162
                        {
                            *v1 = v22 + 8;
                            v14 = 5;
                            v10 = {
                                if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                    *v1 = *v1 + 1;
                                }
                                match <Option<Str> as rt::Json>::from_json_at(v0, v1, v4) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }
                            };
                            v13 = v13 | 32;
                        }
                        let v23: u64 = if v13 != 0 {
                            if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
                                rt::json::skip_ws(v0, *v1 + 1)
                            } else {
                                v0.len() as u64
                            }
                        } else {
                            v17
                        };
                        if v23 <= v0.len() as u64
                            && v0.len() as u64 - v23 >= 7
                            && load_u32_le(v0, v23) == 1701146146
                            && load_u32_le(v0, v23 + 3) == 975332453
                        {
                            *v1 = v23 + 7;
                            v14 = 6;
                            v11 = {
                                if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                    *v1 = *v1 + 1;
                                }
                                match <Option<u64> as rt::Json>::from_json_at(v0, v1, v4) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }
                            };
                            v13 = v13 | 64;
                        }
                        let v24: u64 = if v13 != 0 {
                            if *v1 < v0.len() as u64 && v0[*v1 as usize] == 44 {
                                rt::json::skip_ws(v0, *v1 + 1)
                            } else {
                                v0.len() as u64
                            }
                        } else {
                            v17
                        };
                        if v24 <= v0.len() as u64
                            && v0.len() as u64 - v24 >= 6
                            && load_u32_le(v0, v24) == 1953457954
                            && load_u32_le(v0, v24 + 2) == 975336559
                        {
                            *v1 = v24 + 6;
                            v14 = 7;
                            v12 = {
                                if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                    *v1 = *v1 + 1;
                                }
                                match <Option<u64> as rt::Json>::from_json_at(v0, v1, v4) {
                                    Ok(v) => v,
                                    Err(e) => break 'try_1 Err(e),
                                }
                            };
                            v13 = v13 | 128;
                        }
                        let v25: u64 = rt::json::skip_ws(v0, *v1);
                        if v25 < v0.len() as u64 && v0[v25 as usize] == 125 {
                            *v1 = v25 + 1;
                            v16 = true;
                        }
                    }
                    v14 = 8;
                }
                if !v16 {
                    {
                        let mut v17: bool = v13 == 0;
                        let mut v18: u64 = 0;
                        loop {
                            let v19: u64 = match match rt::json_derive_next_field(v0, v1, v17, b"\x04\x1b\0\x07\0\0\0\0\0\0\0\0\0\x0c\0.\0\0\0\0\0\0\0\0\0\x12\x004\0\x01\0'\0\x04\0kind\x03\x01cmd\x04\x02flag\x07\x03display\n\x04suggestion\x05\x05value\x04\x06need\x03\x07got", &mut v18) { Ok(v) => v, Err(e) => break 'try_1 Err(e) } {
None => break,
Some(v19) => {
v17 = false;
match v19 {
Some(v20) => v20,
None => {
match rt::json::skip_value_at(v0, v1, v4) { Ok(v) => v, Err(e) => break 'try_1 Err(e) };
continue;
},
}
},
};
                            let v20: u64 = 1u64 << v19;
                            if v13 & v20 != 0 {
                                v14 = v19;
                                break 'try_1 Err(rt::json_derive_bad_duplicate(v18));
                            }
                            v14 = v19;
                            match v19 {
                                0 | 1 | 2 | 3 | 4 | 5 => {
                                    let v21: Option<Str> = {
                                        if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                            *v1 = *v1 + 1;
                                        }
                                        match <Option<Str> as rt::Json>::from_json_at(v0, v1, v4) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_1 Err(e),
                                        }
                                    };
                                    match v19 {
                                        0 => {
                                            v5 = v21;
                                        }
                                        1 => {
                                            v6 = v21;
                                        }
                                        2 => {
                                            v7 = v21;
                                        }
                                        3 => {
                                            v8 = v21;
                                        }
                                        4 => {
                                            v9 = v21;
                                        }
                                        5 => {
                                            v10 = v21;
                                        }
                                        _ => {}
                                    }
                                }
                                6 | 7 => {
                                    let v21: Option<u64> = {
                                        if *v1 < v0.len() as u64 && v0[*v1 as usize] == 32 {
                                            *v1 = *v1 + 1;
                                        }
                                        match <Option<u64> as rt::Json>::from_json_at(v0, v1, v4) {
                                            Ok(v) => v,
                                            Err(e) => break 'try_1 Err(e),
                                        }
                                    };
                                    match v19 {
                                        6 => {
                                            v11 = v21;
                                        }
                                        7 => {
                                            v12 = v21;
                                        }
                                        _ => {}
                                    }
                                }
                                _ => {}
                            }
                            v13 = v13 | v20;
                            v14 = 8;
                        }
                    }
                }
                Ok(())
            } {
                v15 = Some(v16.clone());
            }
            match v15 {
Some(v16) => return Err(rt::json_derive_bad_in_slot(v16, b"\x04\x1b\0\x07\0\0\0\0\0\0\0\0\0\x0c\0.\0\0\0\0\0\0\0\0\0\x12\x004\0\x01\0'\0\x04\0kind\x03\x01cmd\x04\x02flag\x07\x03display\n\x04suggestion\x05\x05value\x04\x06need\x03\x07got", v14)),
None => {},
}
        }
        Ok(Line {
            kind: v5,
            cmd: v6,
            flag: v7,
            display: v8,
            suggestion: v9,
            value: v10,
            need: v11,
            got: v12,
        })
    }
    fn to_json(&self, v1: &mut [u8], v2: &mut u64) {
        rt::json::put(v1, v2, "{\"kind\":");
        rt::Json::to_json(&self.kind, v1, v2);
        rt::json::put(v1, v2, ",\"cmd\":");
        rt::Json::to_json(&self.cmd, v1, v2);
        rt::json::put(v1, v2, ",\"flag\":");
        rt::Json::to_json(&self.flag, v1, v2);
        rt::json::put(v1, v2, ",\"display\":");
        rt::Json::to_json(&self.display, v1, v2);
        rt::json::put(v1, v2, ",\"suggestion\":");
        rt::Json::to_json(&self.suggestion, v1, v2);
        rt::json::put(v1, v2, ",\"value\":");
        rt::Json::to_json(&self.value, v1, v2);
        rt::json::put(v1, v2, ",\"need\":");
        rt::Json::to_json(&self.need, v1, v2);
        rt::json::put(v1, v2, ",\"got\":");
        rt::Json::to_json(&self.got, v1, v2);
        rt::json::put(v1, v2, "}");
    }
}
