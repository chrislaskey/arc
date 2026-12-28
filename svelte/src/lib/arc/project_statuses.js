// A project's status, as a person reads it.
import { t } from "ttag";

/**
 * The status's name, translated: Active, Merged or Closed.
 * @param {string} status "active", "merged" or "closed"
 */
export function projectStatusLabel(status) {
  if (status === "active") return t`Active`;
  if (status === "merged") return t`Merged`;
  if (status === "closed") return t`Closed`;
  return status;
}
