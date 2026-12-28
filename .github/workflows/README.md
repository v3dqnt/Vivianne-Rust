# workflows

- `ci.yml`: fmt, clippy (warnings are errors), tests, 600-line file limit, README-in-every-folder check.
- `cloud-viv.yml`: builds the Linux `viv` that cloud machines run and keeps it as an artifact. Not run anywhere yet.
- `security.yml`: scans the whole git history for committed secrets (gitleaks) and the dependencies for known
  vulnerabilities (cargo audit), on every push and pull request and weekly. Not run anywhere yet.
