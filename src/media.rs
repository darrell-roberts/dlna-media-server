//! Build the media library.
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use crate::{
    AppState,
    types::{Kind, Node, NodeId, NodeStore},
};
use notify::{EventKind, RecursiveMode, Watcher};
use notify_debouncer_full::{DebounceEventResult, Debouncer, NoCache, new_debouncer};
use walkdir::{DirEntry, WalkDir};

/// Build the node store from the given path.
pub fn scan(root: &Path) -> NodeStore {
    let start = Instant::now();
    let mut node_store_builder = NodeStore::builder();

    node_store_builder.insert(Node {
        id: NodeId::root(),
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
        let node = match Node::new(&dir_entry) {
            Some(node) => node,
            None => continue,
        };

        node_store_builder.insert(node);
    }

    let store = node_store_builder.build();
    println!("NodeStore built in {}", friendly_duration(start.elapsed()));
    store
}

fn friendly_duration(duration: Duration) -> String {
    match (duration.as_secs(), duration.as_millis()) {
        (secs @ 60.., _) => format!("{} min", secs / 60),
        (secs @ 1..=59, _) => format!("{secs} s"),
        (0, ms @ 1..) => format!("{ms} ms"),
        (0, 0) => format!("{} µs", duration.as_micros()),
    }
}

impl Node {
    /// Create a new node from the directory entry.
    fn new(dir_entry: &DirEntry) -> Option<Self> {
        let parent = dir_entry.path().parent()?;
        if dir_entry.file_type().is_dir() {
            Some(Self::new_container(dir_entry, parent))
        } else if dir_entry.file_type().is_file() {
            Self::new_media(dir_entry, parent)
        } else {
            None
        }
    }

    /// Create a container node.
    fn new_container(dir_entry: &DirEntry, parent: &Path) -> Self {
        Node {
            id: NodeId::new(dir_entry.path()),
            path: dir_entry.path().to_path_buf(),
            parent_path: Some(parent.to_path_buf()),
            title: dir_entry.file_name().to_string_lossy().into_owned(),
            kind: Kind::empty_container(),
        }
    }

    /// Create a multi-media content item with its meta-data. Only valid
    /// media files are created based on their mime type.
    /// * audio
    /// * video
    /// * image
    fn new_media(dir_entry: &DirEntry, parent: &Path) -> Option<Self> {
        let mime = mime_guess::from_path(dir_entry.path())
            .first()
            .map(|m| m.to_string())?;

        if !(mime.starts_with("video/") || mime.starts_with("audio/") || mime.starts_with("image/"))
        {
            return None;
        }

        let file_size = dir_entry.metadata().ok()?.len();
        let path = dir_entry.path();

        Some(Node {
            id: NodeId::new(path),
            path: path.to_path_buf(),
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
