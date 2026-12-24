# New project from a GitHub pull request

A section of New project, at `/projects/new`, where a pull request's link is
pasted. Arc finds the repository it belongs to, fetches its branch, and makes
a project of it. When the pull request is part of a GitHub stack, Arc makes a
project for each open pull request in the stack.

## Flow

1. **Paste a link**, such as `https://github.com/chrislaskey/arc/pull/12`.
   Arc reads the owner, repository and number, and finds the repository among
   those in the directories listed in Settings: first one with a git remote
   on `github.com/<owner>/<repo>`, else one whose folder has the repository's
   name (`~/code/arc` when `~/code` is listed). The repository select shows
   the match, and can be changed.
2. **Preview** runs two steps, each with its own message on the page:
   1. *Fetching the branch*: `gh pr view` reads the pull request (its title,
      head and base branches), then git fetches its head and base branches
      from the remote on `github.com/<owner>/<repo>`.
   2. *Checking for a stack*: `gh api repos/<owner>/<repo>/stacks?pull_request=<n>`,
      the call `gh stack` makes itself, answers the stack bottom to top. Each
      other open pull request in it is read and fetched the same way.
3. The page lists the pull requests a project is made for, bottom to top.
4. **Create** makes one project per open pull request, then opens the
   project of the pasted link.

## Decided

- Each project is named for its pull request's title. Its branch is the head
  branch, and it starts from the base branch, so a stacked pull request's
  project diffs against the one below it.
- A fetched branch the person has locally is fast-forwarded when it can be.
  It is kept as it is when it has commits the pull request doesn't, or when it
  is checked out. The preview says which.
- Merged and closed pull requests in a stack are listed but get no project.
- The pasted pull request must be open, and its head branch in the same
  repository (not a fork's).
- All disk and `gh` work runs on the server, as every project's does. A device
  asks the server.
- `gh` must be installed and signed in on the server. `gh stack` itself isn't
  needed, since the Stacks REST API answers which stack a pull request is in.
  A repository without stacked pull requests answers 404, which means no
  stack.
- github.com only.
- An open pull request with an active project on its head branch already, in
  the same repository, shows that project in the preview. Create keeps it
  rather than making another, and opens it when it is the pasted one.
- `gh` is optional. Without it on the server, New project shows an info
  banner, saying how to turn the section on, in its place. There is no
  banner for `gh stack`, since Arc doesn't use it.

## Suggestions (not built)

- A pull request from a fork: fetch `refs/pull/<n>/head` from the base
  repository's remote into a local branch.
- Without `gh`: the same fetch of `refs/pull/<n>/head`, with the branch and
  name made from the number.
- GitHub Enterprise hosts, read from the link and passed to `gh --hostname`.
- Start an agent in the new projects, as the New project form does.
