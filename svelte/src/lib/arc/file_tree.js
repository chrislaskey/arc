// Files by their paths, as a tree of folders, the way GitHub lists a
// pull request's files: folders before files, each sorted by name, and
// a folder whose only child is a folder drawn as one row ("src/lib").

/**
 * @template T
 * @typedef {{kind: "file", name: string, path: string, item: T}} FileTreeFile
 */

/**
 * @template T
 * @typedef {{kind: "folder", name: string, path: string, children: FileTreeNode<T>[]}} FileTreeFolder
 */

/**
 * @template T
 * @typedef {FileTreeFile<T> | FileTreeFolder<T>} FileTreeNode
 */

/**
 * The tree of the items, by the path each one gives.
 * @template T
 * @param {T[]} items
 * @param {(item: T) => string} pathOf
 * @returns {FileTreeNode<T>[]}
 */
export function fileTreeBuild(items, pathOf) {
  /** @type {FileTreeFolder<T>} */
  const root = { kind: "folder", name: "", path: "", children: [] };
  for (const item of items) {
    const parts = pathOf(item).split("/");
    let folder = root;
    for (const part of parts.slice(0, -1)) {
      const path = folder.path ? `${folder.path}/${part}` : part;
      let child = folder.children.find((node) => node.kind === "folder" && node.name === part);
      if (!child) {
        child = { kind: "folder", name: part, path, children: [] };
        folder.children.push(child);
      }
      folder = /** @type {FileTreeFolder<T>} */ (child);
    }
    folder.children.push({ kind: "file", name: parts[parts.length - 1], path: pathOf(item), item });
  }
  return sortedAndJoined(root.children);
}

/**
 * Folders first, then by name; a folder of one folder joined with it.
 * @template T
 * @param {FileTreeNode<T>[]} nodes
 * @returns {FileTreeNode<T>[]}
 */
function sortedAndJoined(nodes) {
  return nodes
    .map((node) => {
      if (node.kind === "file") return node;
      let folder = node;
      while (folder.children.length === 1 && folder.children[0].kind === "folder") {
        const only = folder.children[0];
        folder = { kind: "folder", name: `${folder.name}/${only.name}`, path: only.path, children: only.children };
      }
      return { ...folder, children: sortedAndJoined(folder.children) };
    })
    .sort((a, b) => (a.kind === b.kind ? a.name.localeCompare(b.name) : a.kind === "folder" ? -1 : 1));
}

/**
 * The tree's files in the order it draws them, top to bottom.
 * @template T
 * @param {FileTreeNode<T>[]} nodes
 * @returns {FileTreeFile<T>[]}
 */
export function fileTreeFiles(nodes) {
  return nodes.flatMap((node) => (node.kind === "file" ? [node] : fileTreeFiles(node.children)));
}

/**
 * The items in the folder or under it; all of them for "".
 * @template T
 * @param {T[]} items
 * @param {(item: T) => string} pathOf
 * @param {string} folder
 */
export function fileTreeItemsUnder(items, pathOf, folder) {
  return folder ? items.filter((item) => pathOf(item).startsWith(`${folder}/`)) : items;
}
