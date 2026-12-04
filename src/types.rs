//! Media types
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::{AppState, HTTP_PORT, util::esc};

/// Node kind.
#[derive(Debug)]
pub enum Kind {
    /// Holds other nodes.
    Container { children: Vec<PathBuf> },
    /// A media file
    Media { mime: String, size: u64 },
}

impl Kind {
    /// An empty container.
    pub fn empty_container() -> Self {
        Self::Container {
            children: Vec::new(),
        }
    }

    /// Media item.
    pub fn media(mime: String, size: u64) -> Self {
        Self::Media { mime, size }
    }
}

/// A node's index in `AppState::nodes` is its ContentDirectory object ID. Node 0 is the root.
#[derive(Debug)]
pub struct Node {
    /// Node id.
    pub id: usize,
    /// Node path.
    pub path: PathBuf,
    /// Parent path
    pub parent_path: Option<PathBuf>,
    /// Node title.
    pub title: String,
    /// Node kind.
    pub kind: Kind,
}

impl Node {
    pub fn as_didl_item(&self, state: &AppState) -> String {
        // let id = self.id.to_string();
        let parent_id = self
            .parent_path
            .as_ref()
            .and_then(|p| {
                state
                    .nodes
                    .read()
                    .unwrap()
                    .by_path(p)
                    .map(|node| node.id.to_string())
            })
            .unwrap_or("-1".to_string());

        match &self.kind {
            Kind::Container { children } => {
                format!(
                    include_str!("../xml_template/container.xml"),
                    id = self.id,
                    parent_id = parent_id,
                    count = children.len(),
                    title = esc(&self.title)
                )
            }
            Kind::Media { mime, size } => {
                let class = match mime.split('/').next() {
                    Some("video") => "object.item.videoItem",
                    Some("audio") => "object.item.audioItem.musicTrack",
                    _ => "object.item.imageItem.photo",
                };
                format!(
                    include_str!("../xml_template/item.xml"),
                    id = self.id,
                    parent_id = parent_id,
                    title = esc(&self.title),
                    class = class,
                    mime = mime,
                    size = size,
                    ip = state.ip,
                    port = HTTP_PORT
                )
            }
        }
    }
}

/// Hierarchy of folders and media files.
#[derive(Debug, Default)]
pub struct NodeStore {
    /// Flat listing of nodes.
    nodes: Vec<Node>,
    /// Maps path to index in `nodes`.
    path_node: HashMap<PathBuf, usize>,
    /// Maps assigned id to index in `nodes`.
    id_node: HashMap<usize, usize>,
}

/// Node store builder.
#[derive(Default)]
pub struct Builder {
    node_store: NodeStore,
}

impl Builder {
    /// Insert a node into the store.
    pub fn insert(&mut self, node: Node) {
        let id = node.id;
        let path = node.path.clone();
        let parent_path = node.parent_path.clone();

        self.node_store.nodes.push(node);
        let index = self.node_store.nodes.len() - 1;
        self.node_store.path_node.insert(path.clone(), index);
        self.node_store.id_node.insert(id, index);

        // Update children for parent container.
        if let Some(parent_path) = parent_path
            && let Some(parent) = self.by_path_mut(&parent_path)
        {
            match &mut parent.kind {
                Kind::Container { children } => {
                    children.push(path);
                }
                Kind::Media { .. } => {}
            }
        }
    }

    /// Look-up mutable node by path.
    fn by_path_mut(&mut self, path: &Path) -> Option<&mut Node> {
        let index = self.node_store.path_node.get(path)?;
        self.node_store.nodes.get_mut(*index)
    }

    /// Remove nodes that have empty containers.
    fn remove_empty(&mut self) {
        let nodes = &mut self.node_store.nodes;
        let total_nodes_before = nodes.len();
        // Remove empty folders
        nodes.retain(|node| match &node.kind {
            Kind::Container { children } => !children.is_empty() || node.id == 0,
            Kind::Media { .. } => true,
        });

        let all_paths = nodes
            .iter()
            .map(|node| node.path.to_owned())
            .collect::<HashSet<_>>();

        // Containers first then media files by title.
        let path_cmp = nodes
            .iter()
            .map(|node| match &node.kind {
                Kind::Container { .. } => (node.path.clone(), (true, node.title.to_lowercase())),
                Kind::Media { .. } => (node.path.clone(), (false, node.title.to_lowercase())),
            })
            .collect::<HashMap<_, _>>();

        // Remove references to empty folders that have been removed.
        for node in nodes.iter_mut() {
            match &mut node.kind {
                Kind::Container { children } => {
                    children.retain(|child| all_paths.contains(child));
                    children.sort_by(|a, b| {
                        let node_a_cmp = path_cmp.get(a);
                        let node_b_cmp = path_cmp.get(b);
                        node_a_cmp.cmp(&node_b_cmp)
                    });
                }
                Kind::Media { .. } => {}
            }
        }

        if total_nodes_before != nodes.len() {
            println!("Rebuilding; views for deleted nodes");
            // Rebuild view lookups
            self.node_store.path_node.clear();
            self.node_store.id_node.clear();

            for (index, node) in nodes.iter().enumerate() {
                self.node_store.path_node.insert(node.path.clone(), index);
                self.node_store.id_node.insert(node.id, index);
            }
        }
    }

    /// Build the NodeStore with filtered and sorted nodes.
    pub fn build(mut self) -> NodeStore {
        self.remove_empty();
        self.node_store
    }
}

impl NodeStore {
    /// Create a new node store builder.
    pub fn builder() -> Builder {
        Builder::default()
    }

    /// Look-up node by path.
    pub fn by_path(&self, path: &Path) -> Option<&Node> {
        let index = self.path_node.get(path)?;
        self.nodes.get(*index)
    }

    /// Look-up node by id.
    pub fn by_id(&self, id: usize) -> Option<&Node> {
        let index = self.id_node.get(&id)?;
        self.nodes.get(*index)
    }

    /// Length of node store
    pub fn len(&self) -> usize {
        self.nodes.len()
    }
}
