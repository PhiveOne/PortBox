//! Windows' own file dialogs, each on a thread, owned by PortBox's window.
use std::path::PathBuf;

pub enum Ask {
    Folder { title: String },
    File { title: String, kind: &'static str, exts: &'static [&'static str] },
    Save { title: String, name: String, kind: &'static str, exts: &'static [&'static str] },
}

#[cfg(windows)]
pub fn ask(frame: &eframe::Frame, q: Ask, then: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    let d = rfd::FileDialog::new().set_parent(frame);
    std::thread::spawn(move || {
        then(match q {
            Ask::Folder { title } => d.set_title(title).pick_folder(),
            Ask::File { title, kind, exts } => d.set_title(title).add_filter(kind, exts).pick_file(),
            Ask::Save { title, name, kind, exts } => d.set_title(title).set_file_name(name).add_filter(kind, exts).save_file(),
        })
    });
}
/// Elsewhere (only to try the window): the path PORTBOX_PICK holds.
#[cfg(not(windows))]
pub fn ask(_: &eframe::Frame, q: Ask, then: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    let _ = match q { Ask::Folder { title } | Ask::File { title, .. } | Ask::Save { title, .. } => title };
    then(std::env::var_os("PORTBOX_PICK").map(PathBuf::from));
}
