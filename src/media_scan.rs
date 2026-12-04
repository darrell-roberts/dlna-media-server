//! Build the media library.
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use crate::{
    AppState,
    types::{Kind, Node, NodeStore},
};
use notify::{EventKind, RecursiveMode, Watcher};
use notify_debouncer_full::{DebounceEventResult, Debouncer, NoCache, new_debouncer};
use walkdir::{DirEntry, WalkDir};

/// Build the node store from the given path.
pub fn scan(root: &Path) -> NodeStore {
    let mut id = 0;
    // Assign the current id and increment.
    let mut next_id = || {
        id += 1;
        id - 1
    };

    let mut node_store_builder = NodeStore::builder();

    node_store_builder.insert(Node {
        id: next_id(),
        path: root.to_owned(),
        parent_path: None,
        title: "Media".into(),
        kind: Kind::empty_container(),
    });

    for dir_entry in WalkDir::new(root)
        .min_depth(1)
        .sort_by_file_name()
        .into_iter()
        .filter_map(Result::ok)
    {
        let Some(parent) = dir_entry.path().parent() else {
            continue;
        };

        let node = if dir_entry.file_type().is_dir() {
            Node {
                id: next_id(),
                path: dir_entry.path().to_path_buf(),
                parent_path: Some(parent.to_path_buf()),
                title: dir_entry.file_name().to_string_lossy().into_owned(),
                kind: Kind::empty_container(),
            }
        } else if dir_entry.file_type().is_file() {
            match mk_media_node(&dir_entry, parent, &mut next_id) {
                Some(node) => node,
                None => continue,
            }
        } else {
            continue;
        };

        node_store_builder.insert(node);
    }

    node_store_builder.build()
}

/// Create a multi-media content item with its meta-data. Only valid
/// media files are created based on their mime type.
/// * audio
/// * video
/// * image
fn mk_media_node(
    dir_entry: &DirEntry,
    parent: &Path,
    next_id: &mut impl FnMut() -> usize,
) -> Option<Node> {
    let mime = mime_guess::from_path(dir_entry.path())
        .first()
        .map(|m| m.to_string())?;

    if !(mime.starts_with("video/") || mime.starts_with("audio/") || mime.starts_with("image/")) {
        return None;
    }

    let file_size = dir_entry.metadata().ok()?.len();

    Some(Node {
        id: next_id(),
        path: dir_entry.path().to_path_buf(),
        parent_path: Some(parent.to_path_buf()),
        title: dir_entry
            .path()
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        kind: Kind::media(mime, file_size),
    })
}

/// Watch for file changes under the shared media folder. Rebuild
/// the node store whenever a file CRUD event occurs.
pub fn watch(
    root: PathBuf,
    state: Arc<AppState>,
) -> anyhow::Result<Debouncer<impl Watcher, NoCache>> {
    let mut debouncer = new_debouncer(Duration::from_secs(2), None, {
        let root = root.clone();
        move |res: DebounceEventResult| match res {
            Ok(events) => {
                let file_changed = events.iter().any(|event| {
                    matches!(
                        event.kind,
                        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
                    )
                });
                if file_changed {
                    println!("Rebuilding node store after file changes");
                    let nodes = scan(&root);
                    let mut guard = state.nodes.write().unwrap();
                    *guard = nodes;
                }
            }
            Err(errors) => {
                eprintln!("File watcher encountered errors: {errors:?}");
            }
        }
    })?;

    debouncer.watch(&root, RecursiveMode::Recursive)?;

    Ok(debouncer)
}
