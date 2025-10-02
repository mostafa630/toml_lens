use anyhow::{Error, Result};
use cargo_metadata::{MetadataCommand, PackageId};
use std::collections::HashMap;

#[derive(Debug)]
pub struct CrateInfo {
    pub name: String,
    /// If this is a direct dependency, the version requirement declared in Cargo.toml
    pub declared_version: Option<String>,
    /// The actual resolved version Cargo chose (from `cargo metadata`)
    pub resolved_version: Option<String>,
    /// Whether this crate is a direct dependency of the root package
    pub direct: bool,
    /// simple hint (e.g. "normal", "dev", "build", or "transitive")
    pub dependency_type: String,
    pub path: String,
}

#[derive(Debug)]
pub struct Toml {
    pub crates: Vec<CrateInfo>,
}
impl Toml {
    pub fn new(toml_path: String) -> Result<Self> {
        let crates_res = Self::gather_crates(toml_path);
        match crates_res {
            Ok(crates) => Ok(Self { crates }),
            _ => Err(Error::msg("Faield to Create toml object")),
        }
    }
    pub fn gather_crates(toml_path: String) -> Result<Vec<CrateInfo>> {
        // This runs `cargo metadata` for the current project
        let metadata = MetadataCommand::new().manifest_path(toml_path).exec()?;

        //find the root package (the crate you run the tool inside)
        let root_pkg = metadata.root_package().ok_or_else(|| {
            anyhow::anyhow!("No root package found. Run this inside a crate workspace root.")
        })?;

        // map PackageId -> &Package for quick lookup
        let package_by_id: HashMap<PackageId, &cargo_metadata::Package> = metadata
            .packages
            .iter()
            .map(|p| (p.id.clone(), p))
            .collect();

        let resolve = metadata
            .resolve
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("`cargo metadata` returned no resolve graph"))?;

        // find the resolve node for the root package
        let root_node = resolve
            .nodes
            .iter()
            .find(|n| n.id == root_pkg.id)
            .ok_or_else(|| anyhow::anyhow!("root package not present in resolve nodes"))?;

        // // build a map of direct dependency name -> resolved package id
        let mut direct_name_to_pkgid: HashMap<String, PackageId> = HashMap::new();
        for node_dep in &root_node.deps {
            direct_name_to_pkgid.insert(node_dep.name.clone(), node_dep.pkg.clone());
        }

        // // gather all crates in the resolved graph into a Vec<CrateInfo>
        let mut out: Vec<CrateInfo> = Vec::new();
        for pkg in &metadata.packages {
            // skip the root package itself
            if pkg.name == root_pkg.name && pkg.version == root_pkg.version {
                continue;
            }

            // is this a direct dependency of the root? check map
            let direct = direct_name_to_pkgid.values().any(|id| id == &pkg.id);

            // if direct, try to find the declared version requirement in root_pkg.dependencies
            let declared_version = if direct {
                root_pkg
                    .dependencies
                    .iter()
                    .find(|d| d.name == pkg.name)
                    .map(|d| d.req.to_string())
            } else {
                None
            };

            // dependency type: if direct read kind, otherwise "transitive"
            let dep_type = if direct {
                root_pkg
                    .dependencies
                    .iter()
                    .find(|d| d.name == pkg.name)
                    .and_then(|d| Some(d.kind.clone()))
                    .map(|k| format!("{:?}", k))
                    .unwrap_or_else(|| "normal".into())
            } else {
                "transitive".into()
            };

            let dependency_path = dependency_path(&root_pkg.id, &pkg.id, resolve, &package_by_id);

            out.push(CrateInfo {
                name: pkg.name.clone(),
                declared_version,
                resolved_version: Some(pkg.version.to_string()),
                direct,
                dependency_type: dep_type,
                path: dependency_path,
            });
        }

        Ok(out)
    }
}

fn dependency_path(
    root_id: &PackageId,
    target_id: &PackageId,
    resolve: &cargo_metadata::Resolve,
    package_by_id: &HashMap<PackageId, &cargo_metadata::Package>,
) -> String {
    let root_pkg = package_by_id.get(root_id).unwrap();
    let mut path = vec![root_pkg.name.clone()];
    let mut visited = std::collections::HashSet::new();
    let path_vec = find_dependency_path(
        root_id,
        target_id,
        resolve,
        package_by_id,
        &mut path,
        &mut visited,
    );
    match path_vec {
        Some(path) => path.join("\\"),
        None => format!(""),
    }
}
fn find_dependency_path(
    current_id: &PackageId,
    target_id: &PackageId,
    resolve: &cargo_metadata::Resolve,
    package_by_id: &HashMap<PackageId, &cargo_metadata::Package>,
    path: &mut Vec<String>,
    visited: &mut std::collections::HashSet<PackageId>,
) -> Option<Vec<String>> {
    // Mark current node
    visited.insert(current_id.clone());

    if current_id == target_id {
        return Some(path.clone());
    }

    // Find node for current package
    let node = resolve.nodes.iter().find(|n| n.id == *current_id)?;
    for dep in &node.deps {
        if visited.contains(&dep.pkg) {
            continue;
        }
        if let Some(dep_pkg) = package_by_id.get(&dep.pkg) {
            path.push(dep_pkg.name.clone());
            if let Some(found) =
                find_dependency_path(&dep.pkg, target_id, resolve, package_by_id, path, visited)
            {
                return Some(found);
            }
            path.pop();
        }
    }
    None
}
