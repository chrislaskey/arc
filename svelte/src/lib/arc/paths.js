// Paths on the server's machine as the pages show them.

/**
 * The last folder of a path: a repository's name from its path.
 * @param {string} path
 */
export function folderNameOf(path) {
  return path.split("/").filter(Boolean).pop() ?? path;
}
