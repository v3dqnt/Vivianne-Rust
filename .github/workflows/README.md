# workflows

- `ci.yml`: fmt, clippy (warnings are errors), tests, 600-line file limit, README-in-every-folder check.
- `security.yml`: scans the whole git history for committed secrets (gitleaks) and the dependencies for known
  vulnerabilities (cargo audit), on every push and pull request and weekly. Not run anywhere yet.
