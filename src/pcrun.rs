//! Starting PC games, and shortcuts to games. A PC game may be a program, a batch file, a shortcut or an address file
//! (Steam's .url). Windows' job object tells what a launcher started, so a game counts as running until it has ended too.
use std::path::{Path, PathBuf};

/// What PC Ports takes, by its ending.
pub const PROGRAMS: [&str; 5] = ["exe", "lnk", "bat", "cmd", "url"];
pub fn ending(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn is_program(p: &Path) -> bool { p.is_file() && PROGRAMS.contains(&ending(p).as_str()) }

/// The address a .url file holds; one of a web page or a file is no game.
pub fn address(file: &Path) -> Result<String, String> {
    let text = String::from_utf8_lossy(&std::fs::read(file).map_err(|e| e.to_string())?).into_owned();
    let url = text.lines().find_map(|l| l.trim().strip_prefix("URL=").map(str::to_string)).unwrap_or_default();
    match url.split_once(':').map(|u| u.0.to_lowercase()) {
        Some(s) if !matches!(s.as_str(), "http" | "https" | "file" | "") => Ok(url),
        _ => Err(format!("{} is not a game's shortcut: it leads to a web page or a file.", file.display())),
    }
}

/// The folder a game's programs are in: its program's, or the one above where that is only a build or launcher folder.
pub fn root_of(exe: &Path) -> PathBuf {
    const INNER: [&str; 10] = ["bin", "bin64", "binaries", "win64", "win32", "x64", "x86", "release", "launcher", "system"];
    let mut d = exe.parent().unwrap_or(exe);
    while let (Some(n), Some(up)) = (d.file_name(), d.parent()) {
        if !INNER.contains(&n.to_string_lossy().to_lowercase().as_str()) || up.parent().is_none() { break }
        d = up;
    }
    d.to_path_buf()
}
/// Whether a program lies in that folder. Any other one a game leaves running (a store, a browser) is not the game.
pub fn inside(root: &Path, program: &Path) -> bool {
    let parts = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    root.parent().is_some() && parts(program).starts_with(&parts(root))
}

/// A game that was started. `wait` gives its exit code once it has ended; None: Windows gave nothing to wait for.
pub struct Started { pub pid: u32, run: imp::Run }
impl Started {
    /// `now` hears the number of the program that is the game, when a launcher hands over to another.
    pub fn wait(&mut self, now: &dyn Fn(u32)) -> i32 { self.run.wait(now) }
}
pub fn start(exe: &Path, args: &str) -> Result<Option<Started>, String> {
    let r = imp::start(exe, args);
    r.map(|r| r.map(|(pid, run)| Started { pid, run })).map_err(|e| format!("cannot start {}: {e}", exe.display()))
}
/// Writes a shortcut (.lnk) to `target`.
pub fn shortcut(at: &Path, target: &Path, args: &str, about: &str, icon: &Path) -> Result<(), String> { imp::shortcut(at, target, args, about, icon) }

/// A picture as an .ico of one 256-pixel image, whole, with nothing beside it.
pub fn write_icon(picture: &Path, to: &Path) -> Result<(), String> {
    use image::imageops::{self, FilterType};
    let err = |e: &dyn std::fmt::Display| e.to_string();
    let img = image::load_from_memory(&std::fs::read(picture).map_err(|e| err(&e))?).map_err(|e| err(&e))?.to_rgba8();
    let k = 256.0 / img.width().max(img.height()).max(1) as f32;
    let side = |n: u32| ((n as f32 * k).round() as u32).clamp(1, 256);
    let small = imageops::resize(&img, side(img.width()), side(img.height()), FilterType::Triangle);
    let mut sq = image::RgbaImage::new(256, 256);
    imageops::overlay(&mut sq, &small, (256 - small.width() as i64) / 2, (256 - small.height() as i64) / 2);
    let mut png = std::io::Cursor::new(Vec::new());
    sq.write_to(&mut png, image::ImageFormat::Png).map_err(|e| err(&e))?;
    let png = png.into_inner();
    // ICONDIR, one ICONDIRENTRY (0 stands for 256), then the PNG.
    let mut out = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
    out.extend((png.len() as u32).to_le_bytes());
    out.extend(22u32.to_le_bytes());
    out.extend(png);
    if let Some(d) = to.parent() { std::fs::create_dir_all(d).map_err(|e| err(&e))?; }
    std::fs::write(to, out).map_err(|e| err(&e))
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, IntoRawHandle, OwnedHandle, AsRawHandle};
    use std::os::windows::process::CommandExt;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{GetLastError, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicProcessIdList, QueryInformationJobObject};
    use windows_sys::Win32::System::Threading::*;
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    const NEEDS_ADMIN: i32 = 740;
    const DECLINED: u32 = 1223;
    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> { s.as_ref().encode_wide().chain([0]).collect() }

    /// COM on this thread, for as long as it is kept.
    struct Com(bool);
    impl Com { fn new() -> Com { Com(unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) } >= 0) } }
    impl Drop for Com { fn drop(&mut self) { if self.0 { unsafe { CoUninitialize() } } } }

    pub struct Run { process: OwnedHandle, job: Option<OwnedHandle>, root: PathBuf }
    fn h(o: &OwnedHandle) -> HANDLE { o.as_raw_handle() as HANDLE }
    fn own(h: HANDLE) -> Option<OwnedHandle> { (!h.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(h as _) }) }

    fn image_of(p: HANDLE) -> Option<PathBuf> {
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        (unsafe { QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n) } != 0).then(|| PathBuf::from(String::from_utf16_lossy(&b[..n as usize])))
    }
    fn code_of(p: HANDLE) -> i32 {
        let mut c = 0u32;
        unsafe { GetExitCodeProcess(p, &mut c); }
        c as i32
    }
    impl Run {
        /// Follows a process. A job object takes in all it starts; where Windows refuses one, only the process itself counts.
        fn new(process: OwnedHandle, root: PathBuf) -> Run {
            let job = own(unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) }).filter(|j| unsafe { AssignProcessToJobObject(h(j), h(&process)) } != 0);
            Run { process, job, root }
        }
        fn pids(&self) -> Vec<u32> {
            // JOBOBJECT_BASIC_PROCESS_ID_LIST with room for 255 programs: two counts, then the numbers.
            let Some(j) = &self.job else { return Vec::new() };
            let mut b = [0usize; 256];
            let ok = unsafe { QueryInformationJobObject(h(j), JobObjectBasicProcessIdList, b.as_mut_ptr() as *mut c_void, std::mem::size_of_val(&b) as u32, std::ptr::null_mut()) } != 0;
            if !ok { return Vec::new() }
            let n = (b[0] >> 32) & 0xFFFF_FFFF;
            b[1..].iter().take(n).map(|p| *p as u32).collect()
        }
        pub fn wait(&mut self, now: &dyn Fn(u32)) -> i32 {
            unsafe { WaitForSingleObject(h(&self.process), INFINITE); }
            let mut code = code_of(h(&self.process));
            // The program has ended; the game it started may not have.
            loop {
                let next = self.pids().into_iter().find_map(|pid| {
                    let p = own(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, pid) })?;
                    image_of(h(&p)).filter(|i| inside(&self.root, i)).map(|_| (pid, p))
                });
                let Some((pid, p)) = next else { return code };
                now(pid);
                if unsafe { WaitForSingleObject(h(&p), INFINITE) } != WAIT_OBJECT_0 { return code }
                code = code_of(h(&p));
            }
        }
    }

    pub fn start(exe: &Path, args: &str) -> Result<Option<(u32, Run)>, String> {
        let dir = exe.parent().unwrap_or(exe);
        match ending(exe).as_str() {
            "url" => { shell(exe, "", dir, "open").map(|_| None) }
            "lnk" => Ok(shell(exe, args, dir, "open")?.map(|p| {
                // What the shortcut led to tells the game's folder.
                let root = image_of(h(&p)).map_or(dir.to_path_buf(), |i| root_of(&i));
                (unsafe { GetProcessId(h(&p)) }, Run::new(p, root))
            })),
            _ => {
                let mut c = std::process::Command::new(exe);
                c.current_dir(dir);
                if !args.is_empty() { c.raw_arg(args); } // as typed, quotes and all
                match c.spawn() {
                    Ok(child) => { let pid = child.id(); Ok(Some((pid, Run::new(unsafe { OwnedHandle::from_raw_handle(child.into_raw_handle()) }, root_of(exe))))) }
                    Err(e) if e.raw_os_error() == Some(NEEDS_ADMIN) => Ok(shell(exe, args, dir, "runas")?.map(|p| (unsafe { GetProcessId(h(&p)) }, Run::new(p, root_of(exe))))),
                    Err(e) => Err(e.to_string()),
                }
            }
        }
    }
    /// Has Windows open a file as a double-click does; "runas" asks for administrator rights. None where it gives no process.
    fn shell(file: &Path, args: &str, dir: &Path, verb: &str) -> Result<Option<OwnedHandle>, String> {
        let _com = Com::new();
        let (f, a, d, v) = (wide(file), wide(args), wide(dir), wide(verb));
        let mut i: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        i.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        (i.lpVerb, i.lpFile, i.lpParameters, i.lpDirectory) = (v.as_ptr(), f.as_ptr(), a.as_ptr(), d.as_ptr());
        i.nShow = SW_SHOWNORMAL;
        if unsafe { ShellExecuteExW(&mut i) } == 0 {
            return Err(match unsafe { GetLastError() } {
                DECLINED => "it asks for administrator rights, which were not given".into(),
                e => std::io::Error::from_raw_os_error(e as i32).to_string(),
            });
        }
        Ok(own(i.hProcess))
    }

    /// Method `n` of a COM object, by its place in the interface.
    unsafe fn method(o: *mut c_void, n: usize) -> *const c_void { *(*(o as *const *const *const c_void)).add(n) }
    pub fn shortcut(at: &Path, target: &Path, args: &str, about: &str, icon: &Path) -> Result<(), String> {
        const SHELL_LINK: GUID = GUID::from_u128(0x00021401_0000_0000_c000_000000000046);
        const ISHELLLINKW: GUID = GUID::from_u128(0x000214f9_0000_0000_c000_000000000046);
        const IPERSISTFILE: GUID = GUID::from_u128(0x0000010b_0000_0000_c000_000000000046);
        type Text = unsafe extern "system" fn(*mut c_void, *const u16) -> i32;
        type Place = unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32;
        type Query = unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32;
        type Release = unsafe extern "system" fn(*mut c_void) -> u32;
        let _com = Com::new();
        let ok = |r: i32| if r < 0 { Err(format!("the shortcut could not be made (Windows' error {r:#x})")) } else { Ok(()) };
        unsafe {
            let mut link = std::ptr::null_mut();
            ok(CoCreateInstance(&SHELL_LINK, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &ISHELLLINKW, &mut link))?;
            let text = |n: usize, s: Vec<u16>| ok(std::mem::transmute::<_, Text>(method(link, n))(link, s.as_ptr()));
            // IShellLinkW: 7 SetDescription, 9 SetWorkingDirectory, 11 SetArguments, 17 SetIconLocation, 20 SetPath.
            let r = text(20, wide(target)).and_then(|_| text(11, wide(args))).and_then(|_| text(7, wide(about)))
                .and_then(|_| text(9, wide(target.parent().unwrap_or(target))))
                .and_then(|_| ok(std::mem::transmute::<_, Place>(method(link, 17))(link, wide(icon).as_ptr(), 0)))
                .and_then(|_| {
                    let mut file = std::ptr::null_mut();
                    ok(std::mem::transmute::<_, Query>(method(link, 0))(link, &IPERSISTFILE, &mut file))?;
                    // IPersistFile: 6 Save.
                    let r = ok(std::mem::transmute::<_, Place>(method(file, 6))(file, wide(at).as_ptr(), 1));
                    std::mem::transmute::<_, Release>(method(file, 2))(file);
                    r
                });
            std::mem::transmute::<_, Release>(method(link, 2))(link);
            r
        }
    }
}
#[cfg(not(windows))]
mod imp {
    use super::*;
    pub struct Run(std::process::Child);
    impl Run { pub fn wait(&mut self, _: &dyn Fn(u32)) -> i32 { self.0.wait().ok().and_then(|s| s.code()).unwrap_or(-1) } }
    pub fn start(exe: &Path, _: &str) -> Result<Option<(u32, Run)>, String> {
        std::process::Command::new(exe).current_dir(exe.parent().unwrap_or(exe)).spawn().map(|c| Some((c.id(), Run(c)))).map_err(|e| e.to_string())
    }
    pub fn shortcut(_: &Path, _: &Path, _: &str, _: &str, _: &Path) -> Result<(), String> { Err("Shortcuts need Windows.".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn what_belongs_to_a_game() {
        assert_eq!(root_of(Path::new(r"C:\G\Hades\x64\Hades.exe")), Path::new(r"C:\G\Hades"));
        assert_eq!(root_of(Path::new(r"C:\G\Doom\doom.exe")), Path::new(r"C:\G\Doom"));
        let root = Path::new(r"C:\G\Hades");
        assert!(inside(root, Path::new(r"c:\g\hades\bin\game.exe")));
        assert!(!inside(root, Path::new(r"C:\Steam\steam.exe")) && !inside(root, Path::new(r"C:\G\Hades 2\game.exe")));
        assert!(!inside(Path::new("C:\\"), Path::new(r"C:\Steam\steam.exe")), "a whole drive is no game's folder");
    }
    #[test]
    fn only_a_games_address_is_taken() {
        let f = std::env::temp_dir().join(format!("pb-url-{}.url", std::process::id()));
        fs::write(&f, "[InternetShortcut]\r\nURL=steam://rungameid/620\r\n").unwrap();
        assert_eq!(address(&f).unwrap(), "steam://rungameid/620");
        for bad in ["https://example.com", "file:///C:/x.exe", ""] {
            fs::write(&f, format!("[InternetShortcut]\r\nURL={bad}\r\n")).unwrap();
            assert!(address(&f).is_err(), "{bad}");
        }
        let _ = fs::remove_file(f);
    }

    /// A launcher that ends at once: the game it started, in its folder, still counts as running.
    #[cfg(windows)]
    #[test]
    fn a_launched_game_counts_until_it_ends() {
        let dir = std::env::temp_dir().join(format!("pb-launcher-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::copy(r"C:\Windows\System32\PING.EXE", dir.join("game.exe")).unwrap();
        fs::write(dir.join("launcher.bat"), "@start \"\" /b \"%~dp0game.exe\" -n 3 127.0.0.1 >nul\r\n@exit /b 0\r\n").unwrap();
        let t = std::time::Instant::now();
        let mut s = start(&dir.join("launcher.bat"), "").unwrap().unwrap();
        let first = s.pid;
        let heard = std::cell::Cell::new(0);
        assert_eq!(s.wait(&|p| heard.set(p)), 0);
        assert!(heard.get() != 0 && heard.get() != first, "the game is told apart from its launcher");
        assert!(t.elapsed().as_millis() > 1500, "{:?}", t.elapsed());
        let _ = fs::remove_dir_all(dir);
    }

    /// The shortcut made, read back by Windows itself.
    #[cfg(windows)]
    #[test]
    fn a_shortcut_leads_to_the_game() {
        let dir = std::env::temp_dir().join(format!("pb-lnk-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let pic = dir.join("p.png");
        image::RgbaImage::from_pixel(320, 224, image::Rgba([9, 8, 7, 255])).save(&pic).unwrap();
        let ico = dir.join("i.ico");
        write_icon(&pic, &ico).unwrap();
        let b = fs::read(&ico).unwrap();
        assert_eq!((&b[..6], &b[22..26]), (&[0, 0, 1, 0, 1, 0][..], &[0x89, b'P', b'N', b'G'][..]));
        let lnk = dir.join("Game.lnk");
        shortcut(&lnk, Path::new(r"C:\Windows\System32\cmd.exe"), "--play \"nes/Contra (USA)\"", "Contra", &ico).unwrap();
        let ps = format!("$l=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); $l.TargetPath+'|'+$l.Arguments+'|'+$l.IconLocation", lnk.display());
        let o = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ps]).output().unwrap();
        let s = String::from_utf8_lossy(&o.stdout).to_lowercase();
        assert!(s.contains("cmd.exe|--play \"nes/contra (usa)\"|") && s.contains("i.ico,0"), "{s}");
        let _ = fs::remove_dir_all(dir);
    }
}
