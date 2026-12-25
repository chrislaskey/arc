// Files pasted, dropped or picked for a prompt: found in what the
// browser hands over, and read as base64 to send to the server. From
// Code Reviewer, which took images alone.
import { t } from "ttag";

const IMAGE_TYPES_BY_EXTENSION = /** @type {Record<string, string>} */ ({
  png: "image/png",
  jpg: "image/jpeg",
  jpeg: "image/jpeg",
  gif: "image/gif",
  webp: "image/webp",
});

/**
 * The files in a paste's or drop's `DataTransfer`, or a file input. An
 * image the browser gave no type is given its type by its extension,
 * so the server saves it as an image.
 * @param {DataTransfer | HTMLInputElement | null} source
 * @returns {File[]}
 */
export function filesIn(source) {
  const files = Array.from(source?.files ?? []);
  if (files.length === 0 && source && "items" in source) {
    for (const item of Array.from(source.items)) {
      if (item.kind !== "file") continue;
      const file = item.getAsFile();
      if (file) files.push(file);
    }
  }
  return files.map((file) => {
    if (file.type !== "") return file;
    const type = IMAGE_TYPES_BY_EXTENSION[file.name.split(".").pop()?.toLowerCase() ?? ""];
    return type ? new File([file], file.name, { type, lastModified: file.lastModified }) : file;
  });
}

/**
 * A file's bytes as base64, without the `data:` URL prefix.
 * @param {File} file
 * @returns {Promise<string>}
 */
export function readFileAsBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",", 2)[1] ?? "");
    reader.onerror = () => reject(reader.error);
    const fileName = file.name;
    reader.onabort = () => reject(new Error(t`Reading ${fileName} was cancelled`));
    reader.readAsDataURL(file);
  });
}

/**
 * `prompt` with `text` put in at `position`, set apart by spaces, and the
 * position after it.
 * @param {string} prompt
 * @param {number} position
 * @param {string} text
 */
export function insertIntoPrompt(prompt, position, text) {
  const before = prompt.slice(0, position);
  const after = prompt.slice(position);
  const spaceBefore = before === "" || /\s$/.test(before) ? "" : " ";
  const spaceAfter = /^\s/.test(after) ? "" : " ";
  const inserted = spaceBefore + text + spaceAfter;
  return { prompt: before + inserted + after, position: before.length + inserted.length };
}
