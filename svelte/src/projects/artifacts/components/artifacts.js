// What the Artifacts pages show of a file: its icon and kind by name,
// its name and folder, and its address under the project's link, see
// core/src/app/artifacts_links.rs.
import { t } from "ttag";

/** How often the pages ask for the files again, while visible. */
export const ARTIFACTS_REFRESH_MS = 5000;

/** The sandbox an HTML artifact's frame runs in, as the server's CSP. */
export const ARTIFACT_FRAME_SANDBOX = "allow-scripts allow-popups allow-downloads allow-forms allow-modals";

/** @type {Record<import("../../../lib/core/http-api.js").ArtifactKind, string>} */
const ICONS = {
  image: "hero-photo",
  html: "hero-globe-alt",
  markdown: "hero-document-text",
  text: "hero-code-bracket-square",
  pdf: "hero-document",
  video: "hero-film",
  audio: "hero-musical-note",
  other: "hero-paper-clip",
};

/** @param {import("../../../lib/core/http-api.js").ArtifactKind} kind */
export function artifactIcon(kind) {
  return ICONS[kind] ?? ICONS.other;
}

/**
 * The kind's name, as the page draws.
 * @param {import("../../../lib/core/http-api.js").ArtifactKind} kind
 */
export function artifactKindLabel(kind) {
  switch (kind) {
    case "image":
      return t`Image`;
    case "html":
      return t`Page`;
    case "markdown":
      return t`Markdown`;
    case "text":
      return t`Text`;
    case "pdf":
      return t`PDF`;
    case "video":
      return t`Video`;
    case "audio":
      return t`Audio`;
    default:
      return t`File`;
  }
}

/** The file's name, without its folders. @param {string} path */
export function artifactName(path) {
  return path.split("/").pop() ?? path;
}

/** The file's folders, or "" at the top. @param {string} path */
export function artifactFolder(path) {
  const slash = path.lastIndexOf("/");
  return slash < 0 ? "" : path.slice(0, slash);
}

/**
 * The file's address under the link. With the time it changed, so the
 * browser asks again once it changes.
 * @param {import("../../../lib/core/http-api.js").ArtifactsLink} link
 * @param {import("../../../lib/core/http-api.js").ArtifactFile} file
 */
export function artifactUrl(link, file) {
  const encodedPath = file.path.split("/").map(encodeURIComponent).join("/");
  return `${link.url}${encodedPath}?v=${Date.parse(file.modified_at)}`;
}
