//! Group: typed wall-clock/calendar and codepage APIs used by the seed path.
//! SYSTEMTIME/TIME_ZONE_INFORMATION are serialized explicitly, never guest casts.
use rbo_runtime::{
    services::{Reply, Write},
    Request, Result,
};
use std::ptr;
use windows_sys::Win32::{
    Foundation::{GetLastError, SYSTEMTIME},
    Globalization::WideCharToMultiByte,
    System::{
        SystemInformation::{GetLocalTime, GetSystemTime},
        Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION},
    },
};
fn time_fields(value: &SYSTEMTIME) -> [u16; 8] {
    [
        value.wYear,
        value.wMonth,
        value.wDayOfWeek,
        value.wDay,
        value.wHour,
        value.wMinute,
        value.wSecond,
        value.wMilliseconds,
    ]
}

fn system_time(value: &SYSTEMTIME) -> Vec<u8> {
    time_fields(value).into_iter().flat_map(u16::to_le_bytes).collect()
}

pub(crate) fn online_calendar_origins() -> ([u16; 8], [u16; 8]) {
    let (mut local, mut utc) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        GetLocalTime(&mut local);
        GetSystemTime(&mut utc);
    }
    (time_fields(&local), time_fields(&utc))
}

/// Match the original CRT's branch at 00471492.
pub(crate) fn online_timezone_status() -> i32 {
    let mut value = TIME_ZONE_INFORMATION::default();
    match unsafe { GetTimeZoneInformation(&mut value) } {
        u32::MAX => -1,
        2 if value.DaylightDate.wMonth != 0 && value.DaylightBias != 0 => 1,
        _ => 0,
    }
}

fn timezone(value: &TIME_ZONE_INFORMATION) -> Vec<u8> {
    let mut bytes = value.Bias.to_le_bytes().to_vec();
    bytes.extend(value.StandardName.iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend(system_time(&value.StandardDate));
    bytes.extend(value.StandardBias.to_le_bytes());
    bytes.extend(value.DaylightName.iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend(system_time(&value.DaylightDate));
    bytes.extend(value.DaylightBias.to_le_bytes());
    bytes
}
pub(crate) fn invoke(request: &Request) -> Option<Result<Reply>> {
    Some(match request {
        Request::LocalTime { destination } | Request::SystemTime { destination } => {
            let mut value = SYSTEMTIME::default();
            // SAFETY: native stack SYSTEMTIME, correct layout and lifetime; no guest pointer.
            unsafe {
                if matches!(request, Request::LocalTime { .. }) {
                    GetLocalTime(&mut value);
                } else {
                    GetSystemTime(&mut value);
                }
            }
            Ok(Reply::with_bytes(0, *destination, system_time(&value)))
        }
        Request::TimeZoneInformation { destination } => {
            let mut value = TIME_ZONE_INFORMATION::default();
            // SAFETY: native output structure, contains only fixed-size values/arrays.
            let result = unsafe { GetTimeZoneInformation(&mut value) };
            let error = if result == u32::MAX {
                Some(unsafe { GetLastError() })
            } else {
                None
            };
            let mut reply = Reply::with_bytes(result, *destination, timezone(&value));
            reply.last_error = error;
            Ok(reply)
        }
        Request::EnvironmentLookup { key } => {
            // This is an explicit, bounded replacement for the observed CRT getenv
            // helper on the TZ-absent path. Present/non-TZ environments fail visibly.
            if key != "TZ" {
                Err("CRT environment lookup supports only TZ in this cut".into())
            } else if std::env::var_os("TZ").is_some() {
                Err("TZ environment branch requires additional CRT translation".into())
            } else {
                Ok(Reply::value(0))
            }
        }
        Request::WideCharToMultiByte {
            codepage,
            flags,
            input,
            destination,
            capacity,
            used_default,
        } => {
            if input.is_empty() || input.last() != Some(&0) || *capacity > 4096 {
                return Some(Err("Malformed bounded wide conversion".into()));
            }
            let mut bytes = vec![0u8; (*capacity).max(1) as usize];
            let mut used = 0i32;
            // SAFETY: bounded, owned native buffers. Guest destination is just a value.
            let n = unsafe {
                WideCharToMultiByte(
                    *codepage,
                    *flags,
                    input.as_ptr(),
                    -1,
                    if *capacity == 0 {
                        ptr::null_mut()
                    } else {
                        bytes.as_mut_ptr()
                    },
                    *capacity as i32,
                    ptr::null(),
                    if *used_default == 0 {
                        ptr::null_mut()
                    } else {
                        &mut used
                    },
                )
            };
            let mut reply = if n == 0 {
                Reply::failure(0, unsafe { GetLastError() })
            } else {
                Reply::value(n as u32)
            };
            if n > 0 && *capacity != 0 {
                bytes.truncate(n as usize);
                reply.writes.push(Write {
                    address: *destination,
                    bytes,
                });
            }
            if *used_default != 0 {
                reply.writes.push(Write {
                    address: *used_default,
                    bytes: used.to_le_bytes().to_vec(),
                });
            }
            Ok(reply)
        }
        _ => return None,
    })
}
