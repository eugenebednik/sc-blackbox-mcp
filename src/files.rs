// SPDX-FileCopyrightText: 2026 eugenebednik and contributors
// SPDX-License-Identifier: MIT

//! How the program makes and replaces the files that a caller names, and how it tells a
//! place on another computer.
//!
//! A path is checked once and used a moment later. In a folder that other accounts may
//! write to, somebody could put a link at the path in between. So:
//!
//! - a new file is made with [`create_new`], which refuses anything already at the path,
//!   a link too, and is then written through the handle it returned;
//! - a file is replaced with [`replace`]: a new file beside it, renamed over it at the
//!   end. A rename replaces a link and never the file behind it;
//! - a file made here is removed again only with [`remove_if_still_ours`].
//!
//! [`names_another_computer`] and [`on_another_computer`] are for paths that must stay on
//! this computer, such as capture files.

use std::{
    collections::hash_map::RandomState,
    fs::{self, File, OpenOptions},
    hash::{BuildHasher, Hasher},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Makes a new file at `path`, for reading and writing. Fails with
/// [`io::ErrorKind::AlreadyExists`] when anything is there already: a file, a folder or a
/// link, also a link that leads nowhere. It never follows a link.
pub fn create_new(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(path)
}

/// Replaces what is at `path` with what `write` writes, and returns the new file's size.
///
/// `write` writes into a new file in the same folder, with a name nobody can guess, made
/// with [`create_new`]. Only when it is written in full is it renamed to `path`. So a
/// failure leaves the old file as it was, and a link at `path` is replaced by the new file,
/// never followed. On macOS and Linux the new file keeps the permissions of the file it
/// replaces.
pub fn replace(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<u64> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let (temporary, mut file) = new_file_in(folder)?;
    #[cfg(unix)]
    keep_permissions(path, &file);
    let filled = fill(&mut file, write);
    drop(file);
    match filled.and_then(|size| fs::rename(&temporary, path).map(|()| size)) {
        Ok(size) => Ok(size),
        Err(error) => {
            // The name is this program's own and nobody else's: see `new_file_in`.
            let _ = fs::remove_file(&temporary);
            Err(error)
        }
    }
}

fn fill(file: &mut File, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<u64> {
    write(file)?;
    file.sync_all()?;
    Ok(file.metadata()?.len())
}

/// Gives the new file the permissions of the regular file it is about to replace, so that a
/// capture that only its owner could read stays that way.
#[cfg(unix)]
fn keep_permissions(path: &Path, new: &File) {
    if let Ok(old) = fs::symlink_metadata(path) {
        if old.file_type().is_file() {
            let _ = new.set_permissions(old.permissions());
        }
    }
}

/// A new file in `folder` with a name of its own: `.sc-blackbox-` and 16 hexadecimal
/// digits that come from the system's random numbers. Made with [`create_new`], so a file
/// or a link that is there already is never used: another name is tried.
fn new_file_in(folder: &Path) -> io::Result<(PathBuf, File)> {
    let mut last = None;
    for attempt in 0..8u64 {
        let path = folder.join(format!(".sc-blackbox-{:016x}.tmp", unguessable(attempt)));
        match create_new(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => last = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(last.unwrap_or_else(|| io::Error::from(io::ErrorKind::AlreadyExists)))
}

/// A number that another program cannot guess: the standard library seeds each
/// [`RandomState`] from the system's random numbers.
fn unguessable(attempt: u64) -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(attempt);
    hasher.write_u32(std::process::id());
    if let Ok(since) = SystemTime::now().duration_since(UNIX_EPOCH) {
        hasher.write_u128(since.as_nanos());
    }
    hasher.finish()
}

/// Whether `path` still names the file that `file` is open on: a regular file, and the
/// same one, not a link or another file put in its place.
///
/// On macOS and Linux the device and the file number are compared. On Windows the standard
/// library gives no file number, so the size and the time the file was made are compared.
pub fn still_names(path: &Path, file: &File) -> bool {
    let (Ok(ours), Ok(there)) = (file.metadata(), fs::symlink_metadata(path)) else {
        return false;
    };
    if !there.file_type().is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ours.dev() == there.dev() && ours.ino() == there.ino()
    }
    #[cfg(not(unix))]
    {
        ours.len() == there.len()
            && matches!((ours.created(), there.created()), (Ok(a), Ok(b)) if a == b)
    }
}

/// Removes the file at `path` that `file` was made for, but only while `path` still names
/// that file ([`still_names`]). Returns whether it was removed. A removal takes away a
/// name and never follows a link.
pub fn remove_if_still_ours(path: &Path, file: File) -> bool {
    let ours = still_names(path, &file);
    // Closed first: Windows does not remove a file that is open.
    drop(file);
    ours && fs::remove_file(path).is_ok()
}

/// Whether the text of a path starts with two slashes or backslashes, in any mix: `\\host\share`
/// and `//host/share` name a folder that another computer shares, and `\\?\`, `\\.\` and
/// `\\?\UNC\` are Windows device paths, which can lead there too. Decided on the text alone,
/// before anything looks at the path.
pub fn names_another_computer(text: &str) -> bool {
    let mut characters = text.chars();
    matches!(
        (characters.next(), characters.next()),
        (Some('/' | '\\'), Some('/' | '\\'))
    )
}

/// What holds `path`, a full path, when it is not on this computer: "a network drive" on
/// Windows, for example, or "a network file system (nfs)" on macOS and Linux. `None` when it
/// is on this computer, or when the system cannot say.
///
/// - On Windows, the drive of the path is asked for its type (`GetDriveTypeW`): a drive
///   that the system reports as remote is on another computer. Then each link on the way is
///   asked where it leads, without following it: see [`off_this_windows_computer`].
/// - On macOS and Linux, the nearest part of the path that exists (the path itself, or the
///   folder that would hold it) is asked for its file system (`statfs`). That names the
///   kind of file system and opens no file; for a file system mounted from the network,
///   the system may ask that computer for its size figures.
pub fn on_another_computer(path: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        drive::elsewhere(path).map(str::to_owned)
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        path.ancestors()
            .find_map(|part| match mount::network_file_system(part) {
                Ok(found) => Some(found),
                // Not there yet: the folder that would hold it decides.
                Err(error)
                    if matches!(error.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR)) =>
                {
                    None
                }
                // The system cannot say, for example because the folder may not be read. The
                // file is not opened here either, so leave it to the call that opens it.
                Err(_) => Some(None),
            })?
            .map(|name| format!("a network file system ({name})"))
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        let _ = path;
        None
    }
}

/// Of the file systems that are mounted from the network, the name of the one with this
/// type number on Linux (`f_type` of `statfs`), if it is one.
///
/// FUSE (0x65735546) is not among them: it carries local file systems too, so its number
/// cannot tell. Nor is 9P (0x01021997), which WSL uses for the drives of the same computer.
pub fn network_type_name(type_number: u32) -> Option<&'static str> {
    const NETWORK: [(u32, &str); 11] = [
        (0x0000_6969, "nfs"),
        (0x0000_517b, "smb"),
        (0xff53_4d42, "cifs"),
        (0xfe53_4d42, "smb2"),
        (0x5346_414f, "afs"),
        (0x6b41_4653, "afs"),
        (0x7375_7245, "coda"),
        (0x0000_564c, "ncp"),
        (0x00c3_6400, "ceph"),
        (0x0bd0_0bd0, "lustre"),
        (0x4750_4653, "gpfs"),
    ];
    NETWORK
        .iter()
        .find(|(number, _)| *number == type_number)
        .map(|(_, name)| *name)
}

/// Whether a file system that macOS describes with these flags (`f_flags` of `statfs`) and
/// this type name is mounted from the network: macOS marks every file system of this
/// computer as local (`MNT_LOCAL`). `autofs` is only the place where the system mounts
/// another file system when it is needed, and that one is asked in its turn.
pub fn mounted_from_the_network(flags: u32, type_name: &str) -> bool {
    /// `MNT_LOCAL` of macOS's `sys/mount.h`.
    const LOCAL: u32 = 0x0000_1000;
    flags & LOCAL == 0 && type_name != "autofs"
}

/// Whether Windows reports a drive of this type (`GetDriveTypeW`) as remote.
pub fn remote_drive_type(drive_type: u32) -> bool {
    /// `DRIVE_REMOTE` of Windows' `fileapi.h`.
    const DRIVE_REMOTE: u32 = 4;
    drive_type == DRIVE_REMOTE
}

/// Where a full Windows path leads when that is not on this computer, in words: on a network
/// drive, or through a link (a symbolic link or a junction) to a network drive or a folder
/// that another computer shares. `None` when it stays on this computer.
///
/// The path is followed part by part, from its drive on. `link_target` says where the link
/// at a path leads, or `None` when no link is there, and does not follow it. So the walk
/// ends before anything on another computer is looked at. `is_remote` says whether a drive
/// is a network drive. Everything else is decided on the text, on every system, so that the
/// tests need neither Windows nor a link.
pub fn off_this_windows_computer(
    path: &str,
    link_target: impl Fn(&str) -> Option<String>,
    is_remote: impl Fn(char) -> bool,
) -> Option<&'static str> {
    /// Windows itself follows no more than 63 links in one path.
    const MOST_LINKS: usize = 63;
    let mut path = path.to_owned();
    let mut place = "a network drive";
    for _ in 0..=MOST_LINKS {
        let Some((root, rest)) = root_on_this_computer(&path, &is_remote) else {
            return Some(place);
        };
        let mut parts: Vec<&str> = Vec::new();
        for part in rest.split('\\') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop();
                }
                name => parts.push(name),
            }
        }
        // The first link on the way, and where it leads.
        let (link, target) = (0..parts.len()).find_map(|index| {
            let part = format!("{root}{}", parts[..=index].join("\\"));
            Some((index, link_target(&part)?.replace('/', "\\")))
        })?;
        let full = target.starts_with(r"\\")
            || target.starts_with(r"\??\")
            || target.chars().nth(1) == Some(':');
        let starts_from = if full {
            String::new()
        } else if target.starts_with('\\') {
            root
        } else {
            format!("{root}{}\\", parts[..link].join("\\"))
        };
        path = format!("{starts_from}{target}\\{}", parts[link + 1..].join("\\"));
        place = "the network, because a link in the path leads there";
    }
    // Links that lead in a circle: Windows cannot open the path either.
    Some(place)
}

/// The root of a full Windows path, such as `C:\`, and the rest of the path, when the root is
/// a drive of this computer or one of its volumes (`\\?\Volume{...}\`, which a folder can be
/// the mount point of). `None` for a network drive, a folder that another computer shares,
/// and every device path that may lead to one.
fn root_on_this_computer(path: &str, is_remote: impl Fn(char) -> bool) -> Option<(String, String)> {
    let path = path.replace('/', "\\");
    let device = path
        .strip_prefix(r"\\?\")
        .or_else(|| path.strip_prefix(r"\??\"));
    let (root, rest) = device.unwrap_or(&path).split_once('\\')?;
    let mut letters = root.chars();
    match (letters.next(), letters.next(), letters.next()) {
        (Some(letter), Some(':'), None) if !is_remote(letter) => {
            Some((format!("{root}\\"), rest.to_owned()))
        }
        _ if device.is_some() && root.starts_with("Volume{") => {
            Some((format!(r"\\?\{root}\"), rest.to_owned()))
        }
        _ => None,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod mount {
    use std::{ffi::CString, io, mem::MaybeUninit, os::unix::ffi::OsStrExt, path::Path};

    /// The name of the network file system that holds `path`, `None` for one of this
    /// computer, or the system's error, such as `ENOENT` for a path that is not there.
    pub fn network_file_system(path: &Path) -> io::Result<Option<String>> {
        let info = statfs(path)?;
        #[cfg(target_os = "linux")]
        {
            // The type is a number of 32 bits, kept in a wider field.
            Ok(super::network_type_name(info.f_type as u32).map(str::to_owned))
        }
        #[cfg(target_os = "macos")]
        {
            let name: String = info
                .f_fstypename
                .iter()
                .take_while(|character| **character != 0)
                .map(|character| char::from(*character as u8))
                .collect();
            Ok(super::mounted_from_the_network(info.f_flags, &name).then_some(name))
        }
    }

    fn statfs(path: &Path) -> io::Result<libc::statfs> {
        let text = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let mut info = MaybeUninit::<libc::statfs>::uninit();
        // SAFETY: `text` is a NUL-terminated string that lives until the end of this block,
        // and `info` is room for one `statfs`. The system fills all of it when the call
        // returns 0, and only then is it read.
        unsafe {
            if libc::statfs(text.as_ptr(), info.as_mut_ptr()) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(info.assume_init())
        }
    }
}

#[cfg(windows)]
mod drive {
    //! Only Windows builds this part. CI builds it and runs its tests there.
    use std::path::Path;

    #[link(name = "kernel32", kind = "raw-dylib")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }

    /// Where `path` leads when that is not on this computer.
    pub fn elsewhere(path: &Path) -> Option<&'static str> {
        super::off_this_windows_computer(
            &path.to_string_lossy(),
            // Asks the link itself, and never opens what it leads to.
            |link| {
                let target = std::fs::read_link(link).ok()?;
                Some(target.to_string_lossy().into_owned())
            },
            remote,
        )
    }

    /// Whether the drive with this letter is one that Windows reports as remote.
    fn remote(letter: char) -> bool {
        let root: Vec<u16> = format!("{letter}:\\")
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `root` is a NUL-terminated UTF-16 string, such as `C:\`, that outlives
        // the call. The call only reads it.
        let drive_type = unsafe { GetDriveTypeW(root.as_ptr()) };
        super::remote_drive_type(drive_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_slashes_or_backslashes_name_another_computer() {
        for text in [
            r"\\host\share\flight.bin",
            "//host/share/flight.bin",
            r"\\?\C:\captures\flight.bin",
            r"\\.\pipe\flight.bin",
            r"\\?\UNC\host\share\flight.bin",
            r"/\host\share\flight.bin",
            r"\/host/share/flight.bin",
        ] {
            assert!(names_another_computer(text), "{text}");
        }
        for text in [
            "/home/me/captures/flight.bin",
            r"C:\captures\flight.bin",
            "C:/captures/flight.bin",
            r"\captures\flight.bin",
            "captures/flight.bin",
            "",
        ] {
            assert!(!names_another_computer(text), "{text}");
        }
    }

    #[test]
    fn the_file_systems_of_the_network_are_known_by_their_numbers_and_flags() {
        for (number, name) in [
            (0x6969, "nfs"),
            (0x517b, "smb"),
            (0xff53_4d42, "cifs"),
            (0xfe53_4d42, "smb2"),
            (0x00c3_6400, "ceph"),
        ] {
            assert_eq!(network_type_name(number), Some(name), "{number:#x}");
        }
        // ext4, btrfs, xfs, tmpfs, FUSE and 9P.
        for number in [
            0xef53,
            0x9123_683e,
            0x5846_5342,
            0x0102_1994,
            0x6573_5546,
            0x0102_1997,
        ] {
            assert_eq!(network_type_name(number), None, "{number:#x}");
        }

        assert!(mounted_from_the_network(0, "smbfs"));
        assert!(mounted_from_the_network(0x0000_0001, "nfs"));
        assert!(!mounted_from_the_network(0x0000_1000, "apfs"));
        assert!(!mounted_from_the_network(0x0000_5080, "hfs"));
        assert!(!mounted_from_the_network(0, "autofs"));

        assert!(remote_drive_type(4));
        for local in [0, 1, 2, 3, 5, 6] {
            assert!(!remote_drive_type(local), "{local}");
        }
    }

    #[test]
    fn a_link_on_windows_that_leads_to_another_computer_is_seen_before_it_is_followed() {
        const NETWORK: Option<&str> = Some("the network, because a link in the path leads there");
        // Drive N: is a network drive. `links` says what is a link and where it leads.
        let look = |path: &str, links: &[(&str, &str)]| {
            off_this_windows_computer(
                path,
                |asked| {
                    // Nothing behind a link is asked about, and nothing on the network.
                    assert!(
                        !links
                            .iter()
                            .any(|(link, _)| asked.starts_with(&format!("{link}\\"))),
                        "{asked} is behind a link"
                    );
                    assert!(
                        asked.starts_with("C:\\")
                            || asked.starts_with("D:\\")
                            || asked.starts_with(r"\\?\Volume{"),
                        "{asked} is not on this computer"
                    );
                    links
                        .iter()
                        .find(|(link, _)| *link == asked)
                        .map(|(_, target)| (*target).to_owned())
                },
                |letter| letter == 'N',
            )
        };
        let file = r"C:\project\captures\flight.bin";

        // No link at all, on a drive of this computer and on a network drive.
        assert_eq!(look(file, &[]), None);
        assert_eq!(look("C:/project/captures/flight.bin", &[]), None);
        assert_eq!(
            look(r"N:\captures\flight.bin", &[]),
            Some("a network drive")
        );

        // A link to another computer, in each form that Windows gives.
        for target in [
            r"\\nas\share",
            "//nas/share",
            r"\\?\UNC\nas\share",
            r"\??\UNC\nas\share",
            r"\\.\UNC\nas\share",
            r"\\?\GLOBALROOT\Device\Mup\nas\share",
            r"N:\captures",
            r"\\?\N:\captures",
            "N:",
        ] {
            assert_eq!(
                look(file, &[(r"C:\project\captures", target)]),
                NETWORK,
                "{target}"
            );
            // The file itself may be the link, or the first folder.
            assert_eq!(look(file, &[(file, target)]), NETWORK, "{target}");
            assert_eq!(look(file, &[(r"C:\project", target)]), NETWORK, "{target}");
        }

        // A link that stays on this computer.
        for target in [
            r"D:\captures",
            r"\\?\D:\captures",
            r"\??\D:\captures\",
            r"\\?\Volume{00000000-0000-0000-0000-000000000000}\",
            r"\elsewhere",
            "elsewhere",
            r"..\..\..\elsewhere",
        ] {
            assert_eq!(
                look(file, &[(r"C:\project\captures", target)]),
                None,
                "{target}"
            );
        }

        // One link leads to the next, and that one to another computer.
        for (first, second) in [
            (r"D:\captures", r"D:\captures"),
            (r"\elsewhere", r"C:\elsewhere"),
            ("elsewhere", r"C:\project\elsewhere"),
            (r"..\elsewhere\.", r"C:\elsewhere"),
            (r"D:\captures", r"D:\captures\flight.bin"),
        ] {
            let links = [(r"C:\project\captures", first), (second, r"\\nas\share")];
            assert_eq!(look(file, &links), NETWORK, "{first}");
        }

        // Links in a circle end too.
        let circle = [(r"C:\project\captures", r"C:\project\captures")];
        assert_eq!(look(file, &circle), NETWORK);
    }

    #[test]
    fn a_folder_of_this_computer_is_on_this_computer() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        assert_eq!(on_another_computer(folder.path()), None);
        assert_eq!(
            on_another_computer(&folder.path().join("not-there").join("flight.bin")),
            None
        );
    }

    #[test]
    fn a_new_file_never_goes_where_something_is() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("flight.bin");
        create_new(&path).expect("made");
        let again = create_new(&path).expect_err("there already");
        assert_eq!(again.kind(), io::ErrorKind::AlreadyExists);
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_is_not_made_through_a_link_that_leads_nowhere() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let elsewhere = folder.path().join("elsewhere.txt");
        let link = folder.path().join("flight.bin");
        std::os::unix::fs::symlink(&elsewhere, &link).expect("a link");
        let refused = create_new(&link).expect_err("a link is something");
        assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
        assert!(!elsewhere.exists(), "nothing was made where the link leads");
    }

    #[cfg(unix)]
    #[test]
    fn a_replacement_replaces_a_link_and_never_the_file_behind_it() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let victim = folder.path().join("victim.txt");
        fs::write(&victim, b"the person's own file").expect("written");
        let link = folder.path().join("flight.bin");
        std::os::unix::fs::symlink(&victim, &link).expect("a link");

        let size =
            replace(&link, |file| io::Write::write_all(file, b"a capture")).expect("replaced");
        assert_eq!(size, 9);
        assert_eq!(fs::read(&victim).expect("read"), b"the person's own file");
        let now = fs::symlink_metadata(&link).expect("there");
        assert!(now.file_type().is_file(), "the link itself was replaced");
        assert_eq!(fs::read(&link).expect("read"), b"a capture");
        assert_eq!(
            fs::read_dir(folder.path()).expect("listed").count(),
            2,
            "no temporary file is left"
        );
    }

    #[test]
    fn a_failed_replacement_keeps_the_old_file_and_leaves_nothing_behind() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("flight.bin");
        fs::write(&path, b"the old capture").expect("written");
        let failed = replace(&path, |_| Err(io::Error::other("made-up failure")))
            .expect_err("the write failed");
        assert_eq!(failed.to_string(), "made-up failure");
        assert_eq!(fs::read(&path).expect("read"), b"the old capture");
        assert_eq!(fs::read_dir(folder.path()).expect("listed").count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_replacement_keeps_the_permissions_of_the_old_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("flight.bin");
        fs::write(&path, b"old").expect("written");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("set");
        replace(&path, |file| io::Write::write_all(file, b"new")).expect("replaced");
        let mode = fs::metadata(&path).expect("there").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn only_the_file_this_program_made_is_removed() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("flight.bin");
        let file = create_new(&path).expect("made");
        assert!(still_names(&path, &file));
        assert!(remove_if_still_ours(&path, file));
        assert!(!path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_put_in_the_place_of_ours_is_not_removed() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path().join("flight.bin");
        let file = create_new(&path).expect("made");

        // Another file takes the name while ours is open.
        let other = folder.path().join("other.bin");
        fs::write(&other, b"").expect("written");
        fs::rename(&other, &path).expect("renamed over ours");
        assert!(!still_names(&path, &file));
        assert!(!remove_if_still_ours(&path, file));
        assert!(path.exists(), "the other file is still there");

        // And a link in its place is neither ours nor followed.
        let file = {
            let again = folder.path().join("again.bin");
            let file = create_new(&again).expect("made");
            fs::remove_file(&again).expect("removed");
            std::os::unix::fs::symlink(&path, &again).expect("a link");
            (again, file)
        };
        assert!(!remove_if_still_ours(&file.0, file.1));
        assert!(path.exists(), "the file behind the link is still there");
    }
}
