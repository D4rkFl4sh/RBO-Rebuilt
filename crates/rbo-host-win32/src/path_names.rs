//! Group: bounded ANSI path-string operations; no filesystem effects or GUI.
//! Source wrapper46C820 delegates extension replacement to Windows SHLWAPI.
use rbo_runtime::{services::Reply,Result};

/// Pointers passed to Windows refer only to owned buffers. Guest output contains
/// just the resulting string; unrelated bytes after its NUL remain untouched.
pub(crate) fn rename_extension(address:u32,path:&[u8],extension:&[u8])->Result<Reply> {
    if path.len()>=260 || extension.len()>=260 || path.contains(&0) || extension.contains(&0) {
        return Err("PathRenameExtensionA inputs exceed bounded ANSI contract".into());
    }
    let mut buffer=[0u8;260];
    buffer[..path.len()].copy_from_slice(path);
    let before=buffer;
    let mut suffix=extension.to_vec();suffix.push(0);
    // SAFETY: writable MAX_PATH storage and an independently owned terminated
    // extension live for the whole synchronous call. No guest/native aliasing.
    let value=unsafe {windows_sys::Win32::UI::Shell::PathRenameExtensionA(buffer.as_mut_ptr(),suffix.as_ptr())};
    if value==0 {
        if buffer!=before {return Err("PathRenameExtensionA changed storage on failure; unsupported result".into());}
        return Ok(Reply::value(0));
    }
    let length=buffer.iter().position(|&b|b==0).ok_or("Unterminated PathRenameExtensionA result")?;
    Ok(Reply::with_bytes(value as u32,address,buffer[..=length].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rollback_ascii_rename_matches_native_path_semantics() {
        use rbo_runtime::services::rename_ascii_path_extension;
        let long = vec![b'x'; 259];
        let max_replace = [vec![b'x'; 255], b".old".to_vec()].concat();
        for (path, extension) in [
            (b"Data\\synthetic.dat".as_slice(), b".fob".as_slice()),
            (b"Data\\synthetic".as_slice(), b".dat".as_slice()),
            (b"Data.old\\synthetic".as_slice(), b".fob".as_slice()),
            (b"Data.old/synthetic".as_slice(), b".fob".as_slice()),
            (b"dir/name.a.b".as_slice(), b".dat".as_slice()),
            (b"foo.jpg bar".as_slice(), b".fob".as_slice()),
            (b"foo.bar ".as_slice(), b".fob".as_slice()),
            (b".foo".as_slice(), b".fob".as_slice()),
            (b"foo.".as_slice(), b".fob".as_slice()),
            (b"foo".as_slice(), b"fob".as_slice()),
            (b"".as_slice(), b".fob".as_slice()),
            (b"foo.jpg".as_slice(), b"".as_slice()),
            (long.as_slice(), b".dat".as_slice()),
            (max_replace.as_slice(), b".new".as_slice()),
        ] {
            let native = rename_extension(0x72000000, path, extension).unwrap();
            let rollback = rename_ascii_path_extension(0x72000000, path, extension).unwrap();
            assert_eq!(native.value, rollback.value, "{path:?} {extension:?}");
            assert_eq!(native.writes.len(), rollback.writes.len());
            for (expected, actual) in native.writes.iter().zip(&rollback.writes) {
                assert_eq!(expected.address, actual.address);
                assert_eq!(expected.bytes, actual.bytes);
            }
        }
        assert!(rename_ascii_path_extension(0, &[0x82, 0x5c], b".fob").is_err());
    }

    #[test]
    fn extension_replacement_uses_owned_buffers_without_files_or_windows() {
        for (path,extension,expected) in [
            (b"Data\\synthetic.dat".as_slice(),b".fob".as_slice(),b"Data\\synthetic.fob".as_slice()),
            (b"Data\\synthetic".as_slice(),b".dat".as_slice(),b"Data\\synthetic.dat".as_slice()),
            (b"Data.old\\synthetic".as_slice(),b".fob".as_slice(),b"Data.old\\synthetic.fob".as_slice()),
            (b"dir/name.a.b".as_slice(),b".dat".as_slice(),b"dir/name.a.dat".as_slice()),
            (&[0x82,0xa0,b'.',b'd',b'a',b't'],b".fob".as_slice(),&[0x82,0xa0,b'.',b'f',b'o',b'b']),
        ] {
            let reply=rename_extension(0x72000000,path,extension).unwrap();
            assert_ne!(reply.value,0);assert_eq!(reply.writes.len(),1);
            assert_eq!(reply.writes[0].address,0x72000000);
            assert_eq!(reply.writes[0].bytes,[expected,b"\0"].concat());
        }
        let path=[vec![b'x';255],b".old".to_vec()].concat();
        let reply=rename_extension(0,&path,b".new").unwrap();
        assert_ne!(reply.value,0);assert_eq!(reply.writes[0].bytes.len(),260);
        let reply=rename_extension(0,&vec![b'x';259],b".dat").unwrap();
        assert_eq!(reply.value,0);assert!(reply.writes.is_empty());
        assert!(rename_extension(0,b"a\0b",b".dat").is_err());
        assert!(rename_extension(0,b"a",b".dat\0bad").is_err());
        assert!(rename_extension(0,&vec![b'x';260],b".dat").is_err());
    }
}
